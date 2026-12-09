//! `hexkit-mcp` — a Model Context Protocol server for Hexkit's tools.
//!
//! With no arguments it speaks MCP on stdin/stdout, launched by an MCP client
//! (Claude Desktop, Cursor, Cline, …). Anything written to stdout must be
//! protocol traffic — diagnostics go to stderr only.
//!
//! `--http <port>` instead serves Streamable HTTP so several clients can share
//! one process. See `cli.rs` for the flags and the token rules.

mod cli;

use std::process::ExitCode;

use cli::{Mode, USAGE};
use hexkit_mcp::{HexkitTools, HttpOptions, MCP_PATH};
use rmcp::transport::stdio;
use rmcp::ServiceExt;
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = match cli::parse_args(&args) {
        Ok(mode) => mode,
        Err(err) => {
            eprintln!("hexkit-mcp: {err}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };

    let result = match mode {
        Mode::Help => {
            eprintln!("{USAGE}");
            Ok(())
        }
        Mode::Stdio => serve_stdio().await,
        Mode::Http { bind, port } => serve_http(bind, port).await,
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("hexkit-mcp: {err}");
            ExitCode::FAILURE
        }
    }
}

async fn serve_stdio() -> Result<(), Box<dyn std::error::Error>> {
    let service = HexkitTools::new().serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}

async fn serve_http(bind: std::net::IpAddr, port: u16) -> Result<(), Box<dyn std::error::Error>> {
    // Refuse to start without a token: this endpoint signs JWTs, HMACs and PGP
    // messages, so an open one would hand out key operations to anyone.
    let token = cli::load_token(|name| std::env::var(name).ok())?;

    let listener = std::net::TcpListener::bind((bind, port))
        .map_err(|e| format!("could not bind {bind}:{port}: {e}"))?;
    let addr = listener.local_addr()?;
    eprintln!("hexkit-mcp: serving Streamable HTTP on http://{addr}{MCP_PATH}");

    let cancel = CancellationToken::new();
    tokio::spawn(cancel_on_shutdown_signal(cancel.clone()));

    let options = HttpOptions {
        bearer_token: Some(token),
        allow_any_host: !bind.is_loopback(),
    };
    hexkit_mcp::serve_http(listener, cancel, options).await?;
    Ok(())
}

/// Cancel on Ctrl-C or SIGTERM. SIGTERM matters in a container: as PID 1 the
/// process would otherwise ignore `docker stop` until it gets SIGKILLed.
async fn cancel_on_shutdown_signal(cancel: CancellationToken) {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let Ok(mut term) = signal(SignalKind::terminate()) else {
            let _ = tokio::signal::ctrl_c().await;
            cancel.cancel();
            return;
        };
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
    cancel.cancel();
}
