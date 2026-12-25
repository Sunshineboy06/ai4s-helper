use crate::state::{
    SessionState, SharedState, APP_ID, APP_NAME, APP_VERSION, DEFAULT_MODEL, PORT_FALLBACK_END,
    PORT_FALLBACK_START,
};
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get};
use axum::{Json, Router};
use futures_util::TryStreamExt;
use serde_json::json;
use std::net::SocketAddr;
use std::time::Instant;
use tauri::{AppHandle, Emitter};
use tokio::sync::oneshot;
use tower_http::cors::{Any, CorsLayer};

#[derive(Clone)]
struct ProxyCtx {
    state: SharedState,
    app: AppHandle,
}

/// Start (or restart) the local reverse proxy bound strictly to 127.0.0.1:<port>.
/// When `allow_fallback` is true, if the preferred port is busy it automatically probes 8787..=8792.
pub async fn start_proxy(
    state: SharedState,
    app: AppHandle,
    allow_fallback: bool,
) -> Result<u16, String> {
    {
        let mut guard = state.inner.write().await;
        if let Some(tx) = guard.proxy_shutdown.take() {
            let _ = tx.send(());
        }
        guard.proxy_running = false;
        guard.proxy_error = None;
    }

    tokio::time::sleep(std::time::Duration::from_millis(80)).await;

    let preferred_port = state.inner.read().await.config.port;
    let mut candidates = vec![preferred_port];
    if allow_fallback {
        for p in PORT_FALLBACK_START..=PORT_FALLBACK_END {
            if !candidates.contains(&p) {
                candidates.push(p);
            }
        }
    }

    let mut bound: Option<(u16, tokio::net::TcpListener)> = None;
    let mut last_err = String::new();
    for candidate in &candidates {
        let addr = SocketAddr::from(([127, 0, 0, 1], *candidate));
        match tokio::net::TcpListener::bind(addr).await {
            Ok(l) => {
                bound = Some((*candidate, l));
                break;
            }
            Err(e) => {
                last_err = e.to_string();
            }
        }
    }

    let Some((bound_port, listener)) = bound else {
        let msg = if allow_fallback {
            format!(
                "端口 {preferred_port} 及备用范围 {PORT_FALLBACK_START}–{PORT_FALLBACK_END} 均被占用: {last_err}"
            )
        } else {
            format!("端口 {preferred_port} 启动失败（可能被其他程序占用）: {last_err}")
        };
        {
            let mut guard = state.inner.write().await;
            guard.proxy_running = false;
            guard.proxy_error = Some(msg.clone());
        }
        state.remove_runtime_file_sync();
        emit_status(&app, &state).await;
        return Err(msg);
    };

    let (tx, rx) = oneshot::channel::<()>();
    {
        let mut guard = state.inner.write().await;
        guard.proxy_shutdown = Some(tx);
        guard.active_port = bound_port;
        guard.proxy_running = true;
        guard.proxy_error = None;
    }
    state.write_runtime_file(bound_port).await;

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let ctx = ProxyCtx {
        state: state.clone(),
        app: app.clone(),
    };

    let router = Router::new()
        .route("/health", get(health_handler))
        .route("/local/sync", get(local_sync_handler))
        .route("/v1/{*rest}", any(proxy_v1_handler))
        // Fallback convenience routes when a client omits `/v1`
        .route("/models", any(proxy_compat_handler))
        .route("/chat/completions", any(proxy_compat_handler))
        .route("/responses", any(proxy_compat_handler))
        .route("/messages", any(proxy_compat_handler))
        .route("/embeddings", any(proxy_compat_handler))
        .layer(cors)
        .with_state(ctx);

    let state_for_task = state.clone();
    let app_for_task = app.clone();
    tokio::spawn(async move {
        let server = axum::serve(listener, router).with_graceful_shutdown(async move {
            let _ = rx.await;
        });
        if let Err(e) = server.await {
            let mut guard = state_for_task.inner.write().await;
            guard.proxy_running = false;
            guard.proxy_error = Some(format!("代理服务异常停止: {e}"));
        }
        emit_status(&app_for_task, &state_for_task).await;
    });

    emit_status(&app, &state).await;
    Ok(bound_port)
}

