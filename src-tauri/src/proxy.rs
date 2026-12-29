use crate::state::{
    LogMetricsUpdate, SessionState, SharedState, APP_ID, APP_NAME, APP_VERSION, DEFAULT_MODEL,
    PORT_FALLBACK_END, PORT_FALLBACK_START,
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
use tauri::{AppHandle, Emitter, Manager};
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
        .route("/local/ocr-captcha", post(ocr_captcha_handler))
        .route("/local/login-report", post(login_report_handler))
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

/// Local-only OCR helper used by the injected login-window script. The request
/// is gated by the per-login capture nonce; the captcha image itself is sent
/// from the WebView (already-downloaded image drawn to a canvas), so the OCR
/// side never needs the user's WebVPN cookies.
async fn ocr_captcha_handler(State(ctx): State<ProxyCtx>, req: Request) -> Response {
    let body_bytes = match axum::body::to_bytes(req.into_body(), 256 * 1024).await {
        Ok(b) => b,
        Err(_) => {
            return (
                StatusCode::PAYLOAD_TOO_LARGE,
                Json(json!({ "ok": false, "error": "验证码图片过大" })),
            )
                .into_response()
        }
    };
    let Ok(val) = serde_json::from_slice::<serde_json::Value>(&body_bytes) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "请求格式错误" })),
        )
            .into_response();
    };
    let nonce = val.get("nonce").and_then(|v| v.as_str()).unwrap_or("");
    if !ctx.state.is_login_capture_nonce_valid(nonce).await {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "ok": false, "error": "登录会话已失效，请重试" })),
        )
            .into_response();
    }
    let raw_image = val.get("image").and_then(|v| v.as_str()).unwrap_or("");
    let image_b64 = raw_image
        .strip_prefix("data:")
        .and_then(|rest| rest.split_once(',').map(|(_, b64)| b64))
        .unwrap_or(raw_image);
    use base64::Engine as _;
    let image_bytes = match base64::engine::general_purpose::STANDARD.decode(image_b64) {
        Ok(bytes) => bytes,
        Err(_) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "error": "验证码图片编码无效" })),
            )
                .into_response()
        }
    };
    if image_bytes.is_empty() || image_bytes.len() > 128 * 1024 {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "验证码图片大小异常" })),
        )
            .into_response();
    }

    match tokio::task::spawn_blocking(move || crate::ocr::recognize(&image_bytes)).await {
        Ok(Ok(result)) => Json(json!({
            "ok": true,
            "text": result.text,
            "confidence": result.confidence
        }))
        .into_response(),
        Ok(Err(error)) => Json(json!({ "ok": false, "error": error })).into_response(),
        Err(error) => Json(json!({
            "ok": false,
            "error": format!("OCR 任务失败: {error}")
        }))
        .into_response(),
    }
}

/// The login script reports when automatic login should hand over to the user
/// (wrong credentials, 2FA, repeated OCR failures, ...). Reveal the hidden
/// login window so the user can complete the official page manually.
async fn login_report_handler(State(ctx): State<ProxyCtx>, req: Request) -> Response {
    let body_bytes = match axum::body::to_bytes(req.into_body(), 16 * 1024).await {
        Ok(b) => b,
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };
    let Ok(val) = serde_json::from_slice::<serde_json::Value>(&body_bytes) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let nonce = val.get("nonce").and_then(|v| v.as_str()).unwrap_or("");
    if !ctx.state.is_login_capture_nonce_valid(nonce).await {
        return StatusCode::FORBIDDEN.into_response();
    }
    if val.get("state").and_then(|v| v.as_str()) == Some("need_manual") {
        if let Some(win) = ctx.app.get_webview_window(crate::LOGIN_WIN_LABEL) {
            let _ = win.show();
            let _ = win.unminimize();
            let _ = win.set_focus();
        }
    }
    StatusCode::NO_CONTENT.into_response()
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

fn retryable_transport(method: &Method, connect: bool, transport: bool, timeout: bool) -> bool {
    !timeout && (connect || (transport && (method == Method::GET || method == Method::HEAD)))
}

enum InspectedBody {
    Small(Vec<u8>),
    Passthrough(Body),
}

// Statistics are optional. Once the inspection budget is reached, replay the
// buffered prefix exactly once and let the client drive the rest of the stream.
async fn inspect_body(
    mut stream: impl Stream<Item = Result<axum::body::Bytes, reqwest::Error>> + Send + Unpin + 'static,
    limit: usize,
) -> Result<InspectedBody, reqwest::Error> {
    let mut prefix = Vec::new();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk?;
        if bytes.len() > limit - prefix.len() {
            let first = futures_util::stream::iter([Ok(axum::body::Bytes::from(prefix)), Ok(bytes)]);
            return Ok(InspectedBody::Passthrough(Body::from_stream(first.chain(stream))));
        }
        prefix.extend_from_slice(&bytes);
    }
    Ok(InspectedBody::Small(prefix))
}

