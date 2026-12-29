use crate::vault::{delete_secret, protect_secret, unprotect_secret};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::{oneshot, RwLock};

pub const APP_ID: &str = "hfut-ai4s-helper";
pub const APP_NAME: &str = "合肥工业大学AI4S使用助手";
pub const APP_VERSION: &str = "1.2.9";
pub const APP_IDENTIFIER: &str = "cn.edu.hfut.ai4s-helper";
pub const DEFAULT_PORT: u16 = 8787;
pub const PORT_FALLBACK_START: u16 = 8787;
pub const PORT_FALLBACK_END: u16 = 8792;
pub const DEFAULT_UPSTREAM: &str =
    "https://webvpn.hfut.edu.cn/http/77726476706e69737468656265737421a1a013d2746126022a5bc7fec802";
pub const WEBVPN_ORIGIN: &str = "https://webvpn.hfut.edu.cn";
pub const TICKET_COOKIE_NAME: &str = "wengine_vpn_ticketwebvpn_hfut_edu_cn";
pub const DEFAULT_MODEL: &str = "DeepSeek-V4.1-Flash";
pub const MAX_LOGS: usize = 60;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    Disconnected,
    LoggingIn,
    Connected,
    Expired,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestLog {
    pub id: u64,
    pub time: String,
    pub method: String,
    pub path: String,
    pub status: u16,
    pub duration_ms: u64,
    pub note: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub request_kind: String,
    #[serde(default)]
    pub finish_reason: Option<String>,
    #[serde(default)]
    pub finish_label: Option<String>,
    #[serde(default)]
    pub ttft_ms: Option<u64>,
    #[serde(default)]
    pub tokens_per_sec: Option<f64>,
    #[serde(default)]
    pub input_tokens: Option<u64>,
    #[serde(default)]
    pub output_tokens: Option<u64>,
    #[serde(default)]
    pub reasoning_tokens: Option<u64>,
    #[serde(default)]
    pub cached_tokens: Option<u64>,
    #[serde(default)]
    pub tokens_estimated: bool,
    #[serde(default)]
    pub reasoning_chars: u64,
    #[serde(default)]
    pub content_chars: u64,
    #[serde(default)]
    pub tool_call_count: u32,
    #[serde(default)]
    pub chunk_count: u64,
    #[serde(default)]
    pub error_detail: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct LogMetricsUpdate {
    pub duration_ms: u64,
    pub note: Option<String>,
    pub model: Option<String>,
    pub request_kind: Option<String>,
    pub finish_reason: Option<String>,
    pub finish_label: Option<String>,
    pub ttft_ms: Option<u64>,
    pub tokens_per_sec: Option<f64>,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub reasoning_tokens: Option<u64>,
    pub cached_tokens: Option<u64>,
    pub tokens_estimated: Option<bool>,
    pub reasoning_chars: Option<u64>,
    pub content_chars: Option<u64>,
    pub tool_call_count: Option<u32>,
    pub chunk_count: Option<u64>,
    pub error_detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub port: u16,
    pub upstream_url: String,
    #[serde(default)]
    pub synced_api_key: Option<String>,
    #[serde(default)]
    pub synced_models: Vec<String>,
    #[serde(default)]
    pub synced_default_model: Option<String>,
    #[serde(default)]
    pub synced_updated_at: Option<String>,
    #[serde(default = "default_true")]
    pub remember_cas: bool,
    #[serde(default)]
    pub cas_username: Option<String>,
    #[serde(default)]
    pub cas_password: Option<String>,
    #[serde(default)]
    pub shortcut_prompted: bool,
}

fn default_true() -> bool {
    true
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            port: DEFAULT_PORT,
            upstream_url: DEFAULT_UPSTREAM.to_string(),
            synced_api_key: None,
            synced_models: Vec::new(),
            synced_default_model: None,
            synced_updated_at: None,
            remember_cas: true,
            cas_username: None,
            cas_password: None,
            shortcut_prompted: false,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusSnapshot {
    pub session_state: SessionState,
    pub proxy_running: bool,
    pub proxy_error: Option<String>,
    pub port: u16,
    pub upstream_url: String,
    pub has_ticket: bool,
    pub ticket_preview: Option<String>,
    pub remember_cas: bool,
    pub has_cas_credentials: bool,
    pub cas_username_preview: Option<String>,
    pub has_api_key: bool,
    pub api_key_preview: Option<String>,
    pub synced_models: Vec<String>,
    pub synced_default_model: String,
    pub synced_updated_at: Option<String>,
    pub shortcut_prompted: bool,
    pub last_verified_at: Option<String>,
    pub total_requests: u64,
    pub total_input_tokens: u64,
    pub total_output_tokens: u64,
    pub logs: Vec<RequestLog>,
}

pub struct InnerState {
    pub config: AppConfig,
    pub active_port: u16,
    pub session_state: SessionState,
    pub proxy_running: bool,
    pub proxy_error: Option<String>,
    pub session_epoch: u64,
    pub cookies: HashMap<String, String>,
    pub last_verified_at: Option<String>,
    pub total_requests: u64,
    pub total_input_tokens: u64,
    pub total_output_tokens: u64,
    pub next_log_id: u64,
    pub logs: VecDeque<RequestLog>,
    pub proxy_shutdown: Option<oneshot::Sender<()>>,
    pub config_path: PathBuf,
    pub runtime_path: PathBuf,
    pub login_capture_nonce: Option<String>,
    pub pending_cas_credentials: Option<(String, String)>,
}

#[derive(Clone)]
pub struct SharedState {
    pub inner: Arc<RwLock<InnerState>>,
    pub http_client: reqwest::Client,
}

impl SharedState {
    pub fn new(config_dir: PathBuf) -> Self {
        Self::from_directory(resolve_runtime_dir(config_dir))
    }

    fn from_directory(base_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&base_dir);
        let config_path = base_dir.join("config.json");
        let runtime_path = base_dir.join("runtime.json");
        let config = load_config(&config_path);
        let initial_port = config.port;

        let http_client = reqwest::Client::builder()
            .http1_only()
            .tcp_nodelay(true)
            .tcp_keepalive(std::time::Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(std::time::Duration::from_secs(15))
            // Reset after each read. Active long generations have no total deadline.
            .read_timeout(std::time::Duration::from_secs(300))
            .pool_idle_timeout(std::time::Duration::from_secs(20))
            .pool_max_idle_per_host(4)
            .build()
            .expect("failed to build reqwest client");

        let inner = InnerState {
            config,
            active_port: initial_port,
            session_state: SessionState::Disconnected,
            proxy_running: false,
            proxy_error: None,
            session_epoch: 0,
            cookies: HashMap::new(),
            last_verified_at: None,
            total_requests: 0,
            total_input_tokens: 0,
            total_output_tokens: 0,
            next_log_id: 1,
            logs: VecDeque::with_capacity(MAX_LOGS),
            proxy_shutdown: None,
            config_path,
            runtime_path,
            login_capture_nonce: None,
            pending_cas_credentials: None,
        };

        Self {
            inner: Arc::new(RwLock::new(inner)),
            http_client,
        }
    }

    pub async fn write_runtime_file(&self, port: u16) {
        let runtime_path = self.inner.read().await.runtime_path.clone();
        if let Some(parent) = runtime_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let payload = serde_json::json!({
            "app": APP_ID,
            "name": APP_NAME,
            "version": APP_VERSION,
            "pid": std::process::id(),
            "port": port,
            "base_url": format!("http://127.0.0.1:{port}/v1"),
            "health_url": format!("http://127.0.0.1:{port}/health"),
            "sync_url": format!("http://127.0.0.1:{port}/local/sync"),
            "updated_at": Local::now().to_rfc3339()
        });
        if let Ok(json) = serde_json::to_string_pretty(&payload) {
            let tmp_path = runtime_path.with_extension("json.tmp");
            if fs::write(&tmp_path, &json).is_ok() {
                if fs::rename(&tmp_path, &runtime_path).is_err() {
                    let _ = fs::write(&runtime_path, &json);
                    let _ = fs::remove_file(&tmp_path);
                }
            }
        }
    }

    pub fn remove_runtime_file_sync(&self) {
        if let Ok(guard) = self.inner.try_read() {
            let _ = fs::remove_file(&guard.runtime_path);
            return;
        }
        #[cfg(target_os = "windows")]
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let fallback = PathBuf::from(appdata).join(APP_IDENTIFIER).join("runtime.json");
            let _ = fs::remove_file(fallback);
        }
        #[cfg(target_os = "macos")]
        if let Some(home) = std::env::var_os("HOME") {
            let fallback = PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join(APP_IDENTIFIER)
                .join("runtime.json");
            let _ = fs::remove_file(fallback);
        }
    }

    pub async fn snapshot(&self) -> StatusSnapshot {
        let guard = self.inner.read().await;
        let ticket = guard.cookies.get(TICKET_COOKIE_NAME);
        let ticket_preview = ticket.map(|t| mask_secret(t));
        let api_key = guard
            .config
            .synced_api_key
            .as_deref()
            .filter(|k| !k.trim().is_empty());

        let default_model = guard
            .config
            .synced_default_model
            .clone()
            .filter(|m| !m.trim().is_empty())
            .or_else(|| guard.config.synced_models.first().cloned())
            .unwrap_or_else(|| DEFAULT_MODEL.to_string());

        let cas_user = guard
            .config
            .cas_username
            .as_deref()
            .filter(|u| !u.trim().is_empty());
        let cas_pass = guard
            .config
            .cas_password
            .as_deref()
            .filter(|p| !p.is_empty());
        let has_cas_credentials = cas_user.is_some() && cas_pass.is_some();

        StatusSnapshot {
            session_state: guard.session_state.clone(),
            proxy_running: guard.proxy_running,
            proxy_error: guard.proxy_error.clone(),
            port: guard.active_port,
            upstream_url: guard.config.upstream_url.clone(),
            has_ticket: ticket.is_some(),
            ticket_preview,
            remember_cas: guard.config.remember_cas,
            has_cas_credentials,
            cas_username_preview: cas_user.map(mask_username),
            has_api_key: api_key.is_some(),
            api_key_preview: api_key.map(mask_secret),
            synced_models: guard.config.synced_models.clone(),
            synced_default_model: default_model,
            synced_updated_at: guard.config.synced_updated_at.clone(),
            shortcut_prompted: guard.config.shortcut_prompted,
            last_verified_at: guard.last_verified_at.clone(),
            total_requests: guard.total_requests,
            total_input_tokens: guard.total_input_tokens,
            total_output_tokens: guard.total_output_tokens,
            logs: guard.logs.iter().cloned().collect(),
        }
    }

    pub async fn set_remember_cas(&self, enabled: bool) -> Result<(), String> {
        {
            let mut guard = self.inner.write().await;
            guard.config.remember_cas = enabled;
            if !enabled {
                guard.config.cas_username = None;
                guard.config.cas_password = None;
                guard.pending_cas_credentials = None;
            }
        }
        if !enabled {
            delete_secret("cas_username");
            delete_secret("cas_password");
        }
        self.save_config().await
    }

    pub async fn begin_login_capture_session(&self) -> String {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let nonce = format!("{:x}-{:x}", std::process::id(), nanos);
        let mut guard = self.inner.write().await;
        guard.login_capture_nonce = Some(nonce.clone());
        guard.pending_cas_credentials = None;
        nonce
    }

    pub async fn stage_cas_credentials_if_nonce_matches(
        &self,
        nonce: &str,
        username: String,
        password: String,
    ) -> bool {
        let mut guard = self.inner.write().await;
        if !guard.config.remember_cas {
            return false;
        }
        if guard.login_capture_nonce.as_deref() != Some(nonce) {
            return false;
        }
        let user = username.trim().to_string();
        if user.is_empty() || password.is_empty() {
            return false;
        }
        guard.pending_cas_credentials = Some((user, password));
        true
    }

    pub async fn is_login_capture_nonce_valid(&self, nonce: &str) -> bool {
        if nonce.is_empty() {
            return false;
        }
        let guard = self.inner.read().await;
        guard.config.remember_cas
            && guard.login_capture_nonce.as_deref() == Some(nonce)
    }

    pub async fn commit_pending_cas_credentials(&self) {
        let pending = {
            let mut guard = self.inner.write().await;
            guard.login_capture_nonce = None;
            if !guard.config.remember_cas {
                guard.pending_cas_credentials = None;
                return;
            }
            guard.pending_cas_credentials.take()
        };
        if let Some((user, pass)) = pending {
            let _ = self.set_cas_credentials(user, pass).await;
        }
    }

    pub async fn abort_login_capture_session(&self) {
        let mut guard = self.inner.write().await;
        guard.login_capture_nonce = None;
        guard.pending_cas_credentials = None;
    }

    pub async fn set_cas_credentials(
        &self,
        username: String,
        password: String,
    ) -> Result<(), String> {
        {
            let mut guard = self.inner.write().await;
            guard.config.cas_username = Some(username);
            guard.config.cas_password = Some(password);
        }
        self.save_config().await
    }

    pub async fn clear_cas_credentials(&self) -> Result<(), String> {
        {
            let mut guard = self.inner.write().await;
            guard.config.cas_username = None;
            guard.config.cas_password = None;
        }
        delete_secret("cas_username");
        delete_secret("cas_password");
        self.save_config().await
    }

    pub async fn get_cas_credentials(&self) -> Option<(String, String)> {
        let guard = self.inner.read().await;
        let user = guard.config.cas_username.clone()?;
        let pass = guard.config.cas_password.clone()?;
        if user.trim().is_empty() || pass.is_empty() {
            return None;
        }
        Some((user, pass))
    }

    pub async fn mark_shortcut_prompted(&self) -> Result<(), String> {
        {
            let mut guard = self.inner.write().await;
            guard.config.shortcut_prompted = true;
        }
        self.save_config().await
    }

    pub async fn get_saved_api_key(&self) -> Option<String> {
        self.inner
            .read()
            .await
            .config
            .synced_api_key
            .clone()
            .filter(|k| !k.trim().is_empty())
    }

    pub async fn set_synced_credentials(
        &self,
        api_key: String,
        models: Vec<String>,
    ) -> Result<(), String> {
        {
            let mut guard = self.inner.write().await;
            let default_model = models
                .iter()
                .find(|m| m.eq_ignore_ascii_case(DEFAULT_MODEL))
                .cloned()
                .or_else(|| models.first().cloned())
                .unwrap_or_else(|| DEFAULT_MODEL.to_string());
            guard.config.synced_api_key = Some(api_key);
            guard.config.synced_models = models;
            guard.config.synced_default_model = Some(default_model);
            guard.config.synced_updated_at = Some(now_hms());
        }
        self.save_config().await
    }

    pub async fn clear_synced_credentials(&self) -> Result<(), String> {
        {
            let mut guard = self.inner.write().await;
            guard.config.synced_api_key = None;
            guard.config.synced_models.clear();
            guard.config.synced_default_model = None;
            guard.config.synced_updated_at = None;
        }
        delete_secret("api_key");
        self.save_config().await
    }

    pub async fn session_request(&self) -> Option<(u64, String, String)> {
        let guard = self.inner.read().await;
        if guard.cookies.is_empty() {
            return None;
        }
        let mut pairs: Vec<String> = guard
            .cookies
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        if !guard.cookies.contains_key("show_vpn") {
            pairs.push("show_vpn=1".to_string());
        }
        Some((
            guard.session_epoch,
            guard.config.upstream_url.clone(),
            pairs.join("; "),
        ))
    }

    // Ignore late responses from before logout, account changes or a new login attempt.
    pub async fn apply_session(
        &self,
        epoch: u64,
        replacement: Option<HashMap<String, String>>,
        headers: &reqwest::header::HeaderMap,
    ) -> bool {
        let mut guard = self.inner.write().await;
        if guard.session_epoch != epoch {
            return false;
        }
        if let Some(mut cookies) = replacement {
            cookies.retain(|_, value| !value.is_empty());
            guard.cookies = cookies;
            guard.session_epoch += 1;
        } else if guard.cookies.is_empty() || guard.session_state == SessionState::LoggingIn {
            return false;
        }
        let mut updates = Vec::new();
        for val in headers.get_all(reqwest::header::SET_COOKIE) {
            if let Ok(s) = val.to_str() {
                if let Some(first_part) = s.split(';').next() {
                    if let Some((name, value)) = first_part.split_once('=') {
                        let name = name.trim();
                        let value = value.trim();
                        if !name.is_empty() && !value.is_empty() {
                            updates.push((name.to_string(), value.to_string()));
                        }
                    }
                }
            }
        }
        guard.cookies.extend(updates);
        guard.session_state = SessionState::Connected;
        guard.last_verified_at = Some(now_hms());
        true
    }

    pub async fn mark_expired(&self, epoch: u64) {
        let mut guard = self.inner.write().await;
        if guard.session_epoch == epoch && guard.session_state == SessionState::Connected {
            guard.session_state = SessionState::Expired;
        }
    }

    pub async fn push_log(
        &self,
        method: &str,
        path: &str,
        status: u16,
        duration_ms: u64,
        note: impl Into<String>,
    ) -> u64 {
        self.push_log_with_model(method, path, status, duration_ms, note, None)
            .await
    }

    pub async fn push_log_with_model(
        &self,
        method: &str,
        path: &str,
        status: u16,
        duration_ms: u64,
        note: impl Into<String>,
        model: Option<String>,
    ) -> u64 {
        let mut guard = self.inner.write().await;
        guard.total_requests += 1;
        let id = guard.next_log_id;
        guard.next_log_id += 1;
        if guard.logs.len() >= MAX_LOGS {
            guard.logs.pop_back();
        }
        guard.logs.push_front(RequestLog {
            id,
            time: now_hms(),
            method: method.to_string(),
            path: path.to_string(),
            status,
            duration_ms,
            note: note.into(),
            model,
            request_kind: String::new(),
            finish_reason: None,
            finish_label: None,
            ttft_ms: None,
            tokens_per_sec: None,
            input_tokens: None,
            output_tokens: None,
            reasoning_tokens: None,
            cached_tokens: None,
            tokens_estimated: false,
            reasoning_chars: 0,
            content_chars: 0,
            tool_call_count: 0,
            chunk_count: 0,
            error_detail: None,
        });
        id
    }

    pub async fn update_log_metrics(&self, log_id: u64, metrics: LogMetricsUpdate) {
        let mut guard = self.inner.write().await;
        if let Some(entry) = guard.logs.iter_mut().find(|l| l.id == log_id) {
            entry.duration_ms = metrics.duration_ms;
            if let Some(note) = metrics.note {
                entry.note = note;
            }
            if metrics.model.is_some() {
                entry.model = metrics.model;
            }
            if let Some(kind) = metrics.request_kind {
                entry.request_kind = kind;
            }
            if metrics.finish_reason.is_some() {
                entry.finish_reason = metrics.finish_reason;
            }
            if metrics.finish_label.is_some() {
                entry.finish_label = metrics.finish_label;
            }
            if metrics.ttft_ms.is_some() {
                entry.ttft_ms = metrics.ttft_ms;
            }
            if metrics.tokens_per_sec.is_some() {
                entry.tokens_per_sec = metrics.tokens_per_sec;
            }
            if let Some(inp) = metrics.input_tokens {
                entry.input_tokens = Some(inp);
            }
            if let Some(out) = metrics.output_tokens {
                entry.output_tokens = Some(out);
            }
            if metrics.reasoning_tokens.is_some() {
                entry.reasoning_tokens = metrics.reasoning_tokens;
            }
            if metrics.cached_tokens.is_some() {
                entry.cached_tokens = metrics.cached_tokens;
            }
            if let Some(est) = metrics.tokens_estimated {
                entry.tokens_estimated = est;
            }
            if let Some(rc) = metrics.reasoning_chars {
                entry.reasoning_chars = rc;
            }
            if let Some(cc) = metrics.content_chars {
                entry.content_chars = cc;
            }
            if let Some(tc) = metrics.tool_call_count {
                entry.tool_call_count = tc;
            }
            if let Some(ch) = metrics.chunk_count {
                entry.chunk_count = ch;
            }
            if metrics.error_detail.is_some() {
                entry.error_detail = metrics.error_detail;
            }
        }
    }

    pub async fn save_config(&self) -> Result<(), String> {
        let (path, mut to_disk) = {
            let guard = self.inner.read().await;
            (guard.config_path.clone(), guard.config.clone())
        };
        // Encrypt sensitive fields via Windows DPAPI or macOS Keychain before writing to disk
        if let Some(ref key) = to_disk.synced_api_key {
            if !key.is_empty() {
                to_disk.synced_api_key = Some(protect_secret("api_key", key)?);
            }
        }
        if let Some(ref user) = to_disk.cas_username {
            if !user.is_empty() {
                to_disk.cas_username = Some(protect_secret("cas_username", user)?);
            }
        }
        if let Some(ref pass) = to_disk.cas_password {
            if !pass.is_empty() {
                to_disk.cas_password = Some(protect_secret("cas_password", pass)?);
            }
        }
        let json = serde_json::to_string_pretty(&to_disk)
            .map_err(|e| format!("序列化配置失败: {e}"))?;
        write_config_file(&path, json.as_bytes()).map_err(|e| format!("写入配置失败: {e}"))
    }
}

/// Replace the config in one step and keep the previous good copy as
/// `config.json.bak`. A crash, full disk or killed process must never leave a
/// half-written file as the only copy of the user's settings and credentials.
fn write_config_file(path: &Path, json: &[u8]) -> std::io::Result<()> {
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, json)?;
    if path.exists() {
        let _ = fs::copy(path, path.with_extension("json.bak"));
    }
    match fs::rename(&tmp_path, path) {
        Ok(()) => Ok(()),
        // The destination can be held open by editors, sync or antivirus
        // tools without share-delete. Fall back to the historical direct
        // write so a new setting is still saved.
        Err(_) => {
            let result = fs::write(path, json);
            let _ = fs::remove_file(&tmp_path);
            result
        }
    }
}

