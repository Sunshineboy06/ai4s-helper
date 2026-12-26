use crate::state::APP_VERSION;
use futures_util::StreamExt;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

pub const PRIMARY_MANIFEST_URL: &str = "https://learningos2026.xyz/ai4s/latest.json";
pub const FALLBACK_GITHUB_RELEASES_API: &str =
    "https://api.github.com/repos/Sunshineboy06/ai4s-helper/releases?per_page=15";

#[derive(Debug, Clone, Serialize)]
pub struct UpdateCheckResult {
    pub has_update: bool,
    pub current_version: String,
    pub latest_version: String,
    pub pub_date: Option<String>,
    pub notes: String,
    pub download_url: String,
    pub release_page: String,
    pub platform_label: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadedUpdate {
    pub path: String,
    pub version: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
struct DownloadProgress {
    version: String,
    downloaded: u64,
    total: u64,
    percent: u8,
}

fn validate_update_url(url: &str) -> Result<url::Url, String> {
    let parsed = url::Url::parse(url.trim()).map_err(|_| "更新地址格式无效".to_string())?;
    if parsed.scheme() != "https" {
        return Err("更新地址必须使用 HTTPS".to_string());
    }
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    let allowed = host == "github.com"
        || host.ends_with(".githubusercontent.com")
        || host == "learningos2026.xyz"
        || host.ends_with(".learningos2026.xyz")
        || host == "cnb.cool"
        || host.ends_with(".cnb.cool");
    if !allowed {
        return Err("更新地址不在允许的来源列表中".to_string());
    }
    Ok(parsed)
}

fn sanitize_version(version: &str) -> String {
    let cleaned: String = version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if cleaned.is_empty() {
        "latest".to_string()
    } else {
        cleaned
    }
}

/// A downloaded package is trusted once it is large enough and starts with the
/// signature of the platform installer (not an HTML error page).
fn is_valid_package(size: u64, head: &[u8]) -> bool {
    #[cfg(target_os = "windows")]
    {
        size > 1024 * 1024 && head.starts_with(b"MZ")
    }
    #[cfg(target_os = "macos")]
    {
        size > 1024 * 1024 && head.first() != Some(&b'<')
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = head;
        size > 1024
    }
}

/// Download an update package into the app data directory and emit progress
/// events so the UI can show a percentage while it downloads.
pub async fn download_update(
    state: &crate::state::SharedState,
    app: &AppHandle,
    url: &str,
    version: &str,
) -> Result<DownloadedUpdate, String> {
    let parsed = validate_update_url(url)?;
    let base_dir = {
        let guard = state.inner.read().await;
        guard
            .config_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(std::env::temp_dir)
    };
    let updates_dir = base_dir.join("updates");
    tokio::fs::create_dir_all(&updates_dir)
        .await
        .map_err(|e| format!("无法创建更新目录: {e}"))?;

    let safe_version = sanitize_version(version);
    #[cfg(target_os = "windows")]
    let file_name = format!("hfut-ai4s-helper-{safe_version}.exe");
    #[cfg(target_os = "macos")]
    let file_name = format!("hfut-ai4s-helper-{safe_version}.dmg");
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let file_name = format!("hfut-ai4s-helper-{safe_version}.bin");
    let final_path = updates_dir.join(file_name);
    let temp_path = final_path.with_extension("download");

    // Avoid keeping stale installers around.
    if let Ok(mut entries) = tokio::fs::read_dir(&updates_dir).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            let stale = path != final_path
                && (name.ends_with(".download") || name.ends_with(".exe") || name.ends_with(".dmg"));
            if stale {
                let _ = tokio::fs::remove_file(path).await;
            }
        }
    }

    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::limited(10))
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(|e| format!("初始化下载器失败: {e}"))?;
    let response = client
        .get(parsed)
        .header("User-Agent", "hfut-ai4s-helper")
        .send()
        .await
        .map_err(|e| format!("下载更新失败: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("下载更新失败（HTTP {}）", response.status().as_u16()));
    }
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    if content_type.contains("text/html") {
        return Err("更新地址返回的不是安装包".to_string());
    }
    let total = response.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&temp_path)
        .await
        .map_err(|e| format!("创建更新文件失败: {e}"))?;
    let mut stream = response.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut last_emit = Instant::now();
    use tokio::io::AsyncWriteExt;

    loop {
        match stream.next().await {
            Some(Ok(chunk)) => {
                file.write_all(&chunk)
                    .await
                    .map_err(|e| format!("写入更新文件失败: {e}"))?;
                downloaded += chunk.len() as u64;
                if last_emit.elapsed() >= Duration::from_millis(250) {
                    last_emit = Instant::now();
                    let percent = if total > 0 {
                        ((downloaded.min(total) * 100) / total).min(100) as u8
                    } else {
                        0
                    };
                    let _ = app.emit(
                        "update-download-progress",
                        DownloadProgress {
                            version: version.to_string(),
                            downloaded,
                            total,
                            percent,
                        },
                    );
                }
            }
            Some(Err(e)) => {
                drop(file);
                let _ = tokio::fs::remove_file(&temp_path).await;
                return Err(format!("下载更新中断: {e}"));
            }
            None => break,
        }
    }
    file.flush()
        .await
        .map_err(|e| format!("写入更新文件失败: {e}"))?;
    drop(file);

    // Check the file signature without loading the whole package into memory.
    let (size, head) = {
        use tokio::io::AsyncReadExt;
        let mut file = tokio::fs::File::open(&temp_path)
            .await
            .map_err(|e| format!("读取更新文件失败: {e}"))?;
        let mut head = [0u8; 2];
        let _ = file.read_exact(&mut head).await;
        let size = file.metadata().await.map(|m| m.len()).unwrap_or(0);
        (size, head)
    };
    if !is_valid_package(size, &head) {
        let _ = tokio::fs::remove_file(&temp_path).await;
        return Err("下载的文件不是有效的安装包".to_string());
    }

    if final_path.exists() {
        tokio::fs::remove_file(&final_path)
            .await
            .map_err(|e| format!("清理旧更新包失败: {e}"))?;
    }
    tokio::fs::rename(&temp_path, &final_path)
        .await
        .map_err(|e| format!("保存更新包失败: {e}"))?;
    let size = tokio::fs::metadata(&final_path)
        .await
        .map(|m| m.len())
        .unwrap_or(downloaded);
    let _ = app.emit(
        "update-download-progress",
        DownloadProgress {
            version: version.to_string(),
            downloaded: size,
            total: size,
            percent: 100,
        },
    );
    Ok(DownloadedUpdate {
        path: final_path.to_string_lossy().to_string(),
        version: version.to_string(),
        size,
    })
}

