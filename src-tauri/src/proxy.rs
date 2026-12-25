use crate::state::{
    SessionState, SharedState, APP_ID, APP_NAME, APP_VERSION, DEFAULT_MODEL, PORT_FALLBACK_END,
    PORT_FALLBACK_START,
};
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};
use axum::{Json, Router};
use futures_util::{Stream, StreamExt};
use serde_json::json;
use std::net::SocketAddr;
use std::pin::Pin;
use std::task::{Context, Poll};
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
        .route("/local/remember-cas", post(remember_cas_handler))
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

async fn remember_cas_handler(State(ctx): State<ProxyCtx>, req: Request) -> Response {
    let body_bytes = match axum::body::to_bytes(req.into_body(), 16 * 1024).await {
        Ok(b) => b,
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };
    let Ok(val) = serde_json::from_slice::<serde_json::Value>(&body_bytes) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let nonce = val.get("nonce").and_then(|v| v.as_str()).unwrap_or("");
    let username = val
        .get("username")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let password = val
        .get("password")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    if ctx
        .state
        .stage_cas_credentials_if_nonce_matches(nonce, username, password)
        .await
    {
        StatusCode::NO_CONTENT.into_response()
    } else {
        StatusCode::FORBIDDEN.into_response()
    }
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

    let has_auth_header = incoming_headers.keys().any(|name| {
        let lower = name.as_str().to_ascii_lowercase();
        lower == "authorization" || lower == "x-api-key"
    });

    let fallback_saved_key = if !has_auth_header {
        ctx.state
            .inner
            .read()
            .await
            .config
            .synced_api_key
            .clone()
            .filter(|k| !k.trim().is_empty())
    } else {
        None
    };

    // Send with 1 automatic retry if a stale keep-alive socket to WrdVPN was reset mid-reuse
    let mut attempt = 0u8;
    let upstream_resp = loop {
        attempt += 1;
        let mut builder = ctx
            .state
            .http_client
            .request(req_method.clone(), &target_url);

        for (name, value) in &incoming_headers {
            let lower = name.as_str().to_ascii_lowercase();
            if should_forward_request_header(&lower) {
                if let Ok(val_str) = value.to_str() {
                    builder = builder.header(name.as_str(), val_str);
                }
            }
        }
        if let Some(ref saved_key) = fallback_saved_key {
            builder = builder.header("Authorization", format!("Bearer {}", saved_key.trim()));
        }

        builder = builder
            .header("Cookie", &cookie_header)
            .header("Accept-Encoding", "identity");

        if !body_bytes.is_empty() && method != Method::GET && method != Method::HEAD {
            builder = builder.body(body_bytes.clone());
        }

        match builder.send().await {
            Ok(r) => break r,
            Err(e) if attempt == 1 && (e.is_connect() || e.is_request() || e.is_body()) => {
                tokio::time::sleep(std::time::Duration::from_millis(120)).await;
                continue;
            }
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
                    &format!("连接合工大 WebVPN 失败，请检查网络连接后重试: {e}"),
                    "upstream_connect_error",
                );
            }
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

    // Only treat 3xx redirect or 200 HTML login page as WebVPN session expiration;
    // do NOT falsely expire the user's session on transient 502/503/504 gateway HTML error pages.
    let is_session_expired = matches!(status_u16, 301 | 302 | 303 | 307 | 308)
        || (status_u16 < 500 && content_type.contains("text/html"));

    if is_session_expired {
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

    // Transient 5xx HTML page from WebVPN/upstream: convert to clean JSON error without killing session
    if status_u16 >= 500 && content_type.contains("text/html") {
        let elapsed = started.elapsed().as_millis() as u64;
        ctx.state
            .push_log(
                method.as_str(),
                &display_path,
                status_u16,
                elapsed,
                "上游网关繁忙，请稍后重试",
            )
            .await;
        emit_status(&ctx.app, &ctx.state).await;
        return json_error(
            StatusCode::from_u16(status_u16).unwrap_or(StatusCode::BAD_GATEWAY),
            &format!("学校 WebVPN 或模型网关临时繁忙（HTTP {status_u16}），请稍后重试。"),
            "upstream_gateway_busy",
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
    let body = if is_sse {
        let sanitized = SseSanitizerStream::new(upstream_resp.bytes_stream());
        Body::from_stream(sanitized)
    } else {
        let stream = upstream_resp
            .bytes_stream()
            .map(|res| res.map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e)));
        Body::from_stream(stream)
    };

    let mut response = Response::new(body);
    *response.status_mut() = status;
    *response.headers_mut() = resp_headers;
    response
}

/// Zero-latency SSE frame sanitizer that shields strict clients (WorkBuddy, Codex, Claude Code,
/// OpenAI SDK) from WrdVPN truncating the trailing SSE JSON chunk or dropping `data: [DONE]`.
struct SseSanitizerStream<S> {
    inner: Pin<Box<S>>,
    buf: Vec<u8>,
    pending_out: Vec<axum::body::Bytes>,
    upstream_done: bool,
    finalized: bool,
    is_anthropic: bool,
    saw_openai_chunk: bool,
    saw_tool_calls: bool,
    hinted_finish_reason: Option<String>,
    saw_finish_reason: bool,
    saw_done_marker: bool,
    saw_anthropic_tool_use: bool,
    saw_anthropic_message_delta: bool,
    open_anthropic_block_index: Option<i64>,
    saw_anthropic_stop: bool,
    last_id: Option<String>,
    last_model: Option<String>,
    last_created: Option<i64>,
}

impl<S> SseSanitizerStream<S>
where
    S: Stream<Item = Result<axum::body::Bytes, reqwest::Error>> + Unpin,
{
    fn new(inner: S) -> Self {
        Self {
            inner: Box::pin(inner),
            buf: Vec::with_capacity(4096),
            pending_out: Vec::new(),
            upstream_done: false,
            finalized: false,
            is_anthropic: false,
            saw_openai_chunk: false,
            saw_tool_calls: false,
            hinted_finish_reason: None,
            saw_finish_reason: false,
            saw_done_marker: false,
            saw_anthropic_tool_use: false,
            saw_anthropic_message_delta: false,
            open_anthropic_block_index: None,
            saw_anthropic_stop: false,
            last_id: None,
            last_model: None,
            last_created: None,
        }
    }

    fn drain_complete_events(&mut self) {
        while let Some((end_idx, sep_len)) = find_sse_event_boundary(&self.buf) {
            let raw_event = self.buf[..end_idx].to_vec();
            self.buf.drain(..end_idx + sep_len);
            if let Some(clean) = self.process_sse_event(&raw_event) {
                self.pending_out.push(axum::body::Bytes::from(clean));
            }
        }
    }

    fn finalize_stream(&mut self) {
        if self.finalized {
            return;
        }
        self.finalized = true;

        // Process any trailing unterminated buffer (this is where WrdVPN truncates the last chunk)
        if !self.buf.is_empty() {
            let trailing = std::mem::take(&mut self.buf);
            if let Some(clean) = self.process_sse_event(&trailing) {
                self.pending_out.push(axum::body::Bytes::from(clean));
            }
        }

        if self.is_anthropic {
            if let Some(idx) = self.open_anthropic_block_index.take() {
                let close_block = format!(
                    "event: content_block_stop\ndata: {{\"type\":\"content_block_stop\",\"index\":{idx}}}\n\n"
                );
                self.pending_out.push(axum::body::Bytes::from(close_block));
            }
            if !self.saw_anthropic_message_delta {
                let stop_reason = if self.saw_anthropic_tool_use {
                    "tool_use"
                } else {
                    "end_turn"
                };
                let delta_ev = format!(
                    "event: message_delta\ndata: {{\"type\":\"message_delta\",\"delta\":{{\"stop_reason\":\"{stop_reason}\",\"stop_sequence\":null}},\"usage\":{{\"output_tokens\":0}}}}\n\n"
                );
                self.pending_out.push(axum::body::Bytes::from(delta_ev));
                self.saw_anthropic_message_delta = true;
            }
            if !self.saw_anthropic_stop {
                let stop_ev = "event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n";
                self.pending_out.push(axum::body::Bytes::from(stop_ev));
                self.saw_anthropic_stop = true;
            }
        } else if self.saw_openai_chunk {
            if !self.saw_finish_reason {
                let inferred_reason = if self.saw_tool_calls
                    || self.hinted_finish_reason.as_deref() == Some("tool_calls")
                {
                    "tool_calls"
                } else {
                    self.hinted_finish_reason.as_deref().unwrap_or("stop")
                };
                let synth = json!({
                    "id": self.last_id.clone().unwrap_or_else(|| "chatcmpl-hfut-ai4s".to_string()),
                    "object": "chat.completion.chunk",
                    "created": self.last_created.unwrap_or_else(|| chrono::Utc::now().timestamp()),
                    "model": self.last_model.clone().unwrap_or_else(|| DEFAULT_MODEL.to_string()),
                    "choices": [{
                        "index": 0,
                        "delta": {},
                        "finish_reason": inferred_reason
                    }]
                });
                let frame = format!("data: {synth}\n\n");
                self.pending_out.push(axum::body::Bytes::from(frame));
                self.saw_finish_reason = true;
            }
            if !self.saw_done_marker {
                self.pending_out
                    .push(axum::body::Bytes::from_static(b"data: [DONE]\n\n"));
                self.saw_done_marker = true;
            }
        }
    }

    fn process_sse_event(&mut self, raw: &[u8]) -> Option<Vec<u8>> {
        let text = String::from_utf8_lossy(raw);
        let mut event_name: Option<String> = None;
        let mut data_lines: Vec<String> = Vec::new();
        let mut passthrough_lines: Vec<String> = Vec::new();

        for raw_line in text.split('\n') {
            let line = raw_line.trim_end_matches('\r');
            if line.is_empty() {
                continue;
            }
            if let Some(ev) = line.strip_prefix("event:") {
                let name = ev.trim().to_string();
                if matches!(
                    name.as_str(),
                    "message_start"
                        | "content_block_start"
                        | "content_block_delta"
                        | "content_block_stop"
                        | "message_delta"
                        | "message_stop"
                ) {
                    self.is_anthropic = true;
                }
                if name == "message_stop" {
                    self.saw_anthropic_stop = true;
                }
                event_name = Some(name);
            } else if let Some(data) = line.strip_prefix("data:") {
                data_lines.push(data.trim_start().to_string());
            } else if line.starts_with(':') || line.starts_with("id:") || line.starts_with("retry:")
            {
                passthrough_lines.push(line.to_string());
            }
        }

        if data_lines.is_empty() {
            if passthrough_lines.is_empty() {
                return None;
            }
            let mut out = passthrough_lines.join("\n");
            out.push_str("\n\n");
            return Some(out.into_bytes());
        }

        let payload = data_lines.join("\n");
        let trimmed = payload.trim();

        if trimmed == "[DONE]" {
            self.saw_done_marker = true;
            return Some(b"data: [DONE]\n\n".to_vec());
        }

        // Strict JSON validation: capture finish_reason hint before dropping malformed/truncated trailing frames
        let Ok(parsed) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            if trimmed.contains("\"finish_reason\":\"tool_calls\"")
                || trimmed.contains("\"finish_reason\": \"tool_calls\"")
            {
                self.hinted_finish_reason = Some("tool_calls".to_string());
            } else if trimmed.contains("\"finish_reason\":\"length\"")
                || trimmed.contains("\"finish_reason\": \"length\"")
            {
                self.hinted_finish_reason = Some("length".to_string());
            }
            if trimmed.contains("\"stop_reason\":\"tool_use\"")
                || trimmed.contains("\"stop_reason\": \"tool_use\"")
            {
                self.saw_anthropic_tool_use = true;
            }
            return None;
        };

        if let Some(obj) = parsed.as_object() {
            if obj.get("object").and_then(|v| v.as_str()) == Some("chat.completion.chunk")
                || obj.contains_key("choices")
            {
                self.saw_openai_chunk = true;
                if let Some(id) = obj.get("id").and_then(|v| v.as_str()) {
                    self.last_id = Some(id.to_string());
                }
                if let Some(m) = obj.get("model").and_then(|v| v.as_str()) {
                    self.last_model = Some(m.to_string());
                }
                if let Some(c) = obj.get("created").and_then(|v| v.as_i64()) {
                    self.last_created = Some(c);
                }
                if let Some(choices) = obj.get("choices").and_then(|v| v.as_array()) {
                    for choice in choices {
                        if let Some(delta) = choice.get("delta").and_then(|v| v.as_object()) {
                            if delta
                                .get("tool_calls")
                                .and_then(|v| v.as_array())
                                .is_some_and(|arr| !arr.is_empty())
                                || delta.get("function_call").is_some_and(|v| !v.is_null())
                            {
                                self.saw_tool_calls = true;
                            }
                        }
                        if choice.get("finish_reason").is_some_and(|fr| !fr.is_null()) {
                            self.saw_finish_reason = true;
                        }
                    }
                }
            }
            match obj.get("type").and_then(|v| v.as_str()) {
                Some("content_block_start") => {
                    self.is_anthropic = true;
                    if let Some(idx) = obj.get("index").and_then(|v| v.as_i64()) {
                        self.open_anthropic_block_index = Some(idx);
                    }
                    if obj
                        .get("content_block")
                        .and_then(|cb| cb.get("type"))
                        .and_then(|t| t.as_str())
                        == Some("tool_use")
                    {
                        self.saw_anthropic_tool_use = true;
                    }
                }
                Some("content_block_stop") => {
                    self.is_anthropic = true;
                    self.open_anthropic_block_index = None;
                }
                Some("message_delta") => {
                    self.is_anthropic = true;
                    if obj
                        .get("delta")
                        .and_then(|d| d.get("stop_reason"))
                        .is_some_and(|sr| !sr.is_null())
                    {
                        self.saw_anthropic_message_delta = true;
                    }
                }
                Some("message_stop") => {
                    self.is_anthropic = true;
                    self.saw_anthropic_stop = true;
                }
                _ => {}
            }
        }

        let mut out = String::new();
        for l in passthrough_lines {
            out.push_str(&l);
            out.push('\n');
        }
        if let Some(ev) = event_name {
            out.push_str("event: ");
            out.push_str(&ev);
            out.push('\n');
        }
        out.push_str("data: ");
        out.push_str(trimmed);
        out.push_str("\n\n");
        Some(out.into_bytes())
    }
}