async fn forward_request(ctx: ProxyCtx, req: Request, upstream_path: String) -> Response {
    let started = Instant::now();
    let method = req.method().clone();
    let display_path = req.uri().path().to_string();

    let Some((epoch, upstream, cookie_header)) = ctx.state.session_request().await else {
        let elapsed = started.elapsed().as_millis() as u64;
        ctx.state
            .push_log(
                method.as_str(),
                &display_path,
                401,
                elapsed,
                "未登录 WebVPN",
            )
            .await;
        emit_status(&ctx.app, &ctx.state).await;
        return json_error(
            StatusCode::UNAUTHORIZED,
            "尚未登录合工大 WebVPN，请先打开「合肥工业大学AI4S使用助手」完成登录。",
            "webvpn_not_logged_in",
        );
    };

    let upstream_base = upstream.trim_end_matches('/');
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

    let request_model = extract_model_from_request_body(&body_bytes);
    let estimated_input_tokens = estimate_input_tokens_from_body(&body_bytes);
    let (body_bytes, allow_usage) = request_stream_usage(&display_path, body_bytes);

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

    // Never replay a generation after an ambiguous write or response failure.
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
            Err(e) if attempt == 1 && retryable_transport(
                &method, e.is_connect(), e.is_request() || e.is_body(), e.is_timeout(),
            ) => {
                tokio::time::sleep(std::time::Duration::from_millis(120)).await;
                continue;
            }
            Err(e) => {
                let timeout = e.is_timeout();
                let elapsed = started.elapsed().as_millis() as u64;
                ctx.state
                    .push_log(
                        method.as_str(),
                        &display_path,
                        if timeout { 504 } else { 502 },
                        elapsed,
                        if timeout { "等待上游超时" } else { "连接 WebVPN 失败" },
                    )
                    .await;
                emit_status(&ctx.app, &ctx.state).await;
                if timeout {
                    return json_error(StatusCode::GATEWAY_TIMEOUT, "等待上游响应超时", "upstream_timeout");
                }
                return json_error(
                    StatusCode::BAD_GATEWAY,
                    &format!("连接合工大 WebVPN 失败，请检查网络连接后重试: {e}"),
                    "upstream_connect_error",
                );
            }
        }
    };

    let status_u16 = upstream_resp.status().as_u16();
    let content_type = upstream_resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();

    // Only treat 3xx redirect or 200 HTML login page as WebVPN session expiration;
    // do NOT falsely expire the user's session on transient 502/503/504 gateway HTML error pages.
    let is_redirect = matches!(status_u16, 301 | 302 | 303 | 307 | 308);
    let is_html_page = matches!(status_u16, 200 | 401 | 403) && content_type.contains("text/html");
    // An HTML 200/401/403 can also be a WebVPN firewall block page while the
    // session is still valid. Unless the session is already marked expired,
    // ask once more before logging the user out over a single blocked request.
    let already_expired = is_html_page
        && matches!(
            ctx.state.inner.read().await.session_state,
            SessionState::Expired
        );
    let confirmed_dead = if is_html_page && !already_expired {
        matches!(
            probe_session_with_cookie(&ctx.state.http_client, &upstream_base, &cookie_header).await,
            Ok((false, _))
        )
    } else {
        false
    };
    let is_session_expired = session_is_expired(is_redirect, is_html_page, already_expired, confirmed_dead);

    if is_session_expired {
        ctx.state.mark_expired(epoch).await;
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

    // HTML error pages from WebVPN/upstream: convert to clean JSON error without killing session
    if status_u16 >= 400 && content_type.contains("text/html") {
        let elapsed = started.elapsed().as_millis() as u64;
        // An HTML 401/403 that passed the session check above is a firewall or
        // gateway page, not a logout; say so instead of blaming a busy gateway.
        let (note, code, message) = if is_html_page {
            (
                "上游返回网页拦截（会话仍有效）",
                "upstream_html_page",
                format!("上游返回了网页而不是接口数据（HTTP {status_u16}），WebVPN 会话仍然有效。可能是学校 Web 防火墙拦截了这段请求内容，请调整提示词或请求体后重试。"),
            )
        } else {
            (
                "上游网关繁忙，请稍后重试",
                "upstream_gateway_busy",
                format!("学校 WebVPN 或模型网关临时繁忙（HTTP {status_u16}），请稍后重试。"),
            )
        };
        ctx.state
            .push_log(method.as_str(), &display_path, status_u16, elapsed, note)
            .await;
        emit_status(&ctx.app, &ctx.state).await;
        return json_error(
            StatusCode::from_u16(status_u16).unwrap_or(StatusCode::BAD_GATEWAY),
            &message,
            code,
        );
    }

    if status_u16 < 500 && status_u16 != 429 {
        ctx.state
            .apply_session(epoch, None, upstream_resp.headers())
            .await;
    }

    let elapsed = started.elapsed().as_millis() as u64;
    let is_sse = content_type.contains("text/event-stream");
    let request_kind = classify_request_kind(&display_path, is_sse);
    let note = if is_sse {
        "流式接收中…"
    } else if (200..300).contains(&status_u16) {
        "正常"
    } else {
        "上游返回错误"
    };

    let log_id = ctx
        .state
        .push_log_with_model(
            method.as_str(),
            &display_path,
            status_u16,
            elapsed,
            note,
            request_model.clone(),
        )
        .await;
    if is_inference_path(&display_path) {
        ctx.state
            .update_log_metrics(
                log_id,
                LogMetricsUpdate {
                    duration_ms: elapsed,
                    request_kind: Some(request_kind.clone()),
                    finish_reason: if is_sse {
                        Some("streaming".to_string())
                    } else {
                        None
                    },
                    finish_label: if is_sse {
                        Some("正在流式接收…".to_string())
                    } else {
                        None
                    },
                    input_tokens: estimated_input_tokens,
                    tokens_estimated: Some(true),
                    ..Default::default()
                },
            )
            .await;
    } else {
        ctx.state
            .update_log_metrics(
                log_id,
                LogMetricsUpdate {
                    duration_ms: elapsed,
                    request_kind: Some(request_kind.clone()),
                    ..Default::default()
                },
            )
            .await;
    }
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
    let is_json = content_type.contains("application/json");
    let body = if is_sse {
        let telemetry = StreamTelemetry {
            ctx: ctx.clone(),
            log_id,
            started,
            last_emit: started,
            request_kind,
            request_model,
            estimated_input_tokens,
            first_token_ms: None,
            upstream_ttft_ms: None,
            upstream_tpot_ms: None,
            input_tokens: None,
            output_tokens: None,
            reasoning_tokens: None,
            cached_tokens: None,
            response_model: None,
            reasoning_chars: 0,
            content_chars: 0,
            tool_call_chars: 0,
            tool_call_count: 0,
            chunk_count: 0,
            flushed: false,
        };
        let mut sanitized = SseSanitizerStream::with_telemetry(upstream_resp.bytes_stream(), telemetry);
        sanitized.allow_usage = allow_usage && status.is_success();
        Body::from_stream(sanitized)
    } else if upstream_resp.content_length().is_some_and(|n| n > 2 * 1024 * 1024) {
        Body::from_stream(upstream_resp.bytes_stream())
    } else if !(200..300).contains(&status_u16) {
        // Capture compact upstream error body for actionable troubleshooting logs, while forwarding verbatim
        match inspect_body(upstream_resp.bytes_stream(), 64 * 1024).await {
            Ok(InspectedBody::Passthrough(body)) => body,
            Ok(InspectedBody::Small(bytes)) => {
                let total_ms = started.elapsed().as_millis() as u64;
                let detail = extract_error_summary(&bytes, status_u16);
                ctx.state
                    .update_log_metrics(
                        log_id,
                        LogMetricsUpdate {
                            duration_ms: total_ms,
                            note: Some(format!("上游错误 HTTP {status_u16}")),
                            request_kind: Some(request_kind),
                            finish_reason: Some(format!("http_{status_u16}")),
                            finish_label: Some(http_error_label(status_u16)),
                            error_detail: detail,
                            ..Default::default()
                        },
                    )
                    .await;
                emit_status(&ctx.app, &ctx.state).await;
                Body::from(bytes)
            }
            Err(e) => {
                return json_error(
                    StatusCode::BAD_GATEWAY,
                    &format!("读取上游错误响应失败: {e}"),
                    "upstream_read_error",
                );
            }
        }
    } else if is_json && is_inference_path(&display_path) {
        match inspect_body(upstream_resp.bytes_stream(), 2 * 1024 * 1024).await {
            Ok(InspectedBody::Passthrough(body)) => body,
            Ok(InspectedBody::Small(bytes)) => {
                let total_ms = started.elapsed().as_millis() as u64;
                if let Some(metrics) = extract_non_stream_metrics(
                    &bytes,
                    total_ms,
                    request_model,
                    estimated_input_tokens,
                    &request_kind,
                ) {
                    ctx.state.update_log_metrics(log_id, metrics).await;
                    emit_status(&ctx.app, &ctx.state).await;
                }
                Body::from(bytes)
            }
            Err(e) => {
                return json_error(
                    StatusCode::BAD_GATEWAY,
                    &format!("读取上游响应失败: {e}"),
                    "upstream_read_error",
                );
            }
        }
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

struct StreamTelemetry {
    ctx: ProxyCtx,
    log_id: u64,
    started: Instant,
    last_emit: Instant,
    request_kind: String,
    request_model: Option<String>,
    estimated_input_tokens: Option<u64>,
    first_token_ms: Option<u64>,
    upstream_ttft_ms: Option<u64>,
    upstream_tpot_ms: Option<f64>,
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    reasoning_tokens: Option<u64>,
    cached_tokens: Option<u64>,
    response_model: Option<String>,
    reasoning_chars: u64,
    content_chars: u64,
    tool_call_chars: u64,
    tool_call_count: u32,
    chunk_count: u64,
    flushed: bool,
}

impl StreamTelemetry {
    fn mark_first_token(&mut self) {
        let is_first = self.first_token_ms.is_none();
        if is_first {
            self.first_token_ms = Some(self.started.elapsed().as_millis() as u64);
        }
        self.chunk_count += 1;
        if is_first || self.last_emit.elapsed().as_millis() >= 800 {
            self.emit_progress();
        }
    }

    fn estimated_output_tokens(&self) -> Option<u64> {
        let total_chars = self.reasoning_chars + self.content_chars + self.tool_call_chars;
        if total_chars == 0 {
            return None;
        }
        // Conservative mixed CJK/code token estimation (~0.55 tokens per char, floor at 1)
        Some(((total_chars as f64) * 0.55).round().max(1.0) as u64)
    }

    fn estimated_reasoning_tokens(&self) -> Option<u64> {
        if self.reasoning_chars == 0 {
            return None;
        }
        Some(((self.reasoning_chars as f64) * 0.55).round().max(1.0) as u64)
    }

    fn build_snapshot_update(
        &self,
        note: String,
        finish_reason: String,
        finish_label: String,
        error_detail: Option<String>,
    ) -> LogMetricsUpdate {
        let total_ms = self.started.elapsed().as_millis() as u64;
        let ttft_ms = self.first_token_ms.or(self.upstream_ttft_ms);
        let has_exact_usage = self.input_tokens.is_some() && self.output_tokens.is_some();
        let input_tokens = self.input_tokens.or(self.estimated_input_tokens);
        let output_tokens = self.output_tokens.or_else(|| self.estimated_output_tokens());
        let reasoning_tokens = self
            .reasoning_tokens
            .or_else(|| {
                if self.output_tokens.is_none() {
                    self.estimated_reasoning_tokens()
                } else {
                    None
                }
            });
        let tokens_estimated = !has_exact_usage && (input_tokens.is_some() || output_tokens.is_some());
        let tps = compute_tokens_per_sec(output_tokens, total_ms, ttft_ms, self.upstream_tpot_ms, self.chunk_count);
        let model = self
            .response_model
            .clone()
            .or_else(|| self.request_model.clone());

        LogMetricsUpdate {
            duration_ms: total_ms,
            note: Some(note),
            model,
            request_kind: Some(self.request_kind.clone()),
            finish_reason: Some(finish_reason),
            finish_label: Some(finish_label),
            ttft_ms,
            tokens_per_sec: tps,
            input_tokens,
            output_tokens,
            reasoning_tokens,
            cached_tokens: self.cached_tokens,
            tokens_estimated: Some(tokens_estimated),
            reasoning_chars: Some(self.reasoning_chars),
            content_chars: Some(self.content_chars),
            tool_call_count: Some(self.tool_call_count),
            chunk_count: Some(self.chunk_count),
            error_detail,
        }
    }

    fn emit_progress(&mut self) {
        if self.flushed {
            return;
        }
        self.last_emit = Instant::now();
        let metrics = self.build_snapshot_update(
            "流式接收中…".to_string(),
            "streaming".to_string(),
            "正在流式接收…".to_string(),
            None,
        );
        let ctx = self.ctx.clone();
        let log_id = self.log_id;
        tokio::spawn(async move {
            ctx.state.update_log_metrics(log_id, metrics).await;
            emit_status(&ctx.app, &ctx.state).await;
        });
    }

    fn absorb_usage_value(&mut self, usage: &serde_json::Value) {
        if let Some(v) = usage
            .get("prompt_tokens")
            .or_else(|| usage.get("input_tokens"))
            .and_then(|x| x.as_u64())
        {
            self.input_tokens = Some(v);
        }
        if let Some(v) = usage
            .get("completion_tokens")
            .or_else(|| usage.get("output_tokens"))
            .and_then(|x| x.as_u64())
        {
            self.output_tokens = Some(v);
        }
        if let Some(v) = usage
            .get("completion_tokens_details")
            .or_else(|| usage.get("output_tokens_details"))
            .and_then(|d| d.get("reasoning_tokens"))
            .and_then(|x| x.as_u64())
        {
            self.reasoning_tokens = Some(v);
        }
        if let Some(v) = usage
            .get("prompt_tokens_details")
            .or_else(|| usage.get("input_tokens_details"))
            .and_then(|d| d.get("cached_tokens"))
            .and_then(|x| x.as_u64())
        {
            self.cached_tokens = Some(v);
        } else if let Some(v) = usage
            .get("prompt_cache_hit_tokens")
            .or_else(|| usage.get("cache_read_input_tokens"))
            .and_then(|x| x.as_u64())
        {
            self.cached_tokens = Some(v);
        }
        if let Some(v) = usage.get("time_to_first_token_ms").and_then(|x| x.as_u64()) {
            self.upstream_ttft_ms = Some(v);
        }
        if let Some(v) = usage
            .get("time_per_output_token_ms")
            .and_then(|x| x.as_f64())
        {
            if v > 0.0 {
                self.upstream_tpot_ms = Some(v);
            }
        }
    }

    fn client_usage(&self) -> Option<serde_json::Value> {
        let input = self.input_tokens.or(self.estimated_input_tokens)?;
        let output = self.output_tokens.or_else(|| self.estimated_output_tokens())?;
        let mut usage = json!({
            "prompt_tokens": input, "completion_tokens": output,
            "total_tokens": input.checked_add(output)?,
        });
        if self.input_tokens.is_none() || self.output_tokens.is_none() {
            usage["estimated"] = true.into();
        }
        if let Some(n) = self.reasoning_tokens {
            usage["completion_tokens_details"] = json!({"reasoning_tokens": n});
        }
        if let Some(n) = self.cached_tokens {
            usage["prompt_tokens_details"] = json!({"cached_tokens": n});
        }
        Some(usage)
    }

    fn absorb_truncated_usage_text(&mut self, raw: &str) {
        let Some((_, raw)) = raw.split_once("\"usage\"") else { return };
        if self.input_tokens.is_none() {
            self.input_tokens = extract_u64_json_field(raw, "prompt_tokens")
                .or_else(|| extract_u64_json_field(raw, "input_tokens"));
        }
        if self.output_tokens.is_none() {
            self.output_tokens = extract_u64_json_field(raw, "completion_tokens")
                .or_else(|| extract_u64_json_field(raw, "output_tokens"));
        }
        if self.reasoning_tokens.is_none() {
            self.reasoning_tokens = extract_u64_json_field(raw, "reasoning_tokens");
        }
        if self.cached_tokens.is_none() {
            self.cached_tokens = extract_u64_json_field(raw, "cached_tokens")
                .or_else(|| extract_u64_json_field(raw, "prompt_cache_hit_tokens"));
        }
        if self.upstream_ttft_ms.is_none() {
            self.upstream_ttft_ms = extract_u64_json_field(raw, "time_to_first_token_ms");
        }
    }

    fn flush_with_outcome(
        &mut self,
        note: String,
        finish_reason: String,
        finish_label: String,
        error_detail: Option<String>,
    ) {
        if self.flushed {
            return;
        }
        self.flushed = true;

        let metrics = self.build_snapshot_update(note, finish_reason, finish_label, error_detail);
        let ctx = self.ctx.clone();
        let log_id = self.log_id;
        tokio::spawn(async move {
            ctx.state.update_log_metrics(log_id, metrics).await;
            emit_status(&ctx.app, &ctx.state).await;
        });
    }
}

const MAX_SSE_EVENT: usize = 16 * 1024 * 1024;

/// Zero-latency SSE frame sanitizer that shields strict clients (WorkBuddy, Codex, Claude Code,
/// OpenAI SDK) from WrdVPN truncating the trailing SSE JSON chunk or dropping `data: [DONE]`,
/// while strictly NOT masking mid-stream disconnects as fake `finish_reason: "stop"`.
struct SseSanitizerStream<S> {
    inner: Pin<Box<S>>,
    buf: Vec<u8>,
    scan_from: usize,
    pending_out: std::collections::VecDeque<axum::body::Bytes>,
    pending_err: Option<std::io::Error>,
    upstream_done: bool,
    finalized: bool,
    is_anthropic: bool,
    saw_openai_chunk: bool,
    saw_responses_event: bool,
    saw_responses_completed: bool,
    saw_tool_calls: bool,
    seen_tool_indices: std::collections::HashSet<i64>,
    hinted_finish_reason: Option<String>,
    observed_finish_reason: Option<String>,
    saw_finish_reason: bool,
    saw_done_marker: bool,
    saw_usage: bool,
    forwarded_usage: bool,
    allow_usage: bool,
    recovered_usage: Option<serde_json::Value>,
    saw_content_text: bool,
    saw_reasoning_text: bool,
    saw_anthropic_tool_use: bool,
    saw_anthropic_message_delta: bool,
    open_anthropic_block_index: Option<i64>,
    saw_anthropic_stop: bool,
    repaired_truncation: bool,
    last_id: Option<String>,
    last_model: Option<String>,
    last_created: Option<i64>,
    telemetry: Option<StreamTelemetry>,
}

impl<S> Drop for SseSanitizerStream<S> {
    fn drop(&mut self) {
        if let Some(ref mut tel) = self.telemetry {
            if !tel.flushed {
                let elapsed_s = tel.started.elapsed().as_secs_f64();
                let detail = format!(
                    "客户端在 {:.1}s 处主动断开了连接（已收到思考 {} 字 / 正文 {} 字 / 工具调用 {} 次）。常见原因：手动点停止，或客户端自身超时。",
                    elapsed_s, tel.reasoning_chars, tel.content_chars, tel.tool_call_count
                );
                tel.flush_with_outcome(
                    "客户端主动取消".to_string(),
                    "client_cancelled".to_string(),
                    "客户端主动中断或取消".to_string(),
                    Some(detail),
                );
            }
        }
    }
}

impl<S> SseSanitizerStream<S>
where
    S: Stream<Item = Result<axum::body::Bytes, reqwest::Error>> + Unpin,
{
    #[allow(dead_code)]
    fn new(inner: S) -> Self {
        Self::create(inner, None)
    }

    fn with_telemetry(inner: S, telemetry: StreamTelemetry) -> Self {
        Self::create(inner, Some(telemetry))
    }

    fn create(inner: S, telemetry: Option<StreamTelemetry>) -> Self {
        Self {
            inner: Box::pin(inner),
            buf: Vec::with_capacity(4096),
            scan_from: 0,
            pending_out: std::collections::VecDeque::new(),
            pending_err: None,
            upstream_done: false,
            finalized: false,
            is_anthropic: false,
            saw_openai_chunk: false,
            saw_responses_event: false,
            saw_responses_completed: false,
            saw_tool_calls: false,
            seen_tool_indices: std::collections::HashSet::new(),
            hinted_finish_reason: None,
            observed_finish_reason: None,
            saw_finish_reason: false,
            saw_done_marker: false,
            saw_usage: false,
            forwarded_usage: false,
            allow_usage: true,
            recovered_usage: None,
            saw_content_text: false,
            saw_reasoning_text: false,
            saw_anthropic_tool_use: false,
            saw_anthropic_message_delta: false,
            open_anthropic_block_index: None,
            saw_anthropic_stop: false,
            repaired_truncation: false,
            last_id: None,
            last_model: None,
            last_created: None,
            telemetry,
        }
    }

    fn drain_complete_events(&mut self) {
        // Retain up to three bytes of overlap for a split CRLF/CRLF separator.
        // Move the remainder once per batch, never once per event.
        let mut buf = std::mem::take(&mut self.buf);
        let mut start = 0;
        let mut scan = self.scan_from;
        while let Some((offset, width)) = find_sse_event_boundary(&buf[scan..]) {
            let end = scan + offset;
            if end - start > MAX_SSE_EVENT {
                self.reject_oversized_event();
                return;
            }
            if let Some(clean) = self.process_sse_event(&buf[start..end]) {
                self.pending_out.push_back(clean.into());
            }
            start = end + width;
            scan = start;
        }
        if buf.len() - start > MAX_SSE_EVENT + 3 {
            self.reject_oversized_event();
            return;
        }
        buf.drain(..start);
        self.scan_from = buf.len().saturating_sub(3);
        if buf.capacity() > 512 * 1024 && buf.len() < 65536 {
            buf.shrink_to(65536);
        }
        self.buf = buf;
    }

    fn reject_oversized_event(&mut self) {
        self.upstream_done = true;
        self.finalized = true;
        let message = "单个 SSE 事件超过 16 MiB，已停止接收";
        if let Some(tel) = self.telemetry.as_mut() {
            tel.flush_with_outcome("流事件过大".into(), "event_too_large".into(),
                "异常中断".into(), Some(message.into()));
        }
        self.pending_err = Some(std::io::Error::new(std::io::ErrorKind::InvalidData, message));
    }

    fn has_explicit_completion(&self) -> bool {
        self.saw_finish_reason
            || self.saw_done_marker
            || self.saw_anthropic_stop
            || self.saw_anthropic_message_delta
            || self.saw_responses_completed
    }

    fn report_interruption(&mut self, kind: std::io::ErrorKind, message: &str) {
        if self.saw_openai_chunk && !self.is_anthropic && !self.saw_responses_event {
            // Keep the HTTP stream readable: a body error can discard already
            // queued deltas and surfaces in SDKs as an opaque socket reset.
            self.emit_chat_usage();
            let error = json!({"error":{
                "type":"upstream_error", "code":"incomplete_stream", "message":message
            }});
            self.pending_out.push_back(format!("data: {error}\n\n").into());
        } else {
            self.pending_err = Some(std::io::Error::new(kind, message.to_owned()));
        }
    }

    fn finalize_stream(&mut self, upstream_err: Option<String>) {
        if self.finalized {
            return;
        }
        if self.buf.len() > MAX_SSE_EVENT {
            self.reject_oversized_event();
            return;
        }
        self.finalized = true;

        // Process any trailing unterminated buffer (this is where WrdVPN truncates the last chunk)
        let had_trailing_partial = !self.buf.is_empty();
        if had_trailing_partial {
            let trailing = std::mem::take(&mut self.buf);
            if let Some(clean) = self.process_sse_event(&trailing) {
                self.pending_out.push_back(axum::body::Bytes::from(clean));
            }
        }

        // Case 1: Hard upstream transport error BEFORE explicit completion -> propagate error to client!
        // Never fake `finish_reason: "stop"` when a long reasoning / agent run actually broke mid-stream.
        if let Some(err_msg) = upstream_err {
            if !self.has_explicit_completion() {
                if let Some(ref mut tel) = self.telemetry {
                    let elapsed_s = tel.started.elapsed().as_secs_f64();
                    let detail = format!(
                        "上游流在 {:.1}s 处连接断开（{}）。已收到思考 {} 字 / 正文 {} 字 / 工具调用 {} 次。常见原因：学校 WebVPN 长连接超时或上游服务重置。",
                        elapsed_s, err_msg, tel.reasoning_chars, tel.content_chars, tel.tool_call_count
                    );
                    tel.flush_with_outcome(
                        "流中途中断".to_string(),
                        "upstream_error".to_string(),
                        "异常中断：上游流中途断开".to_string(),
                        Some(detail),
                    );
                }
                self.report_interruption(
                    std::io::ErrorKind::ConnectionReset,
                    "上游连接中断，回答未完成，请重试。",
                );
                return;
            }
        }

        // Case 2: Premature EOF where upstream closed silently after only emitting reasoning (or nothing)
        // with zero final content, zero tool calls, no finish_reason, and no usage tail.
        let has_tail_hint = self.has_explicit_completion()
            || self.hinted_finish_reason.is_some()
            || self.saw_usage;
        let has_deliverable_output =
            self.saw_content_text || self.saw_tool_calls || self.saw_anthropic_tool_use;

        if !has_tail_hint && !has_deliverable_output && (self.saw_openai_chunk || self.is_anthropic)
        {
            if let Some(ref mut tel) = self.telemetry {
                let elapsed_s = tel.started.elapsed().as_secs_f64();
                let reason_label = if self.saw_reasoning_text {
                    "异常中断：仅输出思考未出正文即断开"
                } else {
                    "异常中断：上游提前断开未返回内容"
                };
                let detail = format!(
                    "上游在 {:.1}s 处无结束标记直接断开（未返回 finish_reason）。已收到思考 {} 字 / 正文 0 字 / 工具调用 0 次。可能是学校 WebVPN 长思考超时掐断或上游推理中断，请降低思考强度或重试。",
                    elapsed_s, tel.reasoning_chars
                );
                tel.flush_with_outcome(
                    "思考中途断开".to_string(),
                    "premature_eof".to_string(),
                    reason_label.to_string(),
                    Some(detail),
                );
            }
            self.report_interruption(
                std::io::ErrorKind::UnexpectedEof,
                "上游在返回正文或工具调用前断开，请重试。",
            );
            return;
        }

        if self.is_anthropic {
            if let Some(idx) = self.open_anthropic_block_index.take() {
                let close_block = format!(
                    "event: content_block_stop\ndata: {{\"type\":\"content_block_stop\",\"index\":{idx}}}\n\n"
                );
                self.pending_out.push_back(axum::body::Bytes::from(close_block));
                self.repaired_truncation = true;
            }
            if !self.saw_anthropic_message_delta {
                let stop_reason = if self.saw_anthropic_tool_use {
                    "tool_use"
                } else {
                    "end_turn"
                };
                let mut usage = json!({"output_tokens":0});
                if let Some(tel) = &self.telemetry {
                    if let Some(n) = tel.output_tokens.or_else(|| tel.estimated_output_tokens()) {
                        usage["output_tokens"] = n.into();
                        if tel.output_tokens.is_none() { usage["estimated"] = true.into(); }
                    }
                }
                let event = json!({"type":"message_delta","delta":{"stop_reason":stop_reason,"stop_sequence":null},"usage":usage});
                let delta_ev = format!("event: message_delta\ndata: {event}\n\n");
                self.pending_out.push_back(axum::body::Bytes::from(delta_ev));
                self.saw_anthropic_message_delta = true;
                self.repaired_truncation = true;
                if self.observed_finish_reason.is_none() {
                    self.observed_finish_reason = Some(stop_reason.to_string());
                }
            }
            if !self.saw_anthropic_stop {
                let stop_ev = "event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n";
                self.pending_out.push_back(axum::body::Bytes::from(stop_ev));
                self.saw_anthropic_stop = true;
                self.repaired_truncation = true;
            }
        } else if self.saw_openai_chunk && !self.saw_done_marker {
            self.finish_openai();
            self.pending_out
                .push_back(axum::body::Bytes::from_static(b"data: [DONE]\n\n"));
            self.saw_done_marker = true;
            self.repaired_truncation = true;
        }

        if let Some(ref mut tel) = self.telemetry {
            let raw_reason = self
                .observed_finish_reason
                .clone()
                .or_else(|| self.hinted_finish_reason.clone())
                .unwrap_or_else(|| {
                    if self.saw_responses_completed {
                        "completed".to_string()
                    } else if self.saw_tool_calls || self.saw_anthropic_tool_use {
                        "tool_calls".to_string()
                    } else {
                        "stop".to_string()
                    }
                });

            let (finish_reason, finish_label, note, error_detail) = if self.repaired_truncation
                && raw_reason == "tool_calls"
            {
                (
                    "tool_calls".to_string(),
                    format!("工具调用（尾包截断已补齐 · {} 次）", tel.tool_call_count.max(1)),
                    "工具调用（已补尾）".to_string(),
                    Some("学校 WebVPN 截断了末尾帧，助手已自动补齐 tool_calls 结束标记。若客户端仍中断，请检查工具参数是否过大或切换低思考强度。".to_string()),
                )
            } else if self.repaired_truncation {
                (
                    "truncated_repaired".to_string(),
                    "尾部被VPN截断，已自动补齐".to_string(),
                    "流式完成（已补尾）".to_string(),
                    Some(format!(
                        "学校 WebVPN 截断了流末尾帧（原始原因: {}），助手已自动补齐结束标记。已收到思考 {} 字 / 正文 {} 字。",
                        raw_reason, tel.reasoning_chars, tel.content_chars
                    )),
                )
            } else {
                let (label, short_note, extra) = describe_finish_reason(
                    &raw_reason,
                    tel.reasoning_chars,
                    tel.content_chars,
                    tel.tool_call_count,
                );
                (raw_reason, label, short_note, extra)
            };

            tel.flush_with_outcome(note, finish_reason, finish_label, error_detail);
        }
    }

    fn finish_openai(&mut self) {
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
            self.pending_out.push_back(axum::body::Bytes::from(frame));
            self.saw_finish_reason = true;
            self.repaired_truncation = true;
            if self.observed_finish_reason.is_none() {
                self.observed_finish_reason = Some(inferred_reason.to_string());
            }
        }
        self.emit_chat_usage();
    }

    fn emit_chat_usage(&mut self) {
        if self.forwarded_usage || !self.allow_usage { return; }
        let recovered = self.recovered_usage.take();
        if recovered.is_some() { self.repaired_truncation = true; }
        if let Some(usage) = recovered.or_else(|| self.telemetry.as_ref()?.client_usage()) {
            let frame = json!({
                "id": self.last_id.as_deref().unwrap_or("chatcmpl-hfut-ai4s"),
                "object": "chat.completion.chunk",
                "created": self.last_created.unwrap_or_else(|| chrono::Utc::now().timestamp()),
                "model": self.last_model.as_deref().unwrap_or(DEFAULT_MODEL),
                "choices": [],
                "usage": usage,
            });
            self.pending_out.push_back(format!("data: {frame}\n\n").into());
            self.forwarded_usage = true;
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
            if self.saw_openai_chunk && !self.saw_done_marker && !self.is_anthropic
                && !self.saw_responses_event && !self.forwarded_usage && self.allow_usage
                && (self.recovered_usage.is_some() || self.telemetry.is_some()) {
                self.finish_openai();
            }
            self.saw_done_marker = true;
            return Some(b"data: [DONE]\n\n".to_vec());
        }

        // Strict JSON validation: capture finish_reason & usage hints before dropping malformed/truncated trailing frames
        let Ok(parsed) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            if let Some(ref mut tel) = self.telemetry {
                tel.absorb_truncated_usage_text(trimmed);
            }
            if trimmed.contains("\"usage\"") {
                self.saw_usage = true;
                if self.saw_openai_chunk && !self.forwarded_usage && !self.saw_done_marker
                    && !self.is_anthropic && !self.saw_responses_event
                {
                    if let Some(usage) = recover_chat_usage(trimmed) {
                        self.recovered_usage = Some(usage);
                    }
                }
            }
            if trimmed.contains("\"finish_reason\":\"tool_calls\"")
                || trimmed.contains("\"finish_reason\": \"tool_calls\"")
            {
                self.hinted_finish_reason = Some("tool_calls".to_string());
            } else if trimmed.contains("\"finish_reason\":\"length\"")
                || trimmed.contains("\"finish_reason\": \"length\"")
            {
                self.hinted_finish_reason = Some("length".to_string());
            } else if trimmed.contains("\"finish_reason\":\"stop\"")
                || trimmed.contains("\"finish_reason\": \"stop\"")
            {
                self.hinted_finish_reason = Some("stop".to_string());
            }
            if trimmed.contains("\"stop_reason\":\"tool_use\"")
                || trimmed.contains("\"stop_reason\": \"tool_use\"")
            {
                self.saw_anthropic_tool_use = true;
                self.hinted_finish_reason = Some("tool_use".to_string());
            } else if trimmed.contains("\"stop_reason\":\"end_turn\"")
                || trimmed.contains("\"stop_reason\": \"end_turn\"")
            {
                self.hinted_finish_reason = Some("end_turn".to_string());
            }
            return None;
        };

        if let Some(obj) = parsed.as_object() {
            if obj.get("usage").is_some_and(|v| v["prompt_tokens"].is_u64() && v["completion_tokens"].is_u64()) {
                self.forwarded_usage = true;
                self.recovered_usage = None;
            }
            if obj.get("usage").is_some_and(|v| !v.is_null())
                || obj
                    .get("message")
                    .and_then(|m| m.get("usage"))
                    .is_some_and(|v| !v.is_null())
                || obj
                    .get("response")
                    .and_then(|r| r.get("usage"))
                    .is_some_and(|v| !v.is_null())
            {
                self.saw_usage = true;
            }
            if let Some(ref mut tel) = self.telemetry {
                if let Some(usage) = obj.get("usage") {
                    tel.absorb_usage_value(usage);
                }
                if let Some(usage) = obj.get("message").and_then(|m| m.get("usage")) {
                    tel.absorb_usage_value(usage);
                }
                if let Some(usage) = obj.get("response").and_then(|r| r.get("usage")) {
                    tel.absorb_usage_value(usage);
                }
                if let Some(m) = obj
                    .get("model")
                    .or_else(|| obj.get("message").and_then(|x| x.get("model")))
                    .or_else(|| obj.get("response").and_then(|x| x.get("model")))
                    .and_then(|v| v.as_str())
                {
                    if !m.trim().is_empty() {
                        tel.response_model = Some(m.to_string());
                    }
                }
            }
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
                            let content_str = delta
                                .get("content")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            let reasoning_str = delta
                                .get("reasoning_content")
                                .or_else(|| delta.get("reasoning"))
                                .and_then(|v| v.as_str())
                                .unwrap_or("");

                            let mut tc_chars = 0u64;
                            let mut has_tc = false;
                            if let Some(arr) = delta.get("tool_calls").and_then(|v| v.as_array()) {
                                if !arr.is_empty() {
                                    has_tc = true;
                                    self.saw_tool_calls = true;
                                    for item in arr {
                                        let idx = item
                                            .get("index")
                                            .and_then(|x| x.as_i64())
                                            .unwrap_or(0);
                                        self.seen_tool_indices.insert(idx);
                                        if let Some(func) = item.get("function") {
                                            if let Some(name) =
                                                func.get("name").and_then(|s| s.as_str())
                                            {
                                                tc_chars += name.chars().count() as u64;
                                            }
                                            if let Some(args) =
                                                func.get("arguments").and_then(|s| s.as_str())
                                            {
                                                tc_chars += args.chars().count() as u64;
                                            }
                                        }
                                    }
                                }
                            }
                            if delta.get("function_call").is_some_and(|v| !v.is_null()) {
                                has_tc = true;
                                self.saw_tool_calls = true;
                                self.seen_tool_indices.insert(0);
                            }

                            if !content_str.is_empty() {
                                self.saw_content_text = true;
                            }
                            if !reasoning_str.is_empty() {
                                self.saw_reasoning_text = true;
                            }

                            if !content_str.is_empty() || !reasoning_str.is_empty() || has_tc {
                                if let Some(ref mut tel) = self.telemetry {
                                    tel.content_chars += content_str.chars().count() as u64;
                                    tel.reasoning_chars += reasoning_str.chars().count() as u64;
                                    tel.tool_call_chars += tc_chars;
                                    tel.tool_call_count = self.seen_tool_indices.len() as u32;
                                    tel.mark_first_token();
                                }
                            }
                        }
                        if let Some(fr) = choice.get("finish_reason").and_then(|v| v.as_str()) {
                            self.saw_finish_reason = true;
                            self.observed_finish_reason = Some(fr.to_string());
                        }
                    }
                }
            }
            match obj.get("type").and_then(|v| v.as_str()) {
                Some("content_block_delta") => {
                    self.is_anthropic = true;
                    let delta = obj.get("delta");
                    let dtype = delta
                        .and_then(|d| d.get("type"))
                        .and_then(|t| t.as_str())
                        .unwrap_or("");
                    match dtype {
                        "thinking_delta" => {
                            let s = delta
                                .and_then(|d| d.get("thinking"))
                                .and_then(|t| t.as_str())
                                .unwrap_or("");
                            if !s.is_empty() {
                                self.saw_reasoning_text = true;
                            }
                            if let Some(ref mut tel) = self.telemetry {
                                tel.reasoning_chars += s.chars().count() as u64;
                                tel.mark_first_token();
                            }
                        }
                        "input_json_delta" => {
                            let s = delta
                                .and_then(|d| d.get("partial_json"))
                                .and_then(|t| t.as_str())
                                .unwrap_or("");
                            if let Some(ref mut tel) = self.telemetry {
                                tel.tool_call_chars += s.chars().count() as u64;
                                tel.mark_first_token();
                            }
                        }
                        _ => {
                            let s = delta
                                .and_then(|d| d.get("text"))
                                .and_then(|t| t.as_str())
                                .unwrap_or("");
                            if !s.is_empty() {
                                self.saw_content_text = true;
                            }
                            if let Some(ref mut tel) = self.telemetry {
                                tel.content_chars += s.chars().count() as u64;
                                tel.mark_first_token();
                            }
                        }
                    }
                }
                Some("response.output_text.delta") => {
                    self.saw_responses_event = true;
                    let s = obj.get("delta").and_then(|v| v.as_str()).unwrap_or("");
                    if !s.is_empty() {
                        self.saw_content_text = true;
                    }
                    if let Some(ref mut tel) = self.telemetry {
                        tel.content_chars += s.chars().count() as u64;
                        tel.mark_first_token();
                    }
                }
                Some("response.reasoning_summary_text.delta")
                | Some("response.reasoning_text.delta") => {
                    self.saw_responses_event = true;
                    let s = obj.get("delta").and_then(|v| v.as_str()).unwrap_or("");
                    if !s.is_empty() {
                        self.saw_reasoning_text = true;
                    }
                    if let Some(ref mut tel) = self.telemetry {
                        tel.reasoning_chars += s.chars().count() as u64;
                        tel.mark_first_token();
                    }
                }
                Some("response.completed") => {
                    self.saw_responses_event = true;
                    self.saw_responses_completed = true;
                    self.observed_finish_reason = Some("completed".to_string());
                }
                Some("response.incomplete") => {
                    self.saw_responses_event = true;
                    self.saw_responses_completed = true;
                    self.observed_finish_reason = Some("incomplete".to_string());
                }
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
                        let idx = obj.get("index").and_then(|v| v.as_i64()).unwrap_or(0);
                        self.seen_tool_indices.insert(idx);
                        if let Some(ref mut tel) = self.telemetry {
                            tel.tool_call_count = self.seen_tool_indices.len() as u32;
                        }
                    }
                }
                Some("content_block_stop") => {
                    self.is_anthropic = true;
                    self.open_anthropic_block_index = None;
                }
                Some("message_delta") => {
                    self.is_anthropic = true;
                    if let Some(sr) = obj
                        .get("delta")
                        .and_then(|d| d.get("stop_reason"))
                        .and_then(|v| v.as_str())
                    {
                        self.saw_anthropic_message_delta = true;
                        self.observed_finish_reason = Some(sr.to_string());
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
            if let Some(frame) = this.pending_out.pop_front() {
                return Poll::Ready(Some(Ok(frame)));
            }
            if let Some(err) = this.pending_err.take() {
                return Poll::Ready(Some(Err(err)));
            }
            if this.upstream_done {
                if !this.finalized {
                    this.finalize_stream(None);
                    continue;
                }
                return Poll::Ready(None);
            }

            match this.inner.as_mut().poll_next(cx) {
                Poll::Ready(Some(Ok(chunk))) => {
                    this.buf.extend_from_slice(&chunk);
                    this.drain_complete_events();
                }
                Poll::Ready(Some(Err(e))) => {
                    this.upstream_done = true;
                    this.finalize_stream(Some(e.to_string()));
                }
                Poll::Ready(None) => {
                    this.upstream_done = true;
                    this.finalize_stream(None);
                }
                Poll::Pending => return Poll::Pending,
            }
        }
    }
}

