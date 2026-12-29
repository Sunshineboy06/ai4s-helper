mod ocr;
mod proxy;
mod quota;
mod state;
mod updater;
mod vault;

use proxy::{emit_status, probe_session_with_cookie, start_proxy};
use serde::{Deserialize, Serialize};
use state::{
    SessionState, SharedState, StatusSnapshot, APP_NAME, TICKET_COOKIE_NAME, WEBVPN_ORIGIN,
};
use std::collections::HashMap;
use std::process::Command;
use std::time::Instant;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use updater::{check_for_updates, UpdateCheckResult};
use url::Url;

pub(crate) const LOGIN_WIN_LABEL: &str = "webvpn-login";
const PLATFORM_WIN_LABEL: &str = "hfut-platform";

#[derive(Debug, Serialize)]
pub struct ApiTestResult {
    pub ok: bool,
    pub status: u16,
    pub latency_ms: u64,
    pub models: Vec<String>,
    pub saved_for_sync: bool,
    pub message: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateSettingsInput {
    pub port: u16,
    pub upstream_url: String,
}

#[derive(Debug, Serialize)]
pub struct OcrCaptchaResult {
    pub text: String,
    pub confidence: f64,
}

/// OCR command used by the injected login-window script. Calling through
/// Tauri IPC avoids browser-side mixed-content / local-network restrictions
/// that can block fetch() from the HTTPS CAS page to http://127.0.0.1.
#[tauri::command]
async fn ocr_captcha(
    nonce: String,
    image: String,
    state: State<'_, SharedState>,
) -> Result<OcrCaptchaResult, String> {
    if !state.is_login_capture_nonce_valid(&nonce).await {
        return Err("登录会话已失效，请重试".to_string());
    }
    let image_b64 = image
        .strip_prefix("data:")
        .and_then(|rest| rest.split_once(',').map(|(_, b64)| b64))
        .unwrap_or(image.as_str());
    use base64::Engine as _;
    let image_bytes = base64::engine::general_purpose::STANDARD
        .decode(image_b64)
        .map_err(|_| "验证码图片编码无效".to_string())?;
    if image_bytes.is_empty() || image_bytes.len() > 128 * 1024 {
        return Err("验证码图片大小异常".to_string());
    }
    let result = tokio::task::spawn_blocking(move || crate::ocr::recognize(&image_bytes))
        .await
        .map_err(|e| format!("OCR 任务失败: {e}"))??;
    Ok(OcrCaptchaResult {
        text: result.text,
        confidence: result.confidence,
    })
}

/// Stage the username/password typed on the official CAS page so the main
/// process can encrypt and persist them after a successful login.
#[tauri::command]
async fn remember_cas_credentials(
    nonce: String,
    username: String,
    password: String,
    state: State<'_, SharedState>,
) -> Result<(), String> {
    if state
        .stage_cas_credentials_if_nonce_matches(&nonce, username, password)
        .await
    {
        Ok(())
    } else {
        Err("未能保存登录凭据".to_string())
    }
}

/// Let the login script ask the host to show the official login window when
/// automatic login cannot finish (2FA, changed password, repeated OCR misses).
#[tauri::command]
async fn report_login_state(
    nonce: String,
    state: String,
    app: AppHandle,
    shared: State<'_, SharedState>,
) -> Result<(), String> {
    if !shared.is_login_capture_nonce_valid(&nonce).await {
        return Err("登录会话已失效".to_string());
    }
    if state == "need_manual" {
        if let Some(win) = app.get_webview_window(LOGIN_WIN_LABEL) {
            let _ = win.show();
            let _ = win.unminimize();
            let _ = win.set_focus();
        }
    }
    Ok(())
}

#[tauri::command]
async fn get_status(state: State<'_, SharedState>) -> Result<StatusSnapshot, String> {
    Ok(state.snapshot().await)
}

#[tauri::command]
async fn open_login_window(app: AppHandle, state: State<'_, SharedState>) -> Result<(), String> {
    launch_login_window(app, state.inner().clone(), false).await
}

#[tauri::command]
async fn open_platform_window(app: AppHandle, state: State<'_, SharedState>) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window(PLATFORM_WIN_LABEL) {
        let _ = existing.show();
        let _ = existing.unminimize();
        let _ = existing.set_focus();
        return Ok(());
    }

    let upstream = state.inner.read().await.config.upstream_url.clone();
    let target = format!("{}/#/research/models", upstream.trim_end_matches('/'));
    let parsed = Url::parse(&target).map_err(|e| format!("平台地址无效: {e}"))?;