fn single_quote_ps(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn encode_utf16le_base64(script: &str) -> String {
    use base64::Engine as _;
    let mut bytes = Vec::with_capacity(script.len() * 2);
    for unit in script.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// Spawn a detached helper that waits for this process to exit, swaps the
/// executable with the downloaded one, and relaunches it. The previous
/// version is kept until the new one has proven that it starts.
#[cfg(target_os = "windows")]
fn spawn_windows_installer(new_exe: &Path, current_exe: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let template = r#"$ErrorActionPreference = 'SilentlyContinue'
$src = __SRC__
$dst = __DST__
$oldPid = __PID__
for ($w = 0; $w -lt 120; $w++) {
  if (-not (Get-Process -Id $oldPid -ErrorAction SilentlyContinue)) { break }
  Start-Sleep -Milliseconds 500
}
Start-Sleep -Milliseconds 800
# Stage next to the target, then swap it in. A failed or interrupted copy must
# never leave a half-written file as the installed program.
$staged = $dst + '.new'
$backup = $dst + '.bak'
$expected = (Get-Item -LiteralPath $src).Length
$installed = $false
for ($i = 0; $i -lt 80; $i++) {
  try {
    if ((Get-Item -LiteralPath $staged).Length -ne $expected) {
      Copy-Item -LiteralPath $src -Destination $staged -Force -ErrorAction Stop
    }
    if ((Get-Item -LiteralPath $staged).Length -eq $expected) {
      try {
        [System.IO.File]::Replace($staged, $dst, $backup)
      } catch {
        Copy-Item -LiteralPath $dst -Destination $backup -Force -ErrorAction Stop
        Move-Item -LiteralPath $staged -Destination $dst -Force -ErrorAction Stop
      }
      $installed = $true
      break
    }
  } catch {}
  Start-Sleep -Milliseconds 500
}
if (-not $installed) {
  # Leave the installed program untouched and run the downloaded copy instead.
  Remove-Item -LiteralPath $staged -Force -ErrorAction SilentlyContinue
  Start-Process -FilePath $src -WorkingDirectory (Split-Path -LiteralPath $src)
  exit 0
}
$proc = Start-Process -FilePath $dst -WorkingDirectory (Split-Path -LiteralPath $dst) -PassThru
# A healthy start keeps running. If the new build cannot start or dies right
# away, put the previous version back and start that one instead.
Start-Sleep -Seconds 5
if ((-not $proc -or $proc.HasExited) -and (Test-Path -LiteralPath $backup)) {
  Copy-Item -LiteralPath $backup -Destination $dst -Force
  Start-Process -FilePath $dst -WorkingDirectory (Split-Path -LiteralPath $dst)
}
Remove-Item -LiteralPath $backup -Force -ErrorAction SilentlyContinue
exit 0
"#;
    let script = template
        .replace("__SRC__", &single_quote_ps(&new_exe.to_string_lossy()))
        .replace("__DST__", &single_quote_ps(&current_exe.to_string_lossy()))
        .replace("__PID__", &std::process::id().to_string());
    let encoded = encode_utf16le_base64(&script);
    std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-EncodedCommand",
            &encoded,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("启动安装程序失败: {e}"))
}

#[cfg(target_os = "macos")]
fn spawn_macos_installer(new_dmg: &Path, current_exe: &Path) -> Result<(), String> {
    let app_bundle = current_exe
        .ancestors()
        .find(|p| p.extension().and_then(|e| e.to_str()) == Some("app"))
        .map(Path::to_path_buf)
        .ok_or_else(|| "未找到应用程序包，无法自动安装".to_string())?;
    let mount = std::env::temp_dir().join(format!("hfut-ai4s-update-{}", std::process::id()));
    let quote = |value: &Path| {
        format!("\"{}\"", value.to_string_lossy().replace('"', "\\\""))
    };
    let script = format!(
        r#"APP_SRC=""
/bin/sleep 1
while /bin/kill -0 {pid} 2>/dev/null; do /bin/sleep 0.5; done
/bin/mkdir -p {mount}
/usr/bin/hdiutil attach -nobrowse -readonly -quiet -mountpoint {mount} {dmg}
APP_SRC=$(/usr/bin/find {mount} -maxdepth 2 -name "*.app" -print -quit 2>/dev/null)
if [ -n "$APP_SRC" ]; then
  TARGET={target}
  PARENT=$(/usr/bin/dirname "$TARGET")
  if [ -w "$PARENT" ]; then
    /bin/rm -rf "$TARGET"
    if /bin/cp -R "$APP_SRC" "$TARGET"; then
      /usr/bin/xattr -cr "$TARGET" 2>/dev/null || true
      /usr/bin/hdiutil detach {mount} -quiet 2>/dev/null || true
      /usr/bin/open "$TARGET"
      exit 0
    fi
  fi
fi
/usr/bin/hdiutil detach {mount} -quiet 2>/dev/null || true
/usr/bin/open {dmg}
"#,
        pid = std::process::id(),
        mount = quote(&mount),
        dmg = quote(new_dmg),
        target = quote(&app_bundle),
    );
    std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(script)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("启动安装程序失败: {e}"))
}