fn is_inference_path(path: &str) -> bool {
    path.contains("/chat/completions")
        || path.contains("/messages")
        || path.contains("/responses")
        || path.contains("/completions")
}

fn classify_request_kind(path: &str, is_sse: bool) -> String {
    if path.contains("/models") {
        "模型列表".to_string()
    } else if path.contains("/messages") {
        if is_sse {
            "Anthropic 流式".to_string()
        } else {
            "Anthropic 非流式".to_string()
        }
    } else if path.contains("/responses") {
        if is_sse {
            "Responses 流式".to_string()
        } else {
            "Responses 非流式".to_string()
        }
    } else if path.contains("/chat/completions") || path.contains("/completions") {
        if is_sse {
            "对话流式".to_string()
        } else {
            "对话非流式".to_string()
        }
    } else if path.contains("/embeddings") {
        "向量嵌入".to_string()
    } else {
        "通用转发".to_string()
    }
}

fn extract_model_from_request_body(body: &[u8]) -> Option<String> {
    if body.is_empty() || body.len() > 2 * 1024 * 1024 {
        return None;
    }
    #[derive(serde::Deserialize)]
    struct RequestModel {
        model: String,
    }
    serde_json::from_slice::<RequestModel>(body)
        .ok()
        .map(|v| v.model)
        .filter(|s| !s.trim().is_empty())
}

