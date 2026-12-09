//! End-to-end test of the real `hexkit-mcp` binary, driven by rmcp's MCP
//! client over both transports:
//!
//! - stdio: the binary is spawned with no arguments, exactly as an MCP client
//!   launches it;
//! - Streamable HTTP: the binary is spawned with `--http 0` and a token, and
//!   the client connects to the port it reports.
//!
//! Every tool group is called with fixed inputs. Deterministic results are
//! checked against published test vectors and must be byte-identical across
//! the two transports; non-deterministic ones (IDs, PGP keys) are checked by
//! their properties. Run with `make mcp-e2e`.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::SocketAddr;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use rmcp::model::{CallToolRequestParams, Tool};
use rmcp::service::{RoleClient, RunningService};
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::transport::{StreamableHttpClientTransport, TokioChildProcess};
use rmcp::ServiceExt;
use serde_json::{json, Map, Value};

const BIN: &str = env!("CARGO_BIN_EXE_hexkit-mcp");
const TOKEN: &str = "e2e-test-token";

type Client = RunningService<RoleClient, ()>;

// ---------------------------------------------------------------------------
// Server / client plumbing
// ---------------------------------------------------------------------------

/// `hexkit-mcp --http 0` child process, killed on drop.
struct HttpServer {
    child: Child,
    addr: SocketAddr,
}

impl HttpServer {
    fn start() -> Self {
        let mut child = Command::new(BIN)
            .args(["--http", "0"])
            .env("HEXKIT_MCP_TOKEN", TOKEN)
            .env_remove("HEXKIT_MCP_TOKEN_FILE")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn hexkit-mcp --http");

        // The server prints the address it actually bound (port 0 → ephemeral).
        let mut line = String::new();
        BufReader::new(child.stderr.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let addr = line
            .trim()
            .strip_prefix("hexkit-mcp: serving Streamable HTTP on http://")
            .and_then(|rest| rest.strip_suffix("/mcp"))
            .unwrap_or_else(|| panic!("unexpected startup line: {line:?}"))
            .parse()
            .unwrap();
        Self { child, addr }
    }

    fn url(&self) -> String {
        format!("http://{}/mcp", self.addr)
    }
}

impl Drop for HttpServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

async fn stdio_client() -> Client {
    let transport = TokioChildProcess::new(tokio::process::Command::new(BIN)).unwrap();
    ().serve(transport).await.expect("stdio handshake")
}

async fn http_client(url: &str, token: Option<&str>) -> Result<Client, String> {
    let mut config = StreamableHttpClientTransportConfig::with_uri(url.to_string());
    if let Some(token) = token {
        config = config.auth_header(token);
    }
    ().serve(StreamableHttpClientTransport::from_config(config))
        .await
        .map_err(|e| e.to_string())
}

/// Call a tool and return its text output; panics if the tool reports an error.
async fn call(client: &Client, tool: &'static str, args: Value) -> String {
    let Value::Object(args) = args else {
        panic!("arguments must be an object")
    };
    let result = client
        .call_tool(CallToolRequestParams::new(tool).with_arguments(args))
        .await
        .unwrap_or_else(|e| panic!("{tool}: {e}"));
    let text = result
        .content
        .iter()
        .filter_map(|c| c.as_text().map(|t| t.text.clone()))
        .collect::<Vec<_>>()
        .join("\n");
    assert_ne!(
        result.is_error,
        Some(true),
        "{tool} returned an error: {text}"
    );
    text
}

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("not JSON ({e}): {text}"))
}

/// Raw HTTP POST of an `initialize` request; returns the status code.
fn raw_initialize_status(addr: SocketAddr, auth: Option<&str>) -> u16 {
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"e2e","version":"0"}}}"#;
    let auth = auth
        .map(|a| format!("Authorization: {a}\r\n"))
        .unwrap_or_default();
    let request = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\n{auth}Content-Type: application/json\r\n\
         Accept: application/json, text/event-stream\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    );
    let mut sock = std::net::TcpStream::connect(addr).unwrap();
    sock.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    sock.write_all(request.as_bytes()).unwrap();
    let mut response = String::new();
    let _ = sock.read_to_string(&mut response);
    let status_line = response.lines().next().unwrap_or_default();
    let shown = if auth.is_empty() {
        "(no Authorization header)"
    } else {
        auth.trim()
    };
    eprintln!("    {shown} -> {status_line}");
    status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Fixed inputs and the deterministic suite
// ---------------------------------------------------------------------------