fn resolve_runtime_dir(fallback_dir: PathBuf) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join(APP_IDENTIFIER);
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join(APP_IDENTIFIER);
        }
    }
    fallback_dir
}

fn load_config(path: &PathBuf) -> AppConfig {
    let config = parse_config_file(path)
        .or_else(|| parse_config_file(&path.with_extension("json.bak")));
    if config.is_none() && path.exists() {
        // Keep the unreadable file beside the config instead of letting the
        // next save replace it with defaults.
        let _ = fs::copy(path, path.with_extension("json.corrupt"));
    }
    config.unwrap_or_default()
}

fn parse_config_file(path: &Path) -> Option<AppConfig> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<AppConfig>(&s).ok())
        .map(|mut cfg| {
            if cfg.port < 1024 {
                cfg.port = DEFAULT_PORT;
            }
            if cfg.upstream_url.trim().is_empty() {
                cfg.upstream_url = DEFAULT_UPSTREAM.to_string();
            }
            cfg.upstream_url = cfg.upstream_url.trim_end_matches('/').to_string();
            // Decrypt DPAPI / Keychain protected fields back into memory
            cfg.synced_api_key = cfg
                .synced_api_key
                .and_then(|v| unprotect_secret("api_key", &v).ok())
                .filter(|v| !v.trim().is_empty());
            cfg.cas_username = cfg
                .cas_username
                .and_then(|v| unprotect_secret("cas_username", &v).ok())
                .filter(|v| !v.trim().is_empty());
            cfg.cas_password = cfg
                .cas_password
                .and_then(|v| unprotect_secret("cas_password", &v).ok())
                .filter(|v| !v.is_empty());
            cfg
        })
}