async fn health_handler(State(ctx): State<ProxyCtx>) -> impl IntoResponse {
    let snap = ctx.state.snapshot().await;
    let recommended_models = if snap.synced_models.is_empty() {
        vec![
            DEFAULT_MODEL.to_string(),
            "GLM-5.3".to_string(),
            "GLM-5.3-Flash".to_string(),
            "Qwen3.8-Flash".to_string(),
        ]
    } else {
        snap.synced_models.clone()
    };

    Json(json!({
        "app": APP_ID,
        "name": APP_NAME,
        "version": APP_VERSION,
        "status": "ok",
        "session_state": snap.session_state,
        "port": snap.port,
        "base_url": format!("http://127.0.0.1:{}/v1", snap.port),
        "has_ticket": snap.has_ticket,
        "has_api_key": snap.has_api_key,
        "default_model": snap.synced_default_model,
        "recommended_models": recommended_models,
        "last_verified_at": snap.last_verified_at
    }))
}

/// Local-only credential sync endpoint for Learning OS desktop integration.
/// Guarded by Origin allowlist so untrusted public websites cannot read the user's API key.
async fn local_sync_handler(State(ctx): State<ProxyCtx>, headers: HeaderMap) -> Response {
    if let Some(origin) = headers.get("origin").and_then(|v| v.to_str().ok()) {
        if !is_trusted_sync_origin(origin) {
            return json_error(
                StatusCode::FORBIDDEN,
                "仅允许本机桌面应用（如 Learning OS）同步配置。",
                "untrusted_origin",
            );
        }
    }

    let guard = ctx.state.inner.read().await;
    let port = guard.active_port;
    let base_url = format!("http://127.0.0.1:{port}/v1");
    let api_key = guard.config.synced_api_key.clone().unwrap_or_default();
    let models = if guard.config.synced_models.is_empty() {
        vec![
            DEFAULT_MODEL.to_string(),
            "GLM-5.3".to_string(),
            "GLM-5.3-Flash".to_string(),
            "Qwen3.8-Flash".to_string(),
        ]
    } else {
        guard.config.synced_models.clone()
    };
    let default_model = guard
        .config
        .synced_default_model
        .clone()
        .filter(|m| !m.trim().is_empty())
        .or_else(|| models.first().cloned())
        .unwrap_or_else(|| DEFAULT_MODEL.to_string());
    let ready = guard.session_state == SessionState::Connected && !api_key.is_empty();

    Json(json!({
        "app": APP_ID,
        "name": APP_NAME,
        "version": APP_VERSION,
        "ready": ready,
        "session_state": guard.session_state,
        "base_url": base_url,
        "api_key": api_key,
        "has_api_key": !api_key.is_empty(),
        "default_model": default_model,
        "models": models,
        "updated_at": guard.config.synced_updated_at
    }))
    .into_response()
}

fn is_trusted_sync_origin(origin: &str) -> bool {
    let lower = origin.trim().to_ascii_lowercase();
    lower.starts_with("http://localhost")
        || lower.starts_with("http://127.0.0.1")
        || lower.starts_with("https://localhost")
        || lower.starts_with("https://127.0.0.1")
        || lower.starts_with("tauri://")
        || lower.starts_with("http://tauri.localhost")
        || lower.starts_with("https://tauri.localhost")
        || lower == "https://learningos2026.xyz"
}

async fn proxy_v1_handler(State(ctx): State<ProxyCtx>, req: Request) -> Response {
    let uri = req.uri().clone();
    let path_and_query = uri
        .path_and_query()
        .map(|pq| pq.as_str().to_string())
        .unwrap_or_else(|| "/v1/models".to_string());
    forward_request(ctx, req, path_and_query).await
}

async fn proxy_compat_handler(State(ctx): State<ProxyCtx>, req: Request) -> Response {
    let uri = req.uri().clone();
    let raw = uri
        .path_and_query()
        .map(|pq| pq.as_str().to_string())
        .unwrap_or_default();
    let path_and_query = format!("/v1{raw}");
    forward_request(ctx, req, path_and_query).await
}