fn request_stream_usage(path: &str, bytes: axum::body::Bytes) -> (axum::body::Bytes, bool) {
    if !path.trim_end_matches('/').ends_with("/chat/completions") {
        return (bytes, true);
    }
    let Ok(mut body) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return (bytes, false);
    };
    if body["stream"] != true {
        return (bytes, false);
    }
    if let Some(value) = body.pointer("/stream_options/include_usage") {
        return (bytes, value != false);
    }
    if body["stream_options"].is_null() || body["stream_options"].is_object() {
        body["stream_options"]["include_usage"] = true.into();
        if let Ok(encoded) = serde_json::to_vec(&body) {
            return (encoded.into(), true);
        }
    }
    (bytes, true)
}

fn estimate_input_tokens_from_body(body: &[u8]) -> Option<u64> {
    if body.is_empty() || body.len() > 8 * 1024 * 1024 {
        return None;
    }
    // Fast mixed-language heuristic from UTF-8 JSON bytes (~1 token per 3.4 bytes for mixed JSON/CJK/code)
    let est = ((body.len() as f64) / 3.4).round().max(1.0) as u64;
    Some(est)
}

fn http_error_label(status: u16) -> String {
    match status {
        400 => "请求参数不被该模型支持 (HTTP 400)".to_string(),
        401 => "认证失败或密钥无效 (HTTP 401)".to_string(),
        403 => "密钥未授权该模型或权限不足 (HTTP 403)".to_string(),
        404 => "接口路径或模型不存在 (HTTP 404)".to_string(),
        413 => "上下文或图片请求体过大 (HTTP 413)".to_string(),
        429 => "触发限流或并发过高 (HTTP 429)".to_string(),
        500..=599 => format!("学校上游或移动云网关临时错误 (HTTP {status})"),
        _ => format!("上游返回异常状态 (HTTP {status})"),
    }
}