pub fn now_hms() -> String {
    Local::now().format("%H:%M:%S").to_string()
}

fn mask_secret(secret: &str) -> String {
    // Slice on char boundaries only: a stray multi-byte character must not
    // abort the process (release builds use panic = "abort").
    match (
        secret.get(..6),
        secret.get(secret.len().saturating_sub(4)..),
    ) {
        (Some(head), Some(tail)) if secret.len() > 10 => format!("{head}••••{tail}"),
        _ => "••••".to_string(),
    }
}

fn mask_username(user: &str) -> String {
    let chars: Vec<char> = user.chars().collect();
    if chars.len() <= 4 {
        return "••••".to_string();
    }
    let head: String = chars[..3].iter().collect();
    let tail: String = chars[chars.len() - 2..].iter().collect();
    format!("{head}••••{tail}")
}

#[cfg(test)]
mod session_tests {
    use super::*;

    #[tokio::test]
    async fn stale_responses_cannot_restore_or_replace_a_new_session() {
        let dir = std::env::temp_dir().join(format!("hfut-session-test-{}", std::process::id()));
        let state = SharedState::from_directory(dir.clone());
        let headers = reqwest::header::HeaderMap::new();
        let cookies = HashMap::from([(TICKET_COOKIE_NAME.to_string(), "test".to_string())]);
        assert!(
            state
                .apply_session(0, Some(cookies.clone()), &headers)
                .await
        );
        state.mark_expired(0).await;
        assert_eq!(
            state.inner.read().await.session_state,
            SessionState::Connected
        );
        assert!(
            !state
                .apply_session(0, Some(cookies.clone()), &headers)
                .await
        );
        {
            let mut guard = state.inner.write().await;
            guard.session_epoch += 1;
            guard.cookies.clear();
            guard.session_state = SessionState::Disconnected;
        }
        assert!(!state.apply_session(1, None, &headers).await);
        assert!(!state.apply_session(1, Some(cookies), &headers).await);
        assert!(state.session_request().await.is_none());
        let _ = std::fs::remove_dir(dir);
    }
}