async fn forward_request(ctx: ProxyCtx, req: Request, upstream_path: String) -> Response {
    let started = Instant::now();
    let method = req.method().clone();
    let display_path = req.uri().path().to_string();

    let Some(cookie_header) = ctx.state.build_cookie_header().await else {
        let elapsed = started.elapsed().as_millis() as u64;
        ctx.state
            .push_log(method.as_str(), &display_path, 401, elapsed, "未登录 WebVPN")
            .await;
        emit_status(&ctx.app, &ctx.state).await;
        return json_error(
            StatusCode::UNAUTHORIZED,
            "尚未登录合工大 WebVPN，请先打开「合肥工业大学AI4S使用助手」完成登录。",
            "webvpn_not_logged_in",
        );
    };

    let upstream_base = {
        let guard = ctx.state.inner.read().await;
        guard.config.upstream_url.trim_end_matches('/').to_string()
    };
    let target_url = format!("{upstream_base}{upstream_path}");

    let req_method = match reqwest::Method::from_bytes(method.as_str().as_bytes()) {
        Ok(m) => m,
        Err(_) => {
            return json_error(
                StatusCode::METHOD_NOT_ALLOWED,
                "不支持的 HTTP 方法",
                "invalid_method",
            );
        }
    };

    let incoming_headers = req.headers().clone();
    let body_bytes = match axum::body::to_bytes(req.into_body(), 32 * 1024 * 1024).await {
        Ok(b) => b,
        Err(e) => {
            let elapsed = started.elapsed().as_millis() as u64;
            ctx.state
                .push_log(
                    method.as_str(),
                    &display_path,
                    413,
                    elapsed,
                    "请求体过大或读取失败",
                )
                .await;
            emit_status(&ctx.app, &ctx.state).await;
            return json_error(
                StatusCode::PAYLOAD_TOO_LARGE,
                &format!("读取请求体失败: {e}"),
                "body_read_error",
            );
        }
    };

    let mut builder = ctx.state.http_client.request(req_method, &target_url);

    let mut has_auth_header = false;
    for (name, value) in &incoming_headers {
        let lower = name.as_str().to_ascii_lowercase();
        if should_forward_request_header(&lower) {
            if lower == "authorization" || lower == "x-api-key" {
                has_auth_header = true;
            }
            if let Ok(val_str) = value.to_str() {
                builder = builder.header(name.as_str(), val_str);
            }
        }
    }

    // If the client omitted an API key (e.g. seamless local mode), fall back to the saved synced key
    if !has_auth_header {
        if let Some(saved_key) = ctx.state.inner.read().await.config.synced_api_key.clone() {
            if !saved_key.trim().is_empty() {
                builder = builder.header("Authorization", format!("Bearer {}", saved_key.trim()));
            }
        }
    }

    builder = builder
        .header("Cookie", cookie_header)
        .header("Accept-Encoding", "identity");

    if !body_bytes.is_empty() && method != Method::GET && method != Method::HEAD {
        builder = builder.body(body_bytes);
    }

    let upstream_resp = match builder.send().await {
        Ok(r) => r,
        Err(e) => {
            let elapsed = started.elapsed().as_millis() as u64;
            ctx.state
                .push_log(
                    method.as_str(),
                    &display_path,
                    502,
                    elapsed,
                    "连接 WebVPN 失败",
                )
                .await;
            emit_status(&ctx.app, &ctx.state).await;
            return json_error(
                StatusCode::BAD_GATEWAY,
                &format!("连接合工大 WebVPN 失败，请检查网络连接: {e}"),
                "upstream_connect_error",
            );
        }
    };

    ctx.state
        .absorb_set_cookie_headers(upstream_resp.headers())
        .await;

    let status_u16 = upstream_resp.status().as_u16();
    let content_type = upstream_resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();

    if matches!(status_u16, 301 | 302 | 303 | 307 | 308) || content_type.contains("text/html") {
        ctx.state.mark_expired().await;
        let elapsed = started.elapsed().as_millis() as u64;
        ctx.state
            .push_log(
                method.as_str(),
                &display_path,
                401,
                elapsed,
                "WebVPN 会话已过期，请重新登录",
            )
            .await;
        emit_status(&ctx.app, &ctx.state).await;
        return json_error(
            StatusCode::UNAUTHORIZED,
            "合工大 WebVPN 会话已过期，请在「合肥工业大学AI4S使用助手」中点击重新登录。",
            "webvpn_session_expired",
        );
    }

    ctx.state.mark_verified().await;

    let elapsed = started.elapsed().as_millis() as u64;
    let is_sse = content_type.contains("text/event-stream");
    let note = if is_sse {
        "流式透传"
    } else if (200..300).contains(&status_u16) {
        "正常"
    } else {
        "上游返回错误"
    };

    ctx.state
        .push_log(method.as_str(), &display_path, status_u16, elapsed, note)
        .await;
    emit_status(&ctx.app, &ctx.state).await;

    let mut resp_headers = HeaderMap::new();
    for (name, value) in upstream_resp.headers() {
        let lower = name.as_str().to_ascii_lowercase();
        if should_forward_response_header(&lower) {
            if let (Ok(hname), Ok(hval)) = (
                HeaderName::from_bytes(name.as_str().as_bytes()),
                HeaderValue::from_bytes(value.as_bytes()),
            ) {
                resp_headers.append(hname, hval);
            }
        }
    }

    if is_sse {
        resp_headers.insert(
            HeaderName::from_static("cache-control"),
            HeaderValue::from_static("no-cache"),
        );
        resp_headers.insert(
            HeaderName::from_static("x-accel-buffering"),
            HeaderValue::from_static("no"),
        );
    }

    let status = StatusCode::from_u16(status_u16).unwrap_or(StatusCode::BAD_GATEWAY);
    let stream = upstream_resp
        .bytes_stream()
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e));
    let body = Body::from_stream(stream);

    let mut response = Response::new(body);
    *response.status_mut() = status;
    *response.headers_mut() = resp_headers;
    response
}