fn extract_error_summary(bytes: &[u8], status: u16) -> Option<String> {
    if let Ok(val) = serde_json::from_slice::<serde_json::Value>(bytes) {
        let msg = val
            .get("error")
            .and_then(|e| e.get("message").or_else(|| e.as_str().map(|_| e)))
            .and_then(|v| v.as_str())
            .or_else(|| val.get("message").and_then(|v| v.as_str()))
            .or_else(|| val.get("detail").and_then(|v| v.as_str()));
        if let Some(m) = msg {
            let clean: String = m.trim().chars().take(220).collect();
            if !clean.is_empty() {
                return Some(format!("上游原文（HTTP {status}）：{clean}"));
            }
        }
    }
    let raw = String::from_utf8_lossy(bytes);
    let clean: String = raw
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(200)
        .collect();
    if clean.is_empty() {
        None
    } else {
        Some(format!("上游返回（HTTP {status}）：{clean}"))
    }
}

fn describe_finish_reason(
    reason: &str,
    reasoning_chars: u64,
    content_chars: u64,
    tool_call_count: u32,
) -> (String, String, Option<String>) {
    match reason {
        "stop" | "end_turn" | "completed" => {
            if content_chars == 0 && tool_call_count == 0 && reasoning_chars > 0 {
                (
                    "思考结束但未输出正文 (stop)".to_string(),
                    "仅思考无正文".to_string(),
                    Some(format!(
                        "模型输出了 {} 字思考过程后直接返回结束标记（正文 0 字、工具调用 0 次）。若在 WorkBuddy 等 Agent 中出现「已完成但无结果」，常见原因是该轮思考被上限或上游策略提前截停，可降低思考强度或重试。",
                        reasoning_chars
                    )),
                )
            } else {
                ("正常回答完毕".to_string(), "流式完成".to_string(), None)
            }
        }
        "tool_calls" | "tool_use" => (
            format!("触发工具调用（{} 次）", tool_call_count.max(1)),
            "调用工具".to_string(),
            None,
        ),
        "length" | "max_tokens" | "incomplete" => (
            "达到最大输出长度被截断".to_string(),
            "长度截断".to_string(),
            Some("模型输出触达 max_tokens 上限被截断，请在客户端调大「最大输出 Token」后重试。".to_string()),
        ),
        "content_filter" => (
            "触发内容安全过滤".to_string(),
            "安全过滤".to_string(),
            Some("学校或移动云安全围栏拦截了该次生成内容。".to_string()),
        ),
        other => (
            format!("结束状态: {other}"),
            format!("结束({other})"),
            None,
        ),
    }
}