#[cfg(test)]
mod config_tests {
    use super::*;

    #[test]
    fn damaged_config_falls_back_to_last_good_copy() {
        let dir = std::env::temp_dir().join(format!("hfut-config-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        let body = |port: u16| {
            format!(r#"{{"port":{port},"upstream_url":"https://example.invalid"}}"#)
        };

        write_config_file(&path, body(8790).as_bytes()).unwrap();
        assert_eq!(load_config(&path).port, 8790);

        // The second save moves the first copy into the backup.
        write_config_file(&path, body(8791).as_bytes()).unwrap();
        assert_eq!(load_config(&path).port, 8791);
        assert!(!dir.join("config.json.tmp").exists());

        // A truncated main file no longer erases the saved settings.
        fs::write(&path, r#"{"port":87"#).unwrap();
        let config = load_config(&path);
        assert_eq!(config.port, 8790);
        assert_eq!(config.upstream_url, "https://example.invalid");

        // With nothing readable left, fall back to defaults but keep the file.
        fs::write(dir.join("config.json.bak"), "not json").unwrap();
        assert_eq!(load_config(&path).port, DEFAULT_PORT);
        assert_eq!(
            fs::read_to_string(dir.join("config.json.corrupt")).unwrap(),
            r#"{"port":87"#
        );

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn secret_masking_keeps_ascii_output_and_never_panics() {
        assert_eq!(mask_secret("sk-abcdefghijklmnop"), "sk-abc••••mnop");
        assert_eq!(mask_secret("short"), "••••");
        assert_eq!(mask_secret("密码密码密码密码密码"), "••••");
    }
}
