//! HTTP server: web interface, REST API and MCP endpoint.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::{
    Router,
    extract::{Request, State},
    http::{StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use rmcp::transport::streamable_http_server::{
    StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
};
use tokio_util::sync::CancellationToken;
use tower_http::trace::TraceLayer;

use crate::library::Library;
use crate::mcp::Libr3dMcp;

#[derive(Debug, Clone, Default)]
pub struct ServerOptions {
    /// Bearer token required on `/mcp` when set.
    pub mcp_token: Option<String>,
    /// Host names accepted by the MCP endpoint (DNS rebinding protection).
    /// Empty means loopback only; `*` accepts any host.
    pub allowed_hosts: Vec<String>,
}

pub fn router(library: Arc<Library>, options: &ServerOptions, shutdown: CancellationToken) -> Router {
    // Stateless JSON mode: every request stands alone, no session to keep,
    // which suits a tool-only server and survives restarts.
    let mut mcp_config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_cancellation_token(shutdown)
        .with_max_request_body_bytes(mcp_body_limit(library.config().max_upload_bytes));
    if options.allowed_hosts.iter().any(|h| h == "*") {
        mcp_config.allowed_hosts = Vec::new();
    } else if !options.allowed_hosts.is_empty() {
        mcp_config.allowed_hosts = options.allowed_hosts.clone();
        for loopback in ["localhost", "127.0.0.1", "::1"] {
            if !mcp_config.allowed_hosts.iter().any(|h| h == loopback) {
                mcp_config.allowed_hosts.push(loopback.to_string());
            }
        }
    }
    let mcp_library = library.clone();
    let mcp_service: StreamableHttpService<Libr3dMcp, LocalSessionManager> = StreamableHttpService::new(
        move || Ok(Libr3dMcp::new(mcp_library.clone())),
        Default::default(),
        mcp_config,
    );
    let token: Option<Arc<str>> = options
        .mcp_token
        .as_deref()
        .filter(|t| !t.is_empty())
        .map(Arc::from);
    let mcp = Router::new()
        .route_service("/mcp", mcp_service)
        .layer(middleware::from_fn_with_state(token, require_token));

    Router::new()
        .nest("/api", crate::api::router(library))
        .merge(mcp)
        .fallback(crate::web::serve)
        .layer(TraceLayer::new_for_http())
}

/// Base64 makes uploads a third bigger, plus some room for the JSON-RPC frame.
fn mcp_body_limit(max_upload: u64) -> usize {
    let limit = max_upload.saturating_mul(4) / 3 + 1024 * 1024;
    usize::try_from(limit).unwrap_or(usize::MAX)
}

async fn require_token(State(token): State<Option<Arc<str>>>, request: Request, next: Next) -> Response {
    if let Some(expected) = token {
        let provided = request
            .headers()
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "));
        if !provided.is_some_and(|p| constant_time_eq(p.as_bytes(), expected.as_bytes())) {
            return (
                StatusCode::UNAUTHORIZED,
                [(header::WWW_AUTHENTICATE, "Bearer")],
                "missing or invalid bearer token",
            )
                .into_response();
        }
    }
    next.run(request).await
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Runs the server until Ctrl+C / SIGTERM.
pub async fn serve(library: Arc<Library>, addr: SocketAddr, options: ServerOptions) -> anyhow::Result<()> {
    let shutdown = CancellationToken::new();
    let app = router(library, &options, shutdown.clone());
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("libr3d listening on http://{}", listener.local_addr()?);
    if options.mcp_token.is_none() && !addr.ip().is_loopback() {
        tracing::warn!(
            "the MCP endpoint is reachable from the network without a token; set LIBR3D_MCP_TOKEN"
        );
    }
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            shutdown_signal().await;
            shutdown.cancel();
        })
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            signal.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutting down");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_tokens() {
        assert!(constant_time_eq(b"secret", b"secret"));
        assert!(!constant_time_eq(b"secret", b"secreT"));
        assert!(!constant_time_eq(b"secret", b"secret2"));
    }

    #[test]
    fn mcp_body_limit_accounts_for_base64() {
        assert_eq!(mcp_body_limit(3 * 1024 * 1024), 5 * 1024 * 1024);
    }
}
