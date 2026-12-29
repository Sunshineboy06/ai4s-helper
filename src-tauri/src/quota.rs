use crate::state::{SessionState, SharedState, DEFAULT_UPSTREAM, TICKET_COOKIE_NAME};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};

const LOGIN_REQUIRED: &str = "请打开 AI4S 平台完成登录，再校准额度";

#[derive(Deserialize, Serialize)]
pub struct DailyQuota {
    usage_day: String,
    daily_token_used: u64,
    daily_token_limit: Option<u64>,
    unlimited: bool,
    #[serde(skip_deserializing)]
    server_ms: i64,
}

#[tauri::command]
pub async fn get_daily_quota(
    app: AppHandle,
    state: State<'_, SharedState>,
    auto_login: Option<bool>,
) -> Result<DailyQuota, String> {
    let epoch = {
        let guard = state.inner.read().await;
        if guard.session_state != SessionState::Connected {
            return Err("请先连接 WebVPN".into());
        }
        if guard.config.upstream_url.trim_end_matches('/') != DEFAULT_UPSTREAM {
            return Err("自定义上游不支持学校额度校准".into());
        }
        guard.session_epoch
    };
    let result = read_bill(&app, &state, epoch).await;
    if auto_login != Some(true) || result.as_ref().err().map(String::as_str) != Some(LOGIN_REQUIRED)
    {
        return result;
    }
    let guard = state.inner.read().await;
    if guard.session_epoch != epoch || guard.session_state != SessionState::Connected {
        return Err("会话已更新，请重新校准".into());
    }
    drop(guard);
    let url = format!("{DEFAULT_UPSTREAM}/#/research/models");
    let login = WebviewWindowBuilder::new(
        &app,
        format!("ai4s-sso-{epoch}"),
        WebviewUrl::External(url.parse().map_err(|_| "平台地址无效")?),
    )
    .visible(false)
    .initialization_script(include_str!("platform_login.js"))
    .build()
    .map_err(|_| "无法启动 AI4S 统一认证，请打开平台登录")?;
    let mut result = result;
    for seconds in [2, 3, 5, 6] {
        tokio::time::sleep(std::time::Duration::from_secs(seconds)).await;
        result = read_bill(&app, &state, epoch).await;
        if result.as_ref().err().map(String::as_str) != Some(LOGIN_REQUIRED) {
            break;
        }
    }
    let _ = login.destroy();
    result
}

async fn read_bill(app: &AppHandle, state: &SharedState, epoch: u64) -> Result<DailyQuota, String> {
    let url = format!("{DEFAULT_UPSTREAM}/v2/billing/me");
    let window = app.get_webview_window("main").ok_or("主窗口不可用")?;
    let cookies = window
        .cookies_for_url(url.parse().map_err(|_| "账单地址无效")?)
        .map_err(|_| "无法读取平台会话")?;
    {
        let guard = state.inner.read().await;
        if guard.session_epoch != epoch || guard.session_state != SessionState::Connected {
            return Err("会话已更新，请重新校准".into());
        }
        if !cookies.iter().any(|c| {
            c.name() == TICKET_COOKIE_NAME
                && guard
                    .cookies
                    .get(TICKET_COOKIE_NAME)
                    .is_some_and(|v| v == c.value())
        }) {
            return Err("请在助手内登录 WebVPN 后校准官网额度".into());
        }
    }
    let cookies = cookies
        .into_iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect::<Vec<_>>()
        .join("; ");
    let resp = state
        .http_client
        .get(url)
        .header("Cookie", cookies)
        .header("Cache-Control", "no-cache")
        .timeout(std::time::Duration::from_secs(12))
        .send()
        .await
        .map_err(|_| "账单连接失败，请稍后重试")?;
    if resp.status().is_redirection()
        || matches!(resp.status().as_u16(), 401 | 403)
        || resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|s| s.contains("text/html"))
    {
        return Err(LOGIN_REQUIRED.into());
    }
    if !resp.status().is_success() {
        return Err(format!("账单服务返回 {}", resp.status()));
    }
    let now = resp
        .headers()
        .get("date")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| chrono::DateTime::parse_from_rfc2822(s).ok())
        .map(|t| t.timestamp_millis())
        .unwrap_or_else(|| chrono::Utc::now().timestamp_millis());
    let bytes = resp.bytes().await.map_err(|_| "账单读取失败")?;
    let mut quota: DailyQuota =
        serde_json::from_slice(&bytes).map_err(|_| "平台未提供有效的当日额度")?;
    let guard = state.inner.read().await;
    if guard.session_epoch != epoch || guard.session_state != SessionState::Connected {
        return Err("会话已更新，请重新校准".into());
    }
    quota
        .usage_day
        .parse::<chrono::NaiveDate>()
        .map_err(|_| "账单日期无效")?;
    quota.server_ms = now;
    Ok(quota)
}