impl<S> Stream for SseSanitizerStream<S>
where
    S: Stream<Item = Result<axum::body::Bytes, reqwest::Error>> + Unpin,
{
    type Item = Result<axum::body::Bytes, std::io::Error>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();

        loop {
            if !this.pending_out.is_empty() {
                return Poll::Ready(Some(Ok(this.pending_out.remove(0))));
            }
            if this.upstream_done {
                if !this.finalized {
                    this.finalize_stream();
                    continue;
                }
                return Poll::Ready(None);
            }

            match this.inner.as_mut().poll_next(cx) {
                Poll::Ready(Some(Ok(chunk))) => {
                    this.buf.extend_from_slice(&chunk);
                    this.drain_complete_events();
                }
                Poll::Ready(Some(Err(_))) | Poll::Ready(None) => {
                    // On abrupt upstream EOF/reset after valid chunks, close cleanly instead of crashing the client
                    this.upstream_done = true;
                    this.finalize_stream();
                }
                Poll::Pending => return Poll::Pending,
            }
        }
    }
}

fn find_sse_event_boundary(buf: &[u8]) -> Option<(usize, usize)> {
    let mut i = 0;
    while i + 1 < buf.len() {
        if buf[i] == b'\n' && buf[i + 1] == b'\n' {
            return Some((i, 2));
        }
        if i + 3 < buf.len()
            && buf[i] == b'\r'
            && buf[i + 1] == b'\n'
            && buf[i + 2] == b'\r'
            && buf[i + 3] == b'\n'
        {
            return Some((i, 4));
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod sse_tests {
    use super::*;
    use futures_util::stream;

    #[tokio::test]
    async fn repairs_wrdvpn_truncated_trailing_sse_chunk() {
        let raw_chunks = vec![
            Ok(axum::body::Bytes::from_static(
                b"data: {\"id\":\"chatcmpl-1\",\"object\":\"chat.completion.chunk\",\"created\":1798197471,\"model\":\"deepseek-v4.1-flash-1017\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"Hi\"}}]}\n\n",
            )),
            // Real truncated tail observed from webvpn.hfut.edu.cn
            Ok(axum::body::Bytes::from_static(
                b"data: {\"id\":\"chatcmpl-1\",\"object\":\"chat.completion.chunk\",\"created\":1798197471,\"model\":\"deepseek-v4.1-flash-1017\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"\"},\"finish_reason\":\"stop\"}],\"usage\":{\"time_per_output_t",
            )),
        ];

        let mut sanitized = SseSanitizerStream::new(stream::iter(raw_chunks));
        let mut collected = String::new();
        while let Some(item) = sanitized.next().await {
            let bytes = item.expect("clean chunk");
            collected.push_str(&String::from_utf8(bytes.to_vec()).unwrap());
        }

        // Every emitted data frame must be either valid JSON or [DONE]
        assert!(collected.contains("data: [DONE]\n\n"));
        assert!(collected.contains("\"finish_reason\":\"stop\""));
        assert!(!collected.contains("time_per_output_t"));
        for block in collected.split("\n\n").filter(|s| !s.trim().is_empty()) {
            let payload = block.strip_prefix("data: ").expect("data prefix");
            if payload != "[DONE]" {
                let parsed: Result<serde_json::Value, _> = serde_json::from_str(payload);
                assert!(parsed.is_ok(), "invalid json emitted: {payload}");
            }
        }
    }

    #[tokio::test]
    async fn repairs_truncated_anthropic_sse_stream() {
        let raw_chunks = vec![
            Ok(axum::body::Bytes::from_static(
                b"event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_1\"}}\n\n",
            )),
            Ok(axum::body::Bytes::from_static(
                b"event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"Hello\"}}\n\n",
            )),
            // Truncated trailing Anthropic frame
            Ok(axum::body::Bytes::from_static(
                b"event: message_delta\ndata: {\"type\":\"message_delta\",\"usage\":{\"output_tok",
            )),
        ];

        let mut sanitized = SseSanitizerStream::new(stream::iter(raw_chunks));
        let mut collected = String::new();
        while let Some(item) = sanitized.next().await {
            collected.push_str(&String::from_utf8(item.unwrap().to_vec()).unwrap());
        }

        assert!(collected.contains("event: message_start"));
        assert!(collected.contains("\"stop_reason\":\"end_turn\""));
        assert!(collected.contains("event: message_stop"));
        assert!(!collected.contains("data: [DONE]"));
        for line in collected.lines() {
            if let Some(payload) = line.strip_prefix("data: ") {
                let parsed: Result<serde_json::Value, _> = serde_json::from_str(payload);
                assert!(parsed.is_ok(), "invalid anthropic json emitted: {payload}");
            }
        }
    }

    #[tokio::test]
    async fn preserves_openai_responses_sse_events_cleanly() {
        let raw_chunks = vec![
            Ok(axum::body::Bytes::from_static(
                b"event: response.output_text.delta\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"OK\"}\n\n",
            )),
            Ok(axum::body::Bytes::from_static(
                b"event: response.completed\ndata: {\"type\":\"response.completed\",\"response\":{\"id\":\"resp_1\"}}\n\n",
            )),
        ];

        let mut sanitized = SseSanitizerStream::new(stream::iter(raw_chunks));
        let mut collected = String::new();
        while let Some(item) = sanitized.next().await {
            collected.push_str(&String::from_utf8(item.unwrap().to_vec()).unwrap());
        }

        assert!(collected.contains("event: response.output_text.delta"));
        assert!(collected.contains("event: response.completed"));
        assert!(!collected.contains("chat.completion.chunk"));
    }

    #[tokio::test]
    async fn repairs_truncated_openai_tool_calls_sse_with_tool_calls_finish_reason() {
        let raw_chunks = vec![
            Ok(axum::body::Bytes::from_static(
                b"data: {\"id\":\"chatcmpl-tc\",\"object\":\"chat.completion.chunk\",\"created\":1798208852,\"model\":\"deepseek-v4.1-flash-1017\",\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",\"type\":\"function\",\"function\":{\"name\":\"get_weather\",\"arguments\":\"{\\\"city\\\":\\\"Hefei\\\"}\"}}]},\"finish_reason\":null}]}\n\n",
            )),
            // Truncated final chunk from WrdVPN
            Ok(axum::body::Bytes::from_static(
                b"data: {\"id\":\"chatcmpl-tc\",\"object\":\"chat.completion.chunk\",\"created\":1798208852,\"model\":\"deepseek-v4.1-flash-1017\",\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"tool_calls\"}],\"usage\":{\"time_per_out",
            )),
        ];

        let mut sanitized = SseSanitizerStream::new(stream::iter(raw_chunks));
        let mut collected = String::new();
        while let Some(item) = sanitized.next().await {
            collected.push_str(&String::from_utf8(item.unwrap().to_vec()).unwrap());
        }

        assert!(collected.contains("\"finish_reason\":\"tool_calls\""));
        assert!(!collected.contains("\"finish_reason\":\"stop\""));
        assert!(collected.contains("data: [DONE]\n\n"));
    }

    #[tokio::test]
    async fn repairs_truncated_anthropic_tool_use_sse_stream() {
        let raw_chunks = vec![
            Ok(axum::body::Bytes::from_static(
                b"event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_2\"}}\n\n",
            )),
            Ok(axum::body::Bytes::from_static(
                b"event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"tool_use\",\"id\":\"toolu_1\",\"name\":\"read_file\"}}\n\n",
            )),
            Ok(axum::body::Bytes::from_static(
                b"event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"path\\\":\\\"a.txt\\\"}\"}}\n\n",
            )),
            // Truncated trailing message_delta
            Ok(axum::body::Bytes::from_static(
                b"event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"tool_use\"},\"usage\":{\"out",
            )),
        ];

        let mut sanitized = SseSanitizerStream::new(stream::iter(raw_chunks));
        let mut collected = String::new();
        while let Some(item) = sanitized.next().await {
            collected.push_str(&String::from_utf8(item.unwrap().to_vec()).unwrap());
        }

        assert!(collected.contains("\"type\":\"content_block_stop\",\"index\":0"));
        assert!(collected.contains("\"stop_reason\":\"tool_use\""));
        assert!(collected.contains("event: message_stop"));
    }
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
