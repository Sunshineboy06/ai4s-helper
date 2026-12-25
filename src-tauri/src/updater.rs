use crate::state::APP_VERSION;
use serde::Serialize;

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
}