/// Validate that the package path lives inside the app's updates directory,
/// then launch the platform installer helper and let the caller exit the app.
pub async fn install_downloaded_update(
    state: &crate::state::SharedState,
    path: &str,
) -> Result<(), String> {
    let base_dir = {
        let guard = state.inner.read().await;
        guard
            .config_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(std::env::temp_dir)
    };
    let updates_dir = base_dir.join("updates");
    let new_path: PathBuf = path.into();
    let canonical_new = tokio::fs::canonicalize(&new_path)
        .await
        .map_err(|_| "更新安装包不存在，请重新下载".to_string())?;
    let canonical_updates = tokio::fs::canonicalize(&updates_dir)
        .await
        .map_err(|_| "更新目录不存在".to_string())?;
    if !canonical_new.starts_with(&canonical_updates) {
        return Err("更新安装包路径无效".to_string());
    }
    let current_exe = std::env::current_exe()
        .map_err(|e| format!("无法获取当前程序路径: {e}"))?;
    #[cfg(target_os = "windows")]
    {
        spawn_windows_installer(&canonical_new, &current_exe)
    }
    #[cfg(target_os = "macos")]
    {
        spawn_macos_installer(&canonical_new, &current_exe)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (&canonical_new, &current_exe);
        Err("当前系统不支持自动安装更新".to_string())
    }
}

pub fn current_platform_key() -> (&'static str, &'static str) {
    #[cfg(target_os = "windows")]
    {
        ("windows_x64", "Windows (x64)")
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        ("macos_arm64", "macOS (Apple Silicon)")
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        ("macos_x64", "macOS (Intel)")
    }
    #[cfg(not(any(
        target_os = "windows",
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64")
    )))]
    {
        ("other", "Desktop")
    }
}

pub async fn check_for_updates(client: &reqwest::Client) -> Result<UpdateCheckResult, String> {
    if let Ok(res) = fetch_from_manifest(client, PRIMARY_MANIFEST_URL).await {
        return Ok(res);
    }
    fetch_from_github_release(client).await
}