const CERT_PEM: &str = include_str!("fixtures/e2e-cert.pem");
/// jwt.io's canonical HS256 example, signed with "your-256-bit-secret".
const JWT: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";
/// EMV PSE "1PAY.SYS.DDF01" FCI response.
const TLV: &str = "6F1A840E315041592E5359532E4444463031A5088801025F2D02656E";

/// One deterministic call: (label, tool, arguments).
fn deterministic_cases() -> Vec<(&'static str, &'static str, Value)> {
    vec![
        ("hash \"\"", "hash", json!({ "input": "" })),
        ("hash \"abc\"", "hash", json!({ "input": "abc" })),
        (
            "hmac sha256 RFC4231#2",
            "hmac",
            json!({ "algorithm": "sha256", "key": "Jefe", "message": "what do ya want for nothing?" }),
        ),
        (
            "hmac sha1 RFC2202#2",
            "hmac",
            json!({ "algorithm": "sha1", "key": "Jefe", "message": "what do ya want for nothing?" }),
        ),
        (
            "hmac md5 RFC2104",
            "hmac",
            json!({ "algorithm": "md5", "key": "Jefe", "message": "what do ya want for nothing?" }),
        ),
        ("jwt_decode", "jwt_decode", json!({ "token": JWT })),
        (
            "jwt_verify",
            "jwt_verify",
            json!({ "token": JWT, "secret": "your-256-bit-secret" }),
        ),
        ("tlv_decode", "tlv_decode", json!({ "input": TLV })),
        ("x509_decode", "x509_decode", json!({ "input": CERT_PEM })),
        (
            "cron_parse",
            "cron_parse",
            json!({ "input": "30 12 * * *" }),
        ),
    ]
}

/// Check each deterministic output against the published vector / known value.
fn assert_expected(label: &str, text: &str) {
    // hmac returns a bare hex string; everything else returns JSON.
    let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    match label {
        "hash \"\"" => {
            assert_eq!(v["md5"], "d41d8cd98f00b204e9800998ecf8427e");
            assert_eq!(v["sha1"], "da39a3ee5e6b4b0d3255bfef95601890afd80709");
            assert_eq!(
                v["sha256"],
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
            );
        }
        "hash \"abc\"" => {
            assert_eq!(v["md5"], "900150983cd24fb0d6963f7d28e17f72");
            assert_eq!(v["sha1"], "a9993e364706816aba3e25717850c26c9cd0d89d");
            assert_eq!(
                v["sha256"],
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
            );
            assert_eq!(
                v["sha512"],
                "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
                 2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
            );
        }
        "hmac sha256 RFC4231#2" => assert_eq!(
            text,
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        ),
        "hmac sha1 RFC2202#2" => assert_eq!(text, "effcdf6ae5eb2fa2d27416d5f184df9c259a7c79"),
        "hmac md5 RFC2104" => assert_eq!(text, "750c783e6ab0b503eaa86e310a5db738"),
        "jwt_decode" => {
            let header = parse(v["header"].as_str().unwrap());
            let payload = parse(v["payload"].as_str().unwrap());
            assert_eq!(header, json!({ "alg": "HS256", "typ": "JWT" }));
            assert_eq!(
                payload,
                json!({ "sub": "1234567890", "name": "John Doe", "iat": 1516239022 })
            );
            assert_eq!(
                v["signature"],
                "SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c"
            );
        }
        "jwt_verify" => {
            assert_eq!(v["valid"], true, "{text}");
            assert_eq!(v["algorithm"], "HS256", "{text}");
        }
        "tlv_decode" => {
            let fci = &v[0];
            assert_eq!(fci["tag"], "6F");
            assert_eq!(fci["length"], 26);
            assert_eq!(fci["children"][0]["tag"], "84");
            assert_eq!(fci["children"][0]["ascii"], "1PAY.SYS.DDF01");
            let proprietary = &fci["children"][1];
            assert_eq!(proprietary["tag"], "A5");
            assert_eq!(proprietary["children"][0]["tag"], "88");
            assert_eq!(proprietary["children"][0]["value"], "02");
            assert_eq!(proprietary["children"][1]["tag"], "5F2D");
            assert_eq!(proprietary["children"][1]["ascii"], "en");
        }
        "x509_decode" => {
            // Values set when the fixture was generated with openssl.
            assert_eq!(v["subject"], "CN=hexkit-e2e, O=Hexkit Test");
            assert_eq!(v["issuer"], "CN=hexkit-e2e, O=Hexkit Test");
            assert_eq!(v["serial"], "10:01");
            assert_eq!(v["not_before"], "Jan  1 00:00:00 2025 +00:00");
            assert_eq!(v["not_after"], "Jan  1 00:00:00 2035 +00:00");
            assert_eq!(v["signature_algorithm_name"], "ecdsa-with-SHA256");
        }
        "cron_parse" => {
            assert_eq!(v["description"], "At 12:30");
            // The tool computes next runs from "now" and takes no reference
            // time, so check their shape: daily at 12:30:00 UTC, one day apart.
            let runs: Vec<&str> = v["next_runs"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r.as_str().unwrap())
                .collect();
            assert_eq!(runs.len(), 5);
            for run in &runs {
                assert!(run.ends_with("T12:30:00+00:00"), "{run}");
            }
            for pair in runs.windows(2) {
                assert!(pair[0] < pair[1], "{pair:?}");
            }
        }
        other => panic!("no expectation for {other}"),
    }
}