fn extract_non_stream_metrics(
    bytes: &[u8],
    total_ms: u64,
    request_model: Option<String>,
    estimated_input_tokens: Option<u64>,
    request_kind: &str,
) -> Option<LogMetricsUpdate> {
    let val = serde_json::from_slice::<serde_json::Value>(bytes).ok()?;
    let usage = val
        .get("usage")
        .or_else(|| val.get("response").and_then(|r| r.get("usage")));
    let input_tokens = usage
        .and_then(|u| {
            u.get("prompt_tokens")
                .or_else(|| u.get("input_tokens"))
                .and_then(|x| x.as_u64())
        })
        .or(estimated_input_tokens);
    let output_tokens = usage.and_then(|u| {
        u.get("completion_tokens")
            .or_else(|| u.get("output_tokens"))
            .and_then(|x| x.as_u64())
    });
    let reasoning_tokens = usage.and_then(|u| {
        u.get("completion_tokens_details")
            .or_else(|| u.get("output_tokens_details"))
            .and_then(|d| d.get("reasoning_tokens"))
            .and_then(|x| x.as_u64())
    });
    let cached_tokens = usage.and_then(|u| {
        u.get("prompt_tokens_details")
            .or_else(|| u.get("input_tokens_details"))
            .and_then(|d| d.get("cached_tokens"))
            .and_then(|x| x.as_u64())
            .or_else(|| {
                u.get("prompt_cache_hit_tokens")
                    .or_else(|| u.get("cache_read_input_tokens"))
                    .and_then(|x| x.as_u64())
            })
    });
    let ttft_ms = usage
        .and_then(|u| u.get("time_to_first_token_ms").and_then(|x| x.as_u64()))
        .or(Some(total_ms));
    let upstream_tpot = usage
        .and_then(|u| u.get("time_per_output_token_ms").and_then(|x| x.as_f64()))
        .filter(|v| *v > 0.0);
    let model = val
        .get("model")
        .and_then(|m| m.as_str())
        .map(|s| s.to_string())
        .or(request_model);
    let finish_raw = val
        .get("choices")
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
        .and_then(|c| c.get("finish_reason"))
        .and_then(|s| s.as_str())
        .or_else(|| val.get("stop_reason").and_then(|s| s.as_str()))
        .unwrap_or("stop")
        .to_string();
    let (finish_label, _, err_detail) = describe_finish_reason(&finish_raw, 0, 1, 0);
    let tps = compute_tokens_per_sec(output_tokens, total_ms, None, upstream_tpot, 0);

    Some(LogMetricsUpdate {
        duration_ms: total_ms,
        note: Some("非流式完成".to_string()),
        model,
        request_kind: Some(request_kind.to_string()),
        finish_reason: Some(finish_raw),
        finish_label: Some(finish_label),
        ttft_ms,
        tokens_per_sec: tps,
        input_tokens,
        output_tokens,
        reasoning_tokens,
        cached_tokens,
        tokens_estimated: Some(usage.is_none()),
        error_detail: err_detail,
        ..Default::default()
    })
}