async fn fetch_from_manifest(
    client: &reqwest::Client,
    url: &str,
) -> Result<UpdateCheckResult, String> {
    let resp = client
        .get(url)
        .header("Accept", "application/json")
        .header("Cache-Control", "no-cache")
        .timeout(std::time::Duration::from_secs(6))
        .send()
        .await
        .map_err(|e| format!("拉取更新清单失败: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("更新清单返回 HTTP {}", resp.status().as_u16()));
    }

    let text = resp
        .text()
        .await
        .map_err(|e| format!("读取更新清单失败: {e}"))?;
    let val: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("解析更新清单失败: {e}"))?;

    let latest_raw = val
        .get("version")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "更新清单缺少 version 字段".to_string())?;
    let latest_version = normalize_version(latest_raw);
    let pub_date = val
        .get("pub_date")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let notes = val
        .get("notes")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let release_page = val
        .get("release_page")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("https://learningos2026.xyz/hfut/")
        .to_string();

    let (plat_key, plat_label) = current_platform_key();
    let download_url = pick_platform_download(&val, plat_key)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| release_page.clone());

    let has_update = is_newer_version(&latest_version, APP_VERSION);

    Ok(UpdateCheckResult {
        has_update,
        current_version: APP_VERSION.to_string(),
        latest_version,
        pub_date,
        notes,
        download_url,
        release_page,
        platform_label: plat_label.to_string(),
        source: "manifest".to_string(),
    })
}

async fn fetch_from_github_release(client: &reqwest::Client) -> Result<UpdateCheckResult, String> {
    let resp = client
        .get(FALLBACK_GITHUB_RELEASES_API)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "hfut-ai4s-helper")
        .timeout(std::time::Duration::from_secs(6))
        .send()
        .await
        .map_err(|e| format!("检查更新失败: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("暂无法读取远程版本信息（HTTP {}）", resp.status().as_u16()));
    }

    let text = resp
        .text()
        .await
        .map_err(|e| format!("读取发布信息失败: {e}"))?;
    let val: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("解析发布信息失败: {e}"))?;

    let releases = val
        .as_array()
        .ok_or_else(|| "发布列表格式异常".to_string())?;

    let mut best: Option<(&serde_json::Value, String, (u64, u64, u64), bool)> = None;
    for rel in releases {
        if rel.get("draft").and_then(|v| v.as_bool()).unwrap_or(false)
            || rel.get("prerelease").and_then(|v| v.as_bool()).unwrap_or(false)
        {
            continue;
        }
        let Some(tag) = rel.get("tag_name").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(ver_str) = normalize_desktop_tag_version(tag) else {
            continue;
        };
        let Some(semver) = parse_semver(&ver_str) else {
            continue;
        };
        let has_desktop_asset = rel
            .get("assets")
            .and_then(|a| a.as_array())
            .is_some_and(|assets| {
                assets.iter().any(|asset| {
                    let name = asset
                        .get("name")
                        .and_then(|n| n.as_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    name.ends_with(".exe") || name.ends_with(".dmg")
                })
            });
        if !has_desktop_asset {
            continue;
        }
        let is_prefixed_desktop = tag.trim().to_ascii_lowercase().starts_with("desktop-v");
        let replace = match &best {
            None => true,
            Some((_, _, best_semver, best_prefixed)) => {
                semver > *best_semver || (semver == *best_semver && is_prefixed_desktop && !*best_prefixed)
            }
        };
        if replace {
            best = Some((rel, ver_str, semver, is_prefixed_desktop));
        }
    }

    let (chosen, latest_version, _, _) =
        best.ok_or_else(|| "暂未找到桌面端正式发布版本".to_string())?;
    let release_page = chosen
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("https://github.com/Sunshineboy06/ai4s-helper/releases")
        .to_string();
    let notes = chosen
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .lines()
        .take(4)
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string();
    let pub_date = chosen
        .get("published_at")
        .and_then(|v| v.as_str())
        .map(|s| s.chars().take(10).collect::<String>());

    let (plat_key, plat_label) = current_platform_key();
    let mut download_url = release_page.clone();
    if let Some(assets) = chosen.get("assets").and_then(|a| a.as_array()) {
        for asset in assets {
            let name = asset
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let matched = match plat_key {
                "windows_x64" => name.ends_with(".exe"),
                "macos_arm64" => name.ends_with(".dmg") && (name.contains("applesilicon") || name.contains("arm64") || name.contains("aarch64")),
                "macos_x64" => name.ends_with(".dmg") && (name.contains("intel") || name.contains("x64") || name.contains("x86_64")),
                _ => false,
            };
            if matched {
                if let Some(u) = asset.get("browser_download_url").and_then(|u| u.as_str()) {
                    download_url = u.to_string();
                    break;
                }
            }
        }
    }

    let has_update = is_newer_version(&latest_version, APP_VERSION);

    Ok(UpdateCheckResult {
        has_update,
        current_version: APP_VERSION.to_string(),
        latest_version,
        pub_date,
        notes,
        download_url,
        release_page,
        platform_label: plat_label.to_string(),
        source: "github".to_string(),
    })
}