/// Output compared across transports. `cron_parse` drops `next_runs`, which
/// depends on the wall clock rather than on the transport.
fn comparable(label: &str, text: &str) -> String {
    if label != "cron_parse" {
        return text.to_string();
    }
    let mut v = parse(text);
    v.as_object_mut().unwrap().remove("next_runs");
    v.to_string()
}

async fn run_deterministic(client: &Client) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    for (label, tool, args) in deterministic_cases() {
        let text = call(client, tool, args).await;
        assert_expected(label, &text);
        out.push((label, text));
    }
    out
}

/// Non-deterministic tools, checked by properties on one transport.
async fn run_property_checks(client: &Client) {
    let ids = parse(
        &call(
            client,
            "id_generate",
            json!({ "kind": "uuid_v4", "count": 3 }),
        )
        .await,
    );
    let ids = ids.as_array().unwrap();
    assert_eq!(ids.len(), 3);
    for id in ids {
        let id = id.as_str().unwrap();
        assert_eq!(id.len(), 36, "{id}");
        assert_eq!(&id[14..15], "4", "version nibble: {id}");
        assert_eq!(id.matches('-').count(), 4, "{id}");
    }
    assert_ne!(ids[0], ids[1]);

    let ulids = parse(&call(client, "id_generate", json!({ "kind": "ulid", "count": 2 })).await);
    for ulid in ulids.as_array().unwrap() {
        let ulid = ulid.as_str().unwrap();
        assert_eq!(ulid.len(), 26, "{ulid}");
        assert!(
            ulid.chars()
                .all(|c| "0123456789ABCDEFGHJKMNPQRSTVWXYZ".contains(c)),
            "{ulid}"
        );
    }

    let keys = parse(
        &call(
            client,
            "pgp_keygen",
            json!({ "user_id": "E2E <e2e@example.com>" }),
        )
        .await,
    );
    let private_key = keys["private_key"].as_str().unwrap();
    let public_key = keys["public_key"].as_str().unwrap();
    assert!(private_key.starts_with("-----BEGIN PGP PRIVATE KEY BLOCK-----"));
    assert!(public_key.starts_with("-----BEGIN PGP PUBLIC KEY BLOCK-----"));

    let message = "hexkit e2e message";
    let signature = call(
        client,
        "pgp_sign",
        json!({ "input": message, "private_key": private_key }),
    )
    .await;
    assert!(signature.contains("BEGIN PGP SIGNATURE"), "{signature}");
    let verified = parse(
        &call(
            client,
            "pgp_verify",
            json!({ "input": message, "signature": signature, "public_key": public_key }),
        )
        .await,
    );
    assert_eq!(verified["valid"], true, "{verified}");

    let tampered = parse(
        &call(
            client,
            "pgp_verify",
            json!({ "input": "tampered", "signature": signature, "public_key": public_key }),
        )
        .await,
    );
    assert_eq!(
        tampered["valid"], false,
        "tampered message verified: {tampered}"
    );

    let encrypted = call(
        client,
        "pgp_encrypt",
        json!({ "input": message, "public_key": public_key }),
    )
    .await;
    assert!(encrypted.contains("BEGIN PGP MESSAGE"), "{encrypted}");
    let decrypted = call(
        client,
        "pgp_decrypt",
        json!({ "input": encrypted, "private_key": private_key }),
    )
    .await;
    assert_eq!(parse(&decrypted)["plaintext"], message);
}

fn tool_names(tools: &[Tool]) -> Vec<String> {
    let mut names: Vec<String> = tools.iter().map(|t| t.name.to_string()).collect();
    names.sort();
    names
}