    WebviewWindowBuilder::new(&app, PLATFORM_WIN_LABEL, WebviewUrl::External(parsed))
        .title("合肥工业大学 AI4S 科研一体化平台（查看额度与复制密钥）")
        .inner_size(1180.0, 760.0)
        .center()
        .build()
        .map_err(|e| format!("打开平台窗口失败: {e}"))?;

    Ok(())
}

#[tauri::command]
async fn open_external_url(url: String) -> Result<(), String> {
    let parsed = Url::parse(url.trim()).map_err(|_| "链接格式无效".to_string())?;
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    let allowed = host == "learningos2026.xyz"
        || host.ends_with(".learningos2026.xyz")
        || host == "github.com"
        || host.ends_with(".githubusercontent.com")
        || host == "cnb.cool"
        || host.ends_with(".cnb.cool")
        || host == "webvpn.hfut.edu.cn";
    if !allowed || (parsed.scheme() != "https" && parsed.scheme() != "http") {
        return Err("不允许打开非白名单外部链接".to_string());
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        Command::new("cmd")
            .args(["/C", "start", "", parsed.as_str()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("无法打开默认浏览器: {e}"))?;
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(parsed.as_str())
            .spawn()
            .map_err(|e| format!("无法打开默认浏览器: {e}"))?;
    }

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(parsed.as_str())
            .spawn()
            .map_err(|e| format!("无法打开默认浏览器: {e}"))?;
    }

    Ok(())
}

#[tauri::command]
async fn check_update(state: State<'_, SharedState>) -> Result<UpdateCheckResult, String> {
    check_for_updates(&state.http_client).await
}

#[tauri::command]
async fn download_update(
    url: String,
    version: String,
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<updater::DownloadedUpdate, String> {
    updater::download_update(state.inner(), &app, &url, &version).await
}

#[tauri::command]
async fn install_update(
    path: String,
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<(), String> {
    updater::install_downloaded_update(state.inner(), &path).await?;
    state.remove_runtime_file_sync();
    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(350)).await;
        app_handle.exit(0);
    });
    Ok(())
}

#[tauri::command]
async fn create_desktop_shortcut() -> Result<String, String> {
    create_shortcut_impl()
}

#[cfg(target_os = "windows")]
fn create_shortcut_impl() -> Result<String, String> {
    use std::path::PathBuf;
    use windows::Win32::System::Com::{
        CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

    let exe_path = std::env::current_exe().map_err(|e| format!("无法获取当前程序路径: {e}"))?;

    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let need_uninit = hr.is_ok();
        let desktop_res = (|| -> Result<PathBuf, String> {
            let desktop_pwstr = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)
                .map_err(|e| format!("无法定位桌面文件夹: {e}"))?;
            let desktop_str = desktop_pwstr
                .to_string()
                .map_err(|e| format!("解析桌面路径失败: {e}"))?;
            CoTaskMemFree(Some(desktop_pwstr.0 as _));
            Ok(PathBuf::from(desktop_str))
        })();
        if need_uninit {
            CoUninitialize();
        }
        let desktop_dir = desktop_res?;
        let lnk_path = desktop_dir.join(format!("{APP_NAME}.lnk"));
        create_windows_lnk(&exe_path, &lnk_path)?;
        Ok(lnk_path.to_string_lossy().to_string())
    }
}

#[cfg(target_os = "windows")]
fn create_windows_lnk(exe_path: &std::path::Path, lnk_path: &std::path::Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use std::path::PathBuf;
    use windows::core::{Interface, HSTRING, PCWSTR};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    let exe_dir = exe_path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));

    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let need_uninit = hr.is_ok();

        let result = (|| -> Result<(), String> {
            let shell_link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| format!("创建快捷方式对象失败: {e}"))?;

            let exe_h = HSTRING::from(exe_path.as_os_str());
            let dir_h = HSTRING::from(exe_dir.as_os_str());
            let desc_h = HSTRING::from("合肥工业大学 AI4S 科研平台校外直连助手");

            shell_link
                .SetPath(&exe_h)
                .map_err(|e| format!("设置快捷方式目标失败: {e}"))?;
            shell_link
                .SetWorkingDirectory(&dir_h)
                .map_err(|e| format!("设置工作目录失败: {e}"))?;
            shell_link
                .SetDescription(&desc_h)
                .map_err(|e| format!("设置描述失败: {e}"))?;
            shell_link
                .SetIconLocation(&exe_h, 0)
                .map_err(|e| format!("设置图标失败: {e}"))?;

            let persist: IPersistFile = shell_link
                .cast()
                .map_err(|e| format!("获取快捷方式保存接口失败: {e}"))?;
            let lnk_wide: Vec<u16> = lnk_path
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            persist
                .Save(PCWSTR::from_raw(lnk_wide.as_ptr()), true)
                .map_err(|e| format!("保存桌面快捷方式失败: {e}"))?;

            Ok(())
        })();

        if need_uninit {
            CoUninitialize();
        }
        result
    }
}