/// Tokens per second between the first and the last content chunk.
/// `content_chunks` is how many stream chunks carried output.
fn compute_tokens_per_sec(
    output_tokens: Option<u64>,
    total_ms: u64,
    ttft_ms: Option<u64>,
    upstream_tpot_ms: Option<f64>,
    content_chunks: u64,
) -> Option<f64> {
    if let Some(out) = output_tokens {
        if out > 0 {
            // A single chunk leaves no window after the first token: dividing
            // by the few milliseconds left reports absurd speeds. Fall back to
            // the whole request, exactly like a non-streamed response.
            let gen_ms = match ttft_ms {
                Some(t) if content_chunks > 1 && total_ms > t + 5 => total_ms - t,
                _ => total_ms.max(1),
            };
            let raw = (out as f64) / (gen_ms as f64 / 1000.0);
            return Some((raw * 10.0).round() / 10.0);
        }
    }
    if let Some(tpot) = upstream_tpot_ms {
        if tpot > 0.0 {
            let raw = 1000.0 / tpot;
            return Some((raw * 10.0).round() / 10.0);
        }
    }
    None
}

// Only close the JSON at a confirmed member boundary. EOF after digits may
// mean the VPN cut through a number, even when those digits parse as a u64.
fn recover_chat_usage(raw: &str) -> Option<serde_json::Value> {
    let (_, tail) = raw.split_once("\"usage\"")?;
    let fields = tail.trim_start().strip_prefix(':')?.trim_start().strip_prefix('{')?;
    let mut depth = 0usize;
    let mut quoted = false;
    let mut escaped = false;
    let mut boundary = None;
    for (i, byte) in fields.bytes().enumerate() {
        if escaped {
            escaped = false;
        } else if quoted && byte == b'\\' {
            escaped = true;
        } else if byte == b'"' {
            quoted = !quoted;
        } else if !quoted {
            match byte {
                b'{' | b'[' => depth += 1,
                b'}' | b',' if depth == 0 => {
                    boundary = Some(i);
                    if byte == b'}' {
                        break;
                    }
                }
                b'}' | b']' => depth = depth.checked_sub(1)?,
                _ => {}
            }
        }
    }
    let end = raw.len() - fields.len() + boundary?;
    let mut prefix = raw[..end].to_owned();
    prefix.push_str("}}");
    let mut frame: serde_json::Value = serde_json::from_str(&prefix).ok()?;
    let mut usage = frame.get_mut("usage")?.take();
    let input = usage.get("prompt_tokens")?.as_u64()?;
    let output = usage.get("completion_tokens")?.as_u64()?;
    if usage.get("total_tokens").is_none() {
        usage["total_tokens"] = input.checked_add(output)?.into();
    }
    Some(usage)
}