fn pick_platform_download(val: &serde_json::Value, plat_key: &str) -> Option<String> {
    if let Some(downloads) = val.get("downloads").and_then(|d| d.as_object()) {
        if let Some(u) = downloads.get(plat_key).and_then(|v| v.as_str()) {
            if !u.trim().is_empty() {
                return Some(u.trim().to_string());
            }
        }
    }
    let flat_key = match plat_key {
        "windows_x64" => "windows_url",
        "macos_arm64" => "macos_arm64_url",
        "macos_x64" => "macos_x64_url",
        _ => "",
    };
    if !flat_key.is_empty() {
        if let Some(u) = val.get(flat_key).and_then(|v| v.as_str()) {
            if !u.trim().is_empty() {
                return Some(u.trim().to_string());
            }
        }
    }
    None
}

fn normalize_version(v: &str) -> String {
    v.trim().trim_start_matches(['v', 'V']).to_string()
}

/// Accepts desktop release tags (`desktop-v1.2.5` or legacy `v1.2.5`), rejecting `android-v*`.
fn normalize_desktop_tag_version(tag: &str) -> Option<String> {
    let trimmed = tag.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("android-") {
        return None;
    }
    if let Some(rest) = lower.strip_prefix("desktop-v") {
        if rest.is_empty() {
            return None;
        }
        return Some(trimmed[9..].to_string());
    }
    if let Some(rest) = lower.strip_prefix('v') {
        if rest.is_empty() {
            return None;
        }
        return Some(trimmed[1..].to_string());
    }
    None
}

pub fn parse_semver(v: &str) -> Option<(u64, u64, u64)> {
    let clean = normalize_version(v);
    let core = clean.split('-').next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(remote: &str, local: &str) -> bool {
    match (parse_semver(remote), parse_semver(local)) {
        (Some(r), Some(l)) => r > l,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_multi_digit_parts() {
        assert!(is_newer_version("1.2.0", "1.1.0"));
        assert!(is_newer_version("v1.10.0", "1.2.9"));
        assert!(is_newer_version("2.0.0", "1.99.99"));
        assert!(!is_newer_version("1.1.0", "1.1.0"));
        assert!(!is_newer_version("1.0.9", "1.1.0"));
    }

    #[test]
    fn desktop_tag_filter_ignores_android_releases() {
        assert_eq!(
            normalize_desktop_tag_version("desktop-v1.3.0").as_deref(),
            Some("1.3.0")
        );
        assert_eq!(
            normalize_desktop_tag_version("v1.2.4").as_deref(),
            Some("1.2.4")
        );
        assert_eq!(normalize_desktop_tag_version("android-v1.2.5"), None);
        assert_eq!(normalize_desktop_tag_version("android-v2.0.0"), None);
    }

    #[test]
    fn update_download_requires_https_and_known_hosts() {
        assert!(validate_update_url(
            "https://cnb.cool/sunshineboy06/ai4s-helper-release/-/releases/download/v1.2.7/app.exe"
        )
        .is_ok());
        assert!(validate_update_url(
            "https://github.com/Sunshineboy06/ai4s-helper/releases/download/v1.2.7/app.exe"
        )
        .is_ok());
        assert!(validate_update_url("http://github.com/a.exe").is_err());
        assert!(validate_update_url("https://evil.example/a.exe").is_err());
    }

    #[test]
    fn update_version_is_sanitized_for_file_names() {
        assert_eq!(sanitize_version("v1.2.7"), "v1.2.7");
        assert_eq!(sanitize_version("../../etc"), "....etc");
        assert_eq!(sanitize_version(""), "latest");
    }

    #[test]
    fn package_signature_is_checked_from_the_header() {
        assert!(is_valid_package(2 * 1024 * 1024, b"MZ"));
        assert!(!is_valid_package(1024, b"MZ"));
        assert!(!is_valid_package(2 * 1024 * 1024, b"<!"));
    }

    #[test]
    fn powershell_literal_quoting_escapes_single_quotes() {
        assert_eq!(single_quote_ps("C:\\A B\\it's.exe"), "'C:\\A B\\it''s.exe'");
    }
}