#[cfg(all(test, target_os = "windows"))]
mod shortcut_tests {
    use super::*;

    #[test]
    fn windows_lnk_creation_works() {
        let exe = std::env::current_exe().expect("current_exe");
        let tmp_lnk = std::env::temp_dir().join("hfut-ai4s-shortcut-test.lnk");
        let _ = std::fs::remove_file(&tmp_lnk);
        create_windows_lnk(&exe, &tmp_lnk).expect("create lnk");
        assert!(tmp_lnk.exists());
        assert!(std::fs::metadata(&tmp_lnk).unwrap().len() > 0);
        let _ = std::fs::remove_file(&tmp_lnk);
    }
}

#[cfg(target_os = "macos")]
fn create_shortcut_impl() -> Result<String, String> {
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;

    let exe_path = std::env::current_exe().map_err(|e| format!("无法获取当前程序路径: {e}"))?;
    let app_bundle = exe_path
        .ancestors()
        .find(|p| p.extension().and_then(|e| e.to_str()) == Some("app"))
        .map(|p| p.to_path_buf())
        .unwrap_or(exe_path);

    let home = std::env::var_os("HOME").ok_or_else(|| "无法获取用户主目录".to_string())?;
    let desktop = PathBuf::from(home).join("Desktop");
    let link_name = if app_bundle.extension().and_then(|e| e.to_str()) == Some("app") {
        format!("{APP_NAME}.app")
    } else {
        APP_NAME.to_string()
    };
    let link_path = desktop.join(link_name);
    if link_path.exists() || link_path.symlink_metadata().is_ok() {
        let _ = std::fs::remove_file(&link_path);
    }
    symlink(&app_bundle, &link_path).map_err(|e| format!("创建桌面替身失败: {e}"))?;
    Ok(link_path.to_string_lossy().to_string())
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
fn create_shortcut_impl() -> Result<String, String> {
    Err("当前系统暂不支持一键创建桌面快捷方式".to_string())
}

#[tauri::command]
async fn set_manual_cookie(
    ticket: String,
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<StatusSnapshot, String> {
    let cleaned = extract_ticket_value(&ticket);
    if cleaned.is_empty() {
        return Err("请输入有效的 WebVPN Cookie 值".to_string());
    }

    let (epoch, upstream) = {
        let guard = state.inner.read().await;
        (guard.session_epoch, guard.config.upstream_url.clone())
    };
    let cookie_header = format!("{TICKET_COOKIE_NAME}={cleaned}; show_vpn=1");
    let (alive, resp_headers) =
        probe_session_with_cookie(&state.http_client, &upstream, &cookie_header).await?;

    if !alive {
        return Err(
            "该 Cookie 已失效或不正确，请直接点击「登录合工大 WebVPN」自动获取。".to_string(),
        );
    }

    let mut map = HashMap::new();
    map.insert(TICKET_COOKIE_NAME.to_string(), cleaned);
    map.insert("show_vpn".to_string(), "1".to_string());
    if !state.apply_session(epoch, Some(map), &resp_headers).await {
        return Err("登录状态已改变，请重试".into());
    }
    emit_status(&app, state.inner()).await;
    Ok(state.snapshot().await)
}

#[tauri::command]
async fn check_session_now(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<StatusSnapshot, String> {
    let Some((epoch, upstream, cookie_header)) = state.session_request().await else {
        return Err("当前尚未登录 WebVPN".to_string());
    };
    let (alive, resp_headers) =
        probe_session_with_cookie(&state.http_client, &upstream, &cookie_header).await?;

    if alive {
        state.apply_session(epoch, None, &resp_headers).await;
    } else {
        state.mark_expired(epoch).await;
    }
    emit_status(&app, state.inner()).await;
    Ok(state.snapshot().await)
}

#[tauri::command]
async fn test_api_key(
    api_key: String,
    save_for_sync: bool,
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<ApiTestResult, String> {
    run_api_key_test(api_key, save_for_sync, app, state.inner().clone()).await
}

#[tauri::command]
async fn test_saved_api_key(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<ApiTestResult, String> {
    let saved_key = state
        .inner
        .read()
        .await
        .config
        .synced_api_key
        .clone()
        .unwrap_or_default();
    if saved_key.trim().is_empty() {
        return Err("尚未保存 API 密钥，请先填入你的 sk- 密钥".to_string());
    }
    run_api_key_test(saved_key, true, app, state.inner().clone()).await
}

async fn run_api_key_test(
    api_key: String,
    save_for_sync: bool,
    app: AppHandle,
    state: SharedState,
) -> Result<ApiTestResult, String> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err("请先填入你在学校平台申请的 sk- 密钥".to_string());
    }

    let snap = state.snapshot().await;
    if !snap.proxy_running {
        return Err("本地代理未运行，请检查端口设置".to_string());
    }

    let url = format!("http://127.0.0.1:{}/v1/models", snap.port);
    let started = Instant::now();
    let resp = state
        .http_client
        .get(&url)
        .header("Authorization", format!("Bearer {key}"))
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| format!("请求本地代理失败: {e}"))?;

    let latency_ms = started.elapsed().as_millis() as u64;
    let status = resp.status().as_u16();
    let text = resp.text().await.unwrap_or_default();

    if status == 200 {
        let mut models = Vec::new();
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(arr) = val.get("data").and_then(|d| d.as_array()) {
                for item in arr {
                    if let Some(id) = item.get("id").and_then(|v| v.as_str()) {
                        models.push(id.to_string());
                    }
                }
            }
        }

        let mut saved = false;
        if save_for_sync {
            if state
                .set_synced_credentials(key.to_string(), models.clone())
                .await
                .is_ok()
            {
                saved = true;
                emit_status(&app, &state).await;
            }
        }

        let message = if saved {
            "验证通过！密钥已加密保存在本机，后续无需重复填写，Learning OS 可自动同步。".to_string()
        } else {
            "验证通过！本机代理已可正常接入外部客户端。".to_string()
        };

        return Ok(ApiTestResult {
            ok: true,
            status,
            latency_ms,
            models,
            saved_for_sync: saved,
            message,
        });
    }

    let err_msg = serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|v| {
            v.get("error")
                .and_then(|e| e.get("message"))
                .and_then(|m| m.as_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| format!("服务端返回状态码 {status}"));

    Ok(ApiTestResult {
        ok: false,
        status,
        latency_ms,
        models: Vec::new(),
        saved_for_sync: false,
        message: err_msg,
    })
}

#[tauri::command]
async fn set_remember_cas(
    enabled: bool,
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<StatusSnapshot, String> {
    state.set_remember_cas(enabled).await?;
    emit_status(&app, state.inner()).await;
    Ok(state.snapshot().await)
}

#[tauri::command]
async fn save_cas_credentials(
    username: String,
    password: String,
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<StatusSnapshot, String> {
    let user = username.trim().to_string();
    if user.is_empty() || password.is_empty() {
        return Err("请填写完整的学号/工号与密码".to_string());
    }
    state.set_cas_credentials(user, password).await?;
    emit_status(&app, state.inner()).await;
    Ok(state.snapshot().await)
}

#[tauri::command]
async fn clear_cas_credentials(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<StatusSnapshot, String> {
    state.clear_cas_credentials().await?;
    emit_status(&app, state.inner()).await;
    Ok(state.snapshot().await)
}

#[tauri::command]
async fn get_saved_api_key(state: State<'_, SharedState>) -> Result<Option<String>, String> {
    Ok(state.get_saved_api_key().await)
}

#[tauri::command]
async fn mark_shortcut_prompted(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<StatusSnapshot, String> {
    state.mark_shortcut_prompted().await?;
    emit_status(&app, state.inner()).await;
    Ok(state.snapshot().await)
}

#[tauri::command]
async fn clear_synced_key(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<StatusSnapshot, String> {
    state.clear_synced_credentials().await?;
    emit_status(&app, state.inner()).await;
    Ok(state.snapshot().await)
}

#[tauri::command]
async fn update_settings(
    input: UpdateSettingsInput,
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<StatusSnapshot, String> {
    if input.port < 1024 {
        return Err("端口请设置在 1024 到 65535 之间".to_string());
    }
    let trimmed_url = input.upstream_url.trim().trim_end_matches('/').to_string();
    let parsed =
        Url::parse(&trimmed_url).map_err(|_| "上游地址格式不正确，需以 https:// 开头".to_string())?;
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return Err("上游地址仅支持 http 或 https 协议".to_string());
    }

    let port_changed = {
        let mut guard = state.inner.write().await;
        let changed = guard.config.port != input.port || guard.active_port != input.port;
        guard.config.port = input.port;
        guard.config.upstream_url = trimmed_url;
        changed
    };

    state.save_config().await?;
    if port_changed || !state.inner.read().await.proxy_running {
        start_proxy(state.inner().clone(), app.clone(), false).await?;
    } else {
        let active_port = state.inner.read().await.active_port;
        state.write_runtime_file(active_port).await;
        emit_status(&app, state.inner()).await;
    }

    Ok(state.snapshot().await)
}

#[tauri::command]
async fn logout_session(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<StatusSnapshot, String> {
    {
        let mut guard = state.inner.write().await;
        guard.session_epoch += 1;
        guard.cookies.clear();
        guard.session_state = SessionState::Disconnected;
        guard.last_verified_at = None;
    }
    state.abort_login_capture_session().await;
    if let Some(win) = app.get_webview_window(LOGIN_WIN_LABEL) {
        let _ = win.close();
    }
    emit_status(&app, state.inner()).await;
    Ok(state.snapshot().await)
}

#[tauri::command]
async fn clear_logs(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<StatusSnapshot, String> {
    {
        let mut guard = state.inner.write().await;
        guard.logs.clear();
    }
    emit_status(&app, state.inner()).await;
    Ok(state.snapshot().await)
}

async fn restore_session(app: &AppHandle, state: &SharedState, epoch: u64) -> bool {
    let upstream = {
        let guard = state.inner.read().await;
        if guard.session_epoch != epoch {
            return false;
        }
        guard.config.upstream_url.clone()
    };
    let Some(main) = app.get_webview_window("main") else {
        return false;
    };
    let origin = Url::parse(WEBVPN_ORIGIN).expect("valid WebVPN origin");
    let Ok(cookies) = main.cookies_for_url(origin) else {
        return false;
    };
    let map: HashMap<_, _> = cookies
        .into_iter()
        .map(|c| (c.name().to_string(), c.value().to_string()))
        .collect();
    if !map.get(TICKET_COOKIE_NAME).is_some_and(|t| !t.is_empty()) {
        return false;
    }
    let header = map
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("; ");
    let Ok((true, headers)) =
        probe_session_with_cookie(&state.http_client, &upstream, &header).await
    else {
        return false;
    };
    if !state.apply_session(epoch, Some(map), &headers).await {
        return false;
    }
    emit_status(app, state).await;
    true
}

async fn cancel_login(app: &AppHandle, state: &SharedState, epoch: u64, previous: SessionState) {
    let mut guard = state.inner.write().await;
    if guard.session_epoch != epoch {
        return;
    }
    guard.session_state = previous;
    guard.session_epoch += 1;
    drop(guard);
    state.abort_login_capture_session().await;
    emit_status(app, state).await;
}

async fn launch_login_window(
    app: AppHandle,
    state: SharedState,
    silent: bool,
) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window(LOGIN_WIN_LABEL) {
        if !silent {
            let _ = existing.show();
            let _ = existing.unminimize();
            let _ = existing.set_focus();
        }
        return Ok(());
    }

    let (epoch, previous, upstream, active_port, remember_cas) = {
        let guard = state.inner.read().await;
        (
            guard.session_epoch,
            guard.session_state.clone(),
            guard.config.upstream_url.clone(),
            guard.active_port,
            guard.config.remember_cas,
        )
    };
    if previous == SessionState::LoggingIn {
        return Ok(());
    }
    let login_target = format!("{}/", upstream.trim_end_matches('/'));
    let parsed = Url::parse(&login_target).map_err(|e| format!("登录地址解析失败: {e}"))?;
    if previous != SessionState::Connected
        && tokio::time::timeout(
            std::time::Duration::from_secs(3),
            restore_session(&app, &state, epoch),
        )
        .await
        .unwrap_or(false)
    {
        return Ok(());
    }
    let epoch = {
        let mut guard = state.inner.write().await;
        if guard.session_epoch != epoch || guard.session_state != previous {
            return Ok(());
        }
        guard.session_epoch += 1;
        guard.session_state = SessionState::LoggingIn;
        guard.session_epoch
    };
    emit_status(&app, &state).await;

    let mut builder =
        WebviewWindowBuilder::new(&app, LOGIN_WIN_LABEL, WebviewUrl::External(parsed))
            .title("登录合工大 WebVPN（认证通过后将自动关闭）")
            .inner_size(1040.0, 720.0)
            .center()
            .visible(!silent);

    let saved_creds = state.get_cas_credentials().await;
    let auto_login = remember_cas && saved_creds.is_some();
    let capture_nonce = if remember_cas {
        Some(state.begin_login_capture_session().await)
    } else {
        state.abort_login_capture_session().await;
        None
    };

    if saved_creds.is_some() || capture_nonce.is_some() {
        let (u, p) = saved_creds.unwrap_or_default();
        let nonce_str = capture_nonce.as_deref().unwrap_or("");
        builder = builder.initialization_script(&build_cas_helper_script(
            &u,
            &p,
            active_port,
            nonce_str,
            remember_cas,
            auto_login,
        ));
    }

    if let Err(e) = builder.build() {
        cancel_login(&app, &state, epoch, previous).await;
        return Err(format!("无法打开内置登录窗口: {e}"));
    }

    // If the silent auto-login cannot finish on its own (2FA, changed password,
    // slow page, ...), reveal the official window after a short grace period.
    if silent {
        let app_for_reveal = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(25)).await;
            if let Some(win) = app_for_reveal.get_webview_window(LOGIN_WIN_LABEL) {
                if !win.is_visible().unwrap_or(false) {
                    let _ = win.show();
                    let _ = win.unminimize();
                    let _ = win.set_focus();
                }
            }
        });
    }

    let app_clone = app.clone();
    let state_clone = state.clone();
    tokio::spawn(async move {
        let webvpn_origin = Url::parse(WEBVPN_ORIGIN).expect("valid webvpn origin");
        let mut last_tested_ticket = String::new();
        let mut last_probe_at = Instant::now() - std::time::Duration::from_secs(10);

        loop {
            tokio::time::sleep(std::time::Duration::from_millis(800)).await;

            if state_clone.inner.read().await.session_epoch != epoch {
                break;
            }
            let Some(win) = app_clone.get_webview_window(LOGIN_WIN_LABEL) else {
                cancel_login(&app_clone, &state_clone, epoch, previous).await;
                break;
            };

            let cookies = match win.cookies_for_url(webvpn_origin.clone()) {
                Ok(list) => list,
                Err(_) => continue,
            };

            let mut cookie_map = HashMap::new();
            for c in cookies {
                cookie_map.insert(c.name().to_string(), c.value().to_string());
            }

            let Some(ticket) = cookie_map.get(TICKET_COOKIE_NAME).cloned() else {
                continue;
            };
            if ticket.is_empty() {
                continue;
            }

            let on_target_host = win
                .url()
                .ok()
                .map(|u| {
                    let host = u.host_str().unwrap_or("");
                    let path = u.path();
                    host == "webvpn.hfut.edu.cn" && !path.starts_with("/login")
                })
                .unwrap_or(false);

            let should_probe = if ticket != last_tested_ticket {
                true
            } else if on_target_host && last_probe_at.elapsed().as_secs() >= 2 {
                true
            } else {
                false
            };

            if !should_probe {
                continue;
            }

            last_tested_ticket = ticket.clone();
            last_probe_at = Instant::now();

            let cookie_header = cookie_map
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("; ");
            let upstream = state_clone.inner.read().await.config.upstream_url.clone();

            if let Ok((true, resp_headers)) =
                probe_session_with_cookie(&state_clone.http_client, &upstream, &cookie_header).await
            {
                if app_clone.get_webview_window(LOGIN_WIN_LABEL).is_none() {
                    cancel_login(&app_clone, &state_clone, epoch, previous).await;
                    break;
                }
                if !state_clone
                    .apply_session(epoch, Some(cookie_map), &resp_headers)
                    .await
                {
                    break;
                }
                state_clone.commit_pending_cas_credentials().await;
                emit_status(&app_clone, &state_clone).await;

                let _ = win.close();
                if let Some(main_win) = app_clone.get_webview_window("main") {
                    let _ = main_win.show();
                    let _ = main_win.unminimize();
                    let _ = main_win.set_focus();
                }
                break;
            }
        }
    });

    Ok(())
}

/// Fill placeholders in one pass so user-supplied credentials are never
/// re-scanned for another placeholder.
fn render_script_template(template: &str, replacements: &[(&str, &str)]) -> String {
    let mut output = String::with_capacity(template.len() + 256);
    let mut rest = template;
    loop {
        let mut next: Option<(usize, &str, &str)> = None;
        for &(key, value) in replacements {
            if let Some(pos) = rest.find(key) {
                match next {
                    Some((best, _, _)) if best <= pos => {}
                    _ => next = Some((pos, key, value)),
                }
            }
        }
        let Some((pos, key, value)) = next else {
            output.push_str(rest);
            break;
        };
        output.push_str(&rest[..pos]);
        output.push_str(value);
        rest = &rest[pos + key.len()..];
    }
    output
}

fn build_cas_helper_script(
    username: &str,
    password: &str,
    local_port: u16,
    nonce: &str,
    capture_enabled: bool,
    auto_login: bool,
) -> String {
    let user_json = serde_json::to_string(username).unwrap_or_else(|_| "\"\"".to_string());
    let pass_json = serde_json::to_string(password).unwrap_or_else(|_| "\"\"".to_string());
    let nonce_json = serde_json::to_string(nonce).unwrap_or_else(|_| "\"\"".to_string());
    let capture_flag = if capture_enabled && !nonce.is_empty() {
        "true"
    } else {
        "false"
    };
    let auto_flag = if auto_login && capture_enabled && !nonce.is_empty() {
        "true"
    } else {
        "false"
    };
    let port = local_port.to_string();
    render_script_template(
        include_str!("cas_login.js"),
        &[
            ("__USER_JSON__", &user_json),
            ("__PASS_JSON__", &pass_json),
            ("__NONCE_JSON__", &nonce_json),
            ("__CAPTURE_FLAG__", capture_flag),
            ("__AUTO_FLAG__", auto_flag),
            ("__PORT__", &port),
        ],
    )
}

fn extract_ticket_value(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(idx) = trimmed.find(TICKET_COOKIE_NAME) {
        let after = &trimmed[idx + TICKET_COOKIE_NAME.len()..];
        if let Some(eq_rest) = after.strip_prefix('=') {
            return eq_rest
                .split(';')
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
        }
    }
    trimmed
        .trim_matches('"')
        .trim_matches('\'')
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_string()
}

fn setup_tray(app: &AppHandle, state: SharedState) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "打开主界面", true, None::<&str>)?;
    let login_item = MenuItem::with_id(app, "relogin", "登录 / 刷新 WebVPN", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "完全退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_item, &login_item, &quit_item])?;

    let state_for_menu = state.clone();
    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip(APP_NAME)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "show" => {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.unminimize();
                    let _ = win.set_focus();
                }
            }
            "relogin" => {
                let app_handle = app.clone();
                let st = state_for_menu.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = launch_login_window(app_handle, st, false).await;
                });
            }
            "quit" => {
                state_for_menu.remove_runtime_file_sync();
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.unminimize();
                    let _ = win.set_focus();
                }
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

fn start_keepalive_loop(app: AppHandle, state: SharedState) {
    tauri::async_runtime::spawn(async move {
        loop {
            // Keep WebVPN session fresh every 3 minutes to avoid idle timeout drops
            tokio::time::sleep(std::time::Duration::from_secs(3 * 60)).await;
            // The captcha model is only needed during a login; drop it once idle.
            crate::ocr::release_if_idle(crate::ocr::ENGINE_IDLE_LIMIT);
            let should_check = {
                let guard = state.inner.read().await;
                guard.session_state == SessionState::Connected
            };
            if !should_check {
                continue;
            }
            if let Some((epoch, upstream, cookie_header)) = state.session_request().await {
                let mut result =
                    probe_session_with_cookie(&state.http_client, &upstream, &cookie_header).await;
                if matches!(result, Ok((false, _))) {
                    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                    result =
                        probe_session_with_cookie(&state.http_client, &upstream, &cookie_header)
                            .await;
                }
                match result {
                    Ok((true, headers)) => {
                        state.apply_session(epoch, None, &headers).await;
                    }
                    Ok((false, _)) => state.mark_expired(epoch).await,
                    Err(_) => continue,
                }
                emit_status(&app, &state).await;
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut context = tauri::generate_context!();
    // Tauri panics before setup when automatic WebView creation fails.
    // Create it in setup on Windows so a busy profile can be retried safely.
    #[cfg(windows)]
    {
        context.config_mut().app.windows[0].create = false;
    }
    let app = tauri::Builder::default()
        .setup(|app| {
            #[cfg(windows)]
            {
                let config = &app.config().app.windows[0];
                if let Err(err) = WebviewWindowBuilder::from_config(app, config)?.build() {
                    let root = app.path().app_local_data_dir()?;
                    let message = err.to_string();
                    let writable = std::fs::create_dir_all(&root)
                        .and_then(|_| std::fs::write(root.join("startup-error.log"), &message))
                        .is_ok();
                    // Restart with a process-local profile so login, platform and
                    // the main window all share the same WebView2 cookie store.
                    if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_none()
                        && (message.contains("0x800700AA") || message.contains("0x8000FFFF"))
                    {
                        let exe = std::env::current_exe()?;
                        let recovery = if writable {
                            root.join("WebView-Recovery")
                        } else {
                            // Restricted Windows environments can deny AppData writes.
                            // Only allow portable storage inside this user's profile.
                            let home = app.path().home_dir()?.canonicalize()?;
                            let absolute = exe.canonicalize()?;
                            if !absolute.starts_with(&home) {
                                return Err(err.into());
                            }
                            let profile = exe.with_extension("exe.WebView2");
                            if profile.exists() && profile.canonicalize()? != absolute.with_extension("exe.WebView2") {
                                return Err(err.into());
                            }
                            profile
                        };
                        std::fs::create_dir_all(&recovery)?;
                        Command::new(exe)
                            .env("WEBVIEW2_USER_DATA_FOLDER", recovery)
                            .spawn()?;
                        app.handle().exit(0);
                        return Ok(());
                    }
                    return Err(err.into());
                }
            }
            let config_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("hfut-ai4s-helper"));
            let shared = SharedState::new(config_dir);
            app.manage(shared.clone());

            setup_tray(app.handle(), shared.clone())?;

            let app_handle = app.handle().clone();
            let state_for_proxy = shared.clone();
            tauri::async_runtime::spawn(async move {
                let _ = start_proxy(state_for_proxy, app_handle, true).await;
            });

            let app_for_restore = app.handle().clone();
            let state_for_restore = shared.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                let restored = restore_session(&app_for_restore, &state_for_restore, 0).await;
                if restored {
                    return;
                }

                // The proxy exposes the local OCR endpoint used by the login
                // window, so wait briefly for it before starting auto-login.
                for _ in 0..20 {
                    if state_for_restore.inner.read().await.proxy_running {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                }
                if !state_for_restore.inner.read().await.proxy_running {
                    return;
                }

                let should_auto = {
                    let guard = state_for_restore.inner.read().await;
                    guard.config.remember_cas
                        && guard
                            .config
                            .cas_username
                            .as_deref()
                            .is_some_and(|u| !u.trim().is_empty())
                        && guard
                            .config
                            .cas_password
                            .as_deref()
                            .is_some_and(|p| !p.is_empty())
                        && !matches!(
                            guard.session_state,
                            SessionState::Connected | SessionState::LoggingIn
                        )
                };
                if should_auto {
                    let _ =
                        launch_login_window(app_for_restore, state_for_restore, true).await;
                }
            });

            start_keepalive_loop(app.handle().clone(), shared.clone());

            // Silent background update check 3 seconds after launch (never blocks or shows errors)
            let app_for_update = app.handle().clone();
            let client_for_update = shared.http_client.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                if let Ok(info) = check_for_updates(&client_for_update).await {
                    if info.has_update {
                        let _ = app_for_update.emit("update-available", &info);
                    }
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_status,
            quota::get_daily_quota,
            open_login_window,
            ocr_captcha,
            remember_cas_credentials,
            report_login_state,
            open_platform_window,
            open_external_url,
            check_update,
            download_update,
            install_update,
            create_desktop_shortcut,
            set_manual_cookie,
            check_session_now,
            test_api_key,
            test_saved_api_key,
            get_saved_api_key,
            mark_shortcut_prompted,
            set_remember_cas,
            save_cas_credentials,
            clear_cas_credentials,
            clear_synced_key,
            update_settings,
            logout_session,
            clear_logs
        ])
        .build(context)
        .expect("error while building tauri application");

    app.run(|app_handle, event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = event {
            if let Some(win) = app_handle.get_webview_window("main") {
                let _ = win.show();
                let _ = win.unminimize();
                let _ = win.set_focus();
            }
        }
        if matches!(
            event,
            tauri::RunEvent::Exit | tauri::RunEvent::ExitRequested { .. }
        ) {
            if let Some(shared) = app_handle.try_state::<SharedState>() {
                shared.remove_runtime_file_sync();
            }
        }
    });
}