fn tools_json(tools: &[Tool]) -> Vec<Map<String, Value>> {
    let mut list: Vec<Map<String, Value>> = tools
        .iter()
        .map(|t| {
            serde_json::to_value(t)
                .unwrap()
                .as_object()
                .unwrap()
                .clone()
        })
        .collect();
    list.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    list
}

// ---------------------------------------------------------------------------
// The test
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread")]
async fn stdio_and_http_behave_identically() {
    let server = HttpServer::start();
    eprintln!("HTTP server: {}", server.url());

    // --- auth -------------------------------------------------------------
    eprintln!("\n[auth] raw HTTP initialize:");
    assert_eq!(raw_initialize_status(server.addr, None), 401);
    assert_eq!(
        raw_initialize_status(server.addr, Some("Bearer wrong-token")),
        401
    );
    assert_eq!(
        raw_initialize_status(server.addr, Some(&format!("Bearer {TOKEN}"))),
        200
    );

    eprintln!("[auth] rmcp client:");
    let no_token = http_client(&server.url(), None).await;
    eprintln!(
        "    no token    -> {}",
        no_token.as_ref().err().map_or("connected", |e| e)
    );
    assert!(no_token.is_err(), "client without a token must be refused");
    let wrong = http_client(&server.url(), Some("wrong-token")).await;
    eprintln!(
        "    wrong token -> {}",
        wrong.as_ref().err().map_or("connected", |e| e)
    );
    assert!(wrong.is_err(), "client with a wrong token must be refused");

    let http = http_client(&server.url(), Some(TOKEN))
        .await
        .expect("right token connects");
    eprintln!("    right token -> connected");
    let stdio = stdio_client().await;

    // --- server info & tool list -----------------------------------------
    let stdio_info = stdio.peer_info().unwrap().server_info.clone();
    let http_info = http.peer_info().unwrap().server_info.clone();
    assert_eq!(stdio_info.name, "hexkit-mcp");
    assert_eq!(stdio_info.name, http_info.name);
    assert_eq!(stdio_info.version, http_info.version);

    let stdio_tools = stdio.list_all_tools().await.unwrap();
    let http_tools = http.list_all_tools().await.unwrap();
    eprintln!(
        "\n[tools/list] stdio: {} tools, http: {} tools",
        stdio_tools.len(),
        http_tools.len()
    );
    eprintln!("    {}", tool_names(&stdio_tools).join(", "));
    assert_eq!(
        tool_names(&stdio_tools),
        [
            "cron_parse",
            "hash",
            "hmac",
            "id_generate",
            "jwt_decode",
            "jwt_verify",
            "pgp_decrypt",
            "pgp_encrypt",
            "pgp_keygen",
            "pgp_sign",
            "pgp_verify",
            "tlv_decode",
            "x509_decode",
        ]
    );
    assert_eq!(
        tools_json(&stdio_tools),
        tools_json(&http_tools),
        "tool schemas differ"
    );

    // --- deterministic outputs: known vectors + byte-identical ----------------
    let stdio_out = run_deterministic(&stdio).await;
    let http_out = run_deterministic(&http).await;
    eprintln!(
        "\n[stdio vs http] {:<24} {:>6} {:>6}  result",
        "case", "stdio", "http"
    );
    for ((label, s), (_, h)) in stdio_out.iter().zip(&http_out) {
        let same = comparable(label, s) == comparable(label, h);
        eprintln!(
            "               {:<24} {:>5}B {:>5}B  {}",
            label,
            s.len(),
            h.len(),
            if same { "identical" } else { "DIFFERENT" }
        );
        assert_eq!(
            comparable(label, s),
            comparable(label, h),
            "{label}: stdio and HTTP differ"
        );
    }

    // --- non-deterministic tools: properties, on both transports ------------
    run_property_checks(&stdio).await;
    run_property_checks(&http).await;
    eprintln!("\n[properties] id_generate (uuid_v4, ulid), pgp keygen/sign/verify/encrypt/decrypt: ok on stdio and http");

    let _ = stdio.cancel().await;
    let _ = http.cancel().await;
}

#[test]
fn http_mode_refuses_to_start_without_a_token() {
    let output = Command::new(BIN)
        .args(["--http", "0"])
        .env_remove("HEXKIT_MCP_TOKEN")
        .env_remove("HEXKIT_MCP_TOKEN_FILE")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("HEXKIT_MCP_TOKEN"), "{stderr}");
}
