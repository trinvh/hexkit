//! Streamable-HTTP transport. Used by the desktop app's "Enable MCP server"
//! toggle (loopback, no auth) and by `hexkit-mcp --http <port>` (shared
//! server, bearer auth required).

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::{StreamableHttpServerConfig, StreamableHttpService};
use subtle::ConstantTimeEq;
use tokio_util::sync::CancellationToken;

use crate::HexkitTools;

/// Path the MCP endpoint is mounted at (clients connect to `http://host:port/mcp`).
pub const MCP_PATH: &str = "/mcp";

/// Options for [`serve_http`]. `Default` is the desktop app's setup: no auth,
/// loopback `Host` headers only.
#[derive(Debug, Clone, Default)]
pub struct HttpOptions {
    /// When set, every request must carry `Authorization: Bearer <token>`;
    /// anything else gets `401 Unauthorized` before it reaches MCP.
    pub bearer_token: Option<String>,
    /// Accept any `Host` header instead of rmcp's loopback-only allow-list.
    /// Needed when bound to a non-loopback address (container, NAS), where
    /// clients send the machine's real hostname.
    pub allow_any_host: bool,
}

/// Serve the curated tool set over Streamable HTTP on an already-bound
/// `listener` until `cancel` is triggered (graceful shutdown).
///
/// The listener is bound by the caller so port-in-use errors surface
/// synchronously before this future is spawned. With default `options`, rmcp's
/// host allow-list (localhost / 127.0.0.1 / ::1) keeps the endpoint
/// loopback-only and no auth is applied.
pub async fn serve_http(
    listener: std::net::TcpListener,
    cancel: CancellationToken,
    options: HttpOptions,
) -> std::io::Result<()> {
    listener.set_nonblocking(true)?;
    let listener = tokio::net::TcpListener::from_std(listener)?;

    let mut config = StreamableHttpServerConfig::default().with_cancellation_token(cancel.clone());
    if options.allow_any_host {
        config = config.disable_allowed_hosts();
    }

    let service = StreamableHttpService::new(
        || Ok::<_, std::io::Error>(HexkitTools::new()),
        Arc::new(LocalSessionManager::default()),
        config,
    );

    let mut app = axum::Router::new().nest_service(MCP_PATH, service);
    if let Some(token) = options.bearer_token {
        app = app.layer(middleware::from_fn_with_state(
            Arc::<str>::from(token),
            require_bearer,
        ));
    }

    axum::serve(listener, app)
        .with_graceful_shutdown(async move { cancel.cancelled().await })
        .await
}

async fn require_bearer(State(expected): State<Arc<str>>, req: Request, next: Next) -> Response {
    let presented = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));

    // Constant-time so the comparison doesn't leak how much of the token matched.
    let authorized =
        presented.is_some_and(|token| bool::from(token.as_bytes().ct_eq(expected.as_bytes())));
    if !authorized {
        return (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, "Bearer")],
            "unauthorized\n",
        )
            .into_response();
    }
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::time::Duration;

    const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"0"}}}"#;

    /// Start a server on an ephemeral loopback port, send one raw HTTP request,
    /// and return the response text. The std listener is already accepting into
    /// the backlog the moment it binds, so no startup sleep is needed.
    async fn roundtrip(options: HttpOptions, request: String) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let cancel = CancellationToken::new();
        let server = tokio::spawn(serve_http(listener, cancel.clone(), options));

        let response = tokio::task::spawn_blocking(move || {
            let mut sock = std::net::TcpStream::connect(addr).unwrap();
            sock.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            sock.write_all(request.as_bytes()).unwrap();
            let mut buf = Vec::new();
            let _ = sock.read_to_end(&mut buf); // ends on close or read timeout
            String::from_utf8_lossy(&buf).into_owned()
        })
        .await
        .unwrap();

        cancel.cancel();
        let _ = server.await;
        response
    }

    fn initialize_request(host: &str, auth: Option<&str>) -> String {
        let auth = auth
            .map(|a| format!("Authorization: {a}\r\n"))
            .unwrap_or_default();
        format!(
            "POST /mcp HTTP/1.1\r\nHost: {host}\r\n{auth}Content-Type: application/json\r\n\
             Accept: application/json, text/event-stream\r\nContent-Length: {}\r\n\
             Connection: close\r\n\r\n{INITIALIZE}",
            INITIALIZE.len()
        )
    }

    fn with_token() -> HttpOptions {
        HttpOptions {
            bearer_token: Some("s3cret".into()),
            allow_any_host: false,
        }
    }

    #[tokio::test]
    async fn serves_http_and_responds() {
        let response = roundtrip(
            HttpOptions::default(),
            "GET /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n".into(),
        )
        .await;
        assert!(
            response.starts_with("HTTP/1.1"),
            "expected an HTTP response from the MCP endpoint, got: {response:?}",
        );
    }

    #[tokio::test]
    async fn no_token_configured_means_no_auth() {
        let response = roundtrip(
            HttpOptions::default(),
            initialize_request("127.0.0.1", None),
        )
        .await;
        assert!(response.starts_with("HTTP/1.1 200"), "got: {response:?}");
    }

    #[tokio::test]
    async fn missing_token_is_401() {
        let response = roundtrip(with_token(), initialize_request("127.0.0.1", None)).await;
        assert!(response.starts_with("HTTP/1.1 401"), "got: {response:?}");
    }

    #[tokio::test]
    async fn wrong_token_is_401() {
        let response = roundtrip(
            with_token(),
            initialize_request("127.0.0.1", Some("Bearer nope")),
        )
        .await;
        assert!(response.starts_with("HTTP/1.1 401"), "got: {response:?}");
    }

    #[tokio::test]
    async fn non_bearer_scheme_is_401() {
        let response = roundtrip(
            with_token(),
            initialize_request("127.0.0.1", Some("Basic s3cret")),
        )
        .await;
        assert!(response.starts_with("HTTP/1.1 401"), "got: {response:?}");
    }

    #[tokio::test]
    async fn right_token_reaches_mcp() {
        let response = roundtrip(
            with_token(),
            initialize_request("127.0.0.1", Some("Bearer s3cret")),
        )
        .await;
        assert!(response.starts_with("HTTP/1.1 200"), "got: {response:?}");
        assert!(response.contains("serverInfo"), "got: {response:?}");
    }

    #[tokio::test]
    async fn foreign_host_rejected_unless_allowed() {
        let rejected = roundtrip(
            with_token(),
            initialize_request("nas.lan:8765", Some("Bearer s3cret")),
        )
        .await;
        assert!(!rejected.starts_with("HTTP/1.1 200"), "got: {rejected:?}");

        let options = HttpOptions {
            allow_any_host: true,
            ..with_token()
        };
        let accepted = roundtrip(
            options,
            initialize_request("nas.lan:8765", Some("Bearer s3cret")),
        )
        .await;
        assert!(accepted.starts_with("HTTP/1.1 200"), "got: {accepted:?}");
    }
}