pub async fn probe_session_with_cookie(
    client: &reqwest::Client,
    upstream_url: &str,
    cookie_header: &str,
) -> Result<(bool, reqwest::header::HeaderMap), String> {
    let url = format!("{}/v1/models", upstream_url.trim_end_matches('/'));
    let resp = client
        .get(&url)
        .header("Cookie", cookie_header)
        .header("Accept", "application/json")
        .header("Accept-Encoding", "identity")
        .timeout(std::time::Duration::from_secs(12))
        .send()
        .await
        .map_err(|e| format!("网络探活失败: {e}"))?;

    let status = resp.status().as_u16();
    let headers = resp.headers().clone();
    let ctype = headers
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();

    let alive = !matches!(status, 301 | 302 | 303 | 307 | 308) && !ctype.contains("text/html");
    Ok((alive, headers))
}

fn should_forward_request_header(lower: &str) -> bool {
    matches!(
        lower,
        "authorization"
            | "x-api-key"
            | "anthropic-version"
            | "anthropic-beta"
            | "anthropic-dangerous-direct-browser-access"
            | "content-type"
            | "accept"
            | "openai-organization"
            | "openai-project"
            | "openai-beta"
            | "x-request-id"
            | "user-agent"
    )
}

fn should_forward_response_header(lower: &str) -> bool {
    !matches!(
        lower,
        "connection"
            | "keep-alive"
            | "proxy-authenticate"
            | "proxy-authorization"
            | "te"
            | "trailer"
            | "transfer-encoding"
            | "upgrade"
            | "set-cookie"
            | "content-length"
            | "access-control-allow-origin"
            | "access-control-allow-methods"
            | "access-control-allow-headers"
    )
}

fn json_error(status: StatusCode, message: &str, code: &str) -> Response {
    let payload = json!({
        "type": "error",
        "error": {
            "type": "authentication_error",
            "code": code,
            "message": message
        }
    });
    (status, Json(payload)).into_response()
}

pub async fn emit_status(app: &AppHandle, state: &SharedState) {
    let snap = state.snapshot().await;
    let _ = app.emit("proxy-status-updated", &snap);
}