fn extract_u64_json_field(raw: &str, key: &str) -> Option<u64> {
    let needle = format!("\"{key}\"");
    let start = raw.find(&needle)? + needle.len();
    let rest = raw[start..].trim_start();
    let after_colon = rest.strip_prefix(':')?.trim_start();
    let digits: String = after_colon
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.is_empty() || !after_colon[digits.len()..].trim_start().starts_with([',', '}']) {
        None
    } else {
        digits.parse::<u64>().ok()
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

    #[test]
    fn chat_requests_usage_without_overriding_client_preferences() {
        let path = "/v1/chat/completions";
        let (bytes, enabled) = request_stream_usage(path, r#"{"stream":true,"stream_options":{"other":1}}"#.into());
        let parsed: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert!(enabled);
        assert_eq!(parsed["stream_options"], json!({"other":1,"include_usage":true}));
        let raw = r#"{"stream":true,"stream_options":{"include_usage":false}}"#;
        let (bytes, enabled) = request_stream_usage(path, raw.into());
        assert!(!enabled);
        assert_eq!(bytes, raw);
        for path in ["/v1/messages", "/v1/responses"] {
            assert_eq!(request_stream_usage(path, raw.into()).0, raw);
        }
    }

    #[test]
    fn never_replay_ambiguous_generation() {
        assert!(!retryable_transport(&Method::POST, false, true, false));
        assert!(!retryable_transport(&Method::POST, true, true, true));
        assert!(retryable_transport(&Method::POST, true, true, false));
        assert!(retryable_transport(&Method::GET, false, true, false));
    }

    #[tokio::test]
    async fn large_response_preserves_prefix_and_tail() {
        let chunks = [b"abc", b"def", b"ghi"].map(|b| Ok(axum::body::Bytes::from_static(b)));
        let result = inspect_body(stream::iter(chunks), 4).await.unwrap();
        let InspectedBody::Passthrough(body) = result else { panic!("expected streaming") };
        assert_eq!(&axum::body::to_bytes(body, 9).await.unwrap()[..], b"abcdefghi");
    }

    #[tokio::test]
    async fn sse_handles_split_crlf_and_batched_events_in_order() {
        let chunks = [": one\r", "\n", "\r", "\n: two\n\n: three\n\n"]
            .map(|s| Ok(axum::body::Bytes::from_static(s.as_bytes())));
        let mut output = SseSanitizerStream::new(stream::iter(chunks));
        for expected in [": one\n\n", ": two\n\n", ": three\n\n"] {
            assert_eq!(output.next().await.unwrap().unwrap().as_ref(), expected.as_bytes());
        }
        assert!(output.next().await.is_none());
    }

    #[tokio::test]
    async fn oversized_event_fails_without_fake_completion() {
        let bytes = axum::body::Bytes::from(vec![b'x'; MAX_SSE_EVENT + 4]);
        let mut output = SseSanitizerStream::new(stream::iter([Ok(bytes)]));
        assert_eq!(output.next().await.unwrap().unwrap_err().kind(), std::io::ErrorKind::InvalidData);
        assert!(output.next().await.is_none());
    }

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

    #[tokio::test]
    async fn recovers_usage_before_done_once_without_buffering_text() {
        let first = "data: {\"id\":\"abc\",\"model\":\"m\",\"created\":42,\"choices\":[{\"delta\":{\"content\":\"Hi\"}}]}\n\n";
        let tail = r#"data: {"choices":[{"finish_reason":"stop"}],"usage":{"prompt_tokens":31,"completion_tokens":37,"completion_tokens_details":{"reasoning_tokens":25},"time_per_out"#;
        let normal = "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":31,\"completion_tokens\":41,\"total_tokens\":72}}\n\n";
        for (suffix, total) in [
            (String::new(), 68),
            ("\n\ndata: [DONE]\n\n".into(), 68),
            (format!("\n\n{normal}data: [DONE]\n\n"), 72),
        ] {
            let chunks = vec![Ok(first.into()), Ok(tail.into()), Ok(suffix.into())];
            let mut output = SseSanitizerStream::new(stream::iter(chunks));
            assert_eq!(output.next().await.unwrap().unwrap(), first);
            let mut frames = Vec::new();
            while let Some(item) = output.next().await {
                frames.push(String::from_utf8(item.unwrap().to_vec()).unwrap());
            }
            assert_eq!(frames.pop().unwrap(), "data: [DONE]\n\n");
            let parsed: Vec<serde_json::Value> = frames.iter().map(|frame| {
                serde_json::from_str(frame.strip_prefix("data: ").unwrap()).unwrap()
            }).collect();
            let usage: Vec<_> = parsed.iter().filter(|v| v.get("usage").is_some()).collect();
            assert_eq!(usage.len(), 1);
            assert_eq!(usage[0]["usage"]["total_tokens"], total);
            if total == 68 {
                assert_eq!(parsed[0]["choices"][0]["finish_reason"], "stop");
                assert_eq!(parsed[1]["choices"], json!([]));
                assert_eq!(parsed[1]["id"], "abc");
                assert_eq!(parsed[1]["usage"]["completion_tokens_details"]["reasoning_tokens"], 25);
            }
        }
    }

    #[test]
    fn rejects_incomplete_counts_and_nested_usage() {
        let cut = r#"{"usage":{"prompt_tokens":31,"completion_tokens":3"#;
        assert!(recover_chat_usage(cut).is_none());
        assert!(extract_u64_json_field(cut, "completion_tokens").is_none());
        assert!(recover_chat_usage(r#"{"delta":{"usage":{"prompt_tokens":31,"completion_tokens":37,"x"#).is_none());
        let closed = r#"{"usage":{"prompt_tokens":31,"completion_tokens":37,"total_tokens":68}"#;
        assert_eq!(recover_chat_usage(closed).unwrap()["total_tokens"], 68);
    }

    #[test]
    fn extracts_metrics_from_wrdvpn_truncated_usage_tail() {
        let truncated = r#"{"id":"chatcmpl-1","object":"chat.completion.chunk","created":1798197471,"model":"deepseek-v4.1-flash-1017","choices":[{"index":0,"delta":{"content":""},"finish_reason":"stop"}],"usage":{"prompt_tokens":31,"completion_tokens":37,"total_tokens":68,"completion_tokens_details":{"reasoning_tokens":25},"time_to_first_token_ms":350,"time_per_output_t"#;
        assert_eq!(extract_u64_json_field(truncated, "prompt_tokens"), Some(31));
        assert_eq!(recover_chat_usage(truncated).unwrap()["total_tokens"], 68);
        assert_eq!(extract_u64_json_field(truncated, "completion_tokens"), Some(37));
        assert_eq!(extract_u64_json_field(truncated, "reasoning_tokens"), Some(25));
        assert_eq!(extract_u64_json_field(truncated, "time_to_first_token_ms"), Some(350));

        let speed = compute_tokens_per_sec(Some(37), 1350, Some(350), None, 40).unwrap();
        assert!((speed - 37.0).abs() < 0.01);
        let speed_tpot = compute_tokens_per_sec(None, 1350, Some(350), Some(20.0), 0).unwrap();
        assert!((speed_tpot - 50.0).abs() < 0.01);
    }

    #[test]
    fn single_frame_stream_reports_speed_over_the_whole_request() {
        // A tool call that arrived in one frame after 2.76 s used to be
        // divided by the 31 ms left after "first token": about 10,000 tok/s.
        let burst = compute_tokens_per_sec(Some(313), 2791, Some(2760), None, 1).unwrap();
        assert!((burst - 112.1).abs() < 0.1);
        // Genuinely streamed output keeps the first-to-last-token window.
        let streamed = compute_tokens_per_sec(Some(313), 2791, Some(2760), None, 40).unwrap();
        assert!(streamed > 10000.0);
    }

    #[tokio::test]
    async fn does_not_fake_stop_when_reasoning_only_stream_aborts_prematurely() {
        let raw_chunks = vec![
            Ok(axum::body::Bytes::from_static(
                b"data: {\"id\":\"chatcmpl-abort\",\"object\":\"chat.completion.chunk\",\"created\":1798220400,\"model\":\"deepseek-v4.1-flash-1017\",\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"reasoning_content\":\"Let me inspect the repository...\"},\"finish_reason\":null}]}\n\n",
            )),
        ];

        let mut sanitized = SseSanitizerStream::new(stream::iter(raw_chunks));
        let mut collected = String::new();
        while let Some(item) = sanitized.next().await {
            collected.push_str(&String::from_utf8(item.unwrap().to_vec()).unwrap());
        }

        assert!(collected.contains("Let me inspect"));
        let last = collected.trim().rsplit_once("data: ").unwrap().1;
        let frame: serde_json::Value = serde_json::from_str(last).unwrap();
        assert_eq!(frame["error"]["code"], "incomplete_stream");
        assert!(!collected.contains("\"finish_reason\":\"stop\""));
        assert!(!collected.contains("data: [DONE]"));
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

    Ok((classify_probe(status, &ctype)?, headers))
}

fn classify_probe(status: u16, content_type: &str) -> Result<bool, String> {
    // /v1/models is probed without an API key. JSON authentication errors
    // come from the model service and are distinct from a WebVPN login page.
    match status {
        301 | 302 | 303 | 307 | 308 => Ok(false),
        200 | 401 | 403 if content_type.contains("text/html") => Ok(false),
        200 | 401 | 403
            if content_type.contains("application/json") || content_type.contains("+json") =>
        {
            Ok(true)
        }
        _ => Err(format!(
            "暂时无法确认 WebVPN 会话（HTTP {status}），请稍后重试。"
        )),
    }
}

#[test]
fn session_probe_distinguishes_gateway_errors_from_login() {
    assert_eq!(classify_probe(302, ""), Ok(false));
    assert_eq!(classify_probe(200, "text/html; charset=utf-8"), Ok(false));
    for status in [200, 401, 403] {
        assert_eq!(classify_probe(status, "application/json"), Ok(true));
    }
    for status in [404, 408, 429, 502, 503, 504] {
        assert!(classify_probe(status, "text/html").is_err());
        assert!(classify_probe(status, "application/json").is_err());
    }
    assert!(classify_probe(200, "text/plain").is_err());
}

#[test]
fn html_page_only_expires_session_once_confirmed() {
    assert!(session_is_expired(true, false, false, false));
    assert!(!session_is_expired(false, false, true, true));
    // A firewall block page with a live, or merely unverified, session.
    assert!(!session_is_expired(false, true, false, false));
    assert!(session_is_expired(false, true, false, true));
    assert!(session_is_expired(false, true, true, false));
}

/// An HTML page is only trusted as a logout signal once the session is known
/// to be gone: a redirect proves it, and an HTML 200/401/403 must be confirmed
/// by a second request (or follow an earlier confirmed expiry).
fn session_is_expired(
    redirect: bool,
    html_page: bool,
    already_expired: bool,
    confirmed_dead: bool,
) -> bool {
    redirect || (html_page && (already_expired || confirmed_dead))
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
