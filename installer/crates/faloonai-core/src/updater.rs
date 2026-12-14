use crate::mrpack::{download_file, GITHUB_REPO};
use crate::UpdateChannel;
use serde::Deserialize;
use std::cmp::Ordering;
use std::env;
use std::fs;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct UpdateStatus {
    pub channel: UpdateChannel,
    pub latest_tag: String,
    pub pack_update_available: bool,
    pub installer_update_available: bool,
    pub installer_download_url: Option<String>,
    pub mrpack_download_url: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct GitHubRelease {
    pub tag_name: String,
    pub prerelease: bool,
    pub draft: bool,
    pub assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct GitHubAsset {
    pub name: String,
    pub browser_download_url: String,
}

pub fn check_for_updates(
    installed_pack_version: Option<&str>,
    channel: UpdateChannel,
) -> Result<UpdateStatus, String> {
    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases?per_page=15");
    let resp = ureq::get(&url)
        .set("User-Agent", "FaloonAI-Installer")
        .call()
        .map_err(|e| format!("Не удалось проверить обновления: {e}"))?;

    let releases: Vec<GitHubRelease> = resp
        .into_json()
        .map_err(|e| format!("Ошибка разбора релизов GitHub: {e}"))?;

    let rel = select_release_for_channel(&releases, channel)
        .ok_or_else(|| format!("Не найдено релизов для канала {}", channel.as_str()))?;

    let latest_pack_ver = rel.tag_name.trim_start_matches('v').to_string();
    let pack_update_available = match installed_pack_version {
        Some(cur) => is_newer_version(&latest_pack_ver, cur.trim_start_matches('v')),
        None => false,
    };

    // Ищем ассет установщика и извлекаем версию установщика из имени вида `faloonai-installer-vX.Y.Z.exe`
    // (чтобы версия сборки не вызывала ложное срабатывание обновления .exe).
    let current_installer = env!("CARGO_PKG_VERSION");
    let installer_asset = rel
        .assets
        .iter()
        .find(|a| {
            let l = a.name.to_lowercase();
            l.contains("installer") && l.ends_with(".exe") && !l.contains("legacy")
        })
        .or_else(|| {
            rel.assets
                .iter()
                .find(|a| a.name.to_lowercase().ends_with(".exe"))
        });

    let installer_download_url = installer_asset.map(|a| a.browser_download_url.clone());
    let installer_update_available = installer_asset
        .and_then(|a| extract_version_from_filename(&a.name))
        .map(|v| is_newer_version(&v, current_installer))
        .unwrap_or(false);

    let mrpack_download_url = rel
        .assets
        .iter()
        .find(|a| a.name.to_lowercase().ends_with(".mrpack"))
        .map(|a| a.browser_download_url.clone());

    Ok(UpdateStatus {
        channel,
        latest_tag: rel.tag_name.clone(),
        pack_update_available,
        installer_update_available,
        installer_download_url,
        mrpack_download_url,
    })
}

pub fn select_release_for_channel(
    releases: &[GitHubRelease],
    channel: UpdateChannel,
) -> Option<&GitHubRelease> {
    let mut published = releases.iter().filter(|r| !r.draft);
    match channel {
        UpdateChannel::Stable => published.filter(|r| !r.prerelease).next(),
        UpdateChannel::Beta => published.next(),
    }
}

pub fn extract_version_from_filename(name: &str) -> Option<String> {
    let lower = name.to_lowercase();
    let idx = lower.find("-v")?;
    let rest = &name[idx + 2..];
    let end = rest
        .rfind('.')
        .unwrap_or(rest.len());
    let candidate = &rest[..end];
    if candidate.chars().next()?.is_ascii_digit() {
        Some(candidate.to_string())
    } else {
        None
    }
}

/// Безопасное самообновление запущенного .exe на Windows через временный .bat.
pub fn self_update_from_url(download_url: &str) -> Result<(), String> {
    let current_exe = env::current_exe()
        .map_err(|e| format!("Не удалось определить путь текущего .exe: {e}"))?;
    let parent = current_exe
        .parent()
        .ok_or_else(|| "Некорректный путь .exe".to_string())?;

    let new_exe = parent.join("faloonai-installer.new.exe");
    download_file(download_url, &new_exe, None)?;

    let bat_path = env::temp_dir().join("faloonai-self-update.bat");
    let bat_content = format!(
        "@echo off\r\n\
        ping 127.0.0.1 -n 2 > nul\r\n\
        move /y \"{new}\" \"{cur}\"\r\n\
        start \"\" \"{cur}\"\r\n\
        del \"%~f0\"\r\n",
        new = new_exe.display(),
        cur = current_exe.display(),
    );

    fs::write(&bat_path, bat_content.as_bytes())
        .map_err(|e| format!("Не удалось создать скрипт обновления: {e}"))?;

    Command::new("cmd")
        .args(["/C", "start", "/min", "", &bat_path.to_string_lossy()])
        .spawn()
        .map_err(|e| format!("Не удалось запустить скрипт обновления: {e}"))?;

    std::process::exit(0);
}

#[derive(Debug, PartialEq, Eq)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Option<String>,
}

fn parse_semver(s: &str) -> SemVer {
    let trimmed = s.trim().trim_start_matches('v');
    let (core, pre) = match trimmed.split_once('-') {
        Some((c, p)) => (c, Some(p.to_string())),
        None => (trimmed, None),
    };
    let mut parts = core.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    SemVer {
        major: parts.next().unwrap_or(0),
        minor: parts.next().unwrap_or(0),
        patch: parts.next().unwrap_or(0),
        pre,
    }
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.major, self.minor, self.patch).cmp(&(other.major, other.minor, other.patch)) {
            Ordering::Equal => match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater, // 1.2.0 > 1.2.0-beta.1
                (Some(_), None) => Ordering::Less,    // 1.2.0-beta.1 < 1.2.0
                (Some(a), Some(b)) => a.cmp(b),
            },
            ord => ord,
        }
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub fn is_newer_version(candidate: &str, current: &str) -> bool {
    parse_semver(candidate) > parse_semver(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_comparison_with_prerelease() {
        assert!(is_newer_version("0.2.0", "0.1.0"));
        assert!(is_newer_version("1.0.0", "0.9.9"));
        assert!(!is_newer_version("0.1.0", "0.1.0"));
        assert!(!is_newer_version("0.1.0", "0.2.0"));

        assert!(is_newer_version("1.2.0", "1.2.0-beta.1"));
        assert!(!is_newer_version("1.2.0-beta.1", "1.2.0"));
        assert!(is_newer_version("1.2.0-beta.2", "1.2.0-beta.1"));
    }

    #[test]
    fn test_select_release_for_channel() {
        let releases = vec![
            GitHubRelease {
                tag_name: "v1.2.0-beta.1".into(),
                prerelease: true,
                draft: false,
                assets: vec![],
            },
            GitHubRelease {
                tag_name: "v1.1.4".into(),
                prerelease: false,
                draft: false,
                assets: vec![],
            },
        ];

        assert_eq!(
            select_release_for_channel(&releases, UpdateChannel::Stable)
                .unwrap()
                .tag_name,
            "v1.1.4"
        );
        assert_eq!(
            select_release_for_channel(&releases, UpdateChannel::Beta)
                .unwrap()
                .tag_name,
            "v1.2.0-beta.1"
        );
    }

    #[test]
    fn test_extract_version_from_filename() {
        assert_eq!(
            extract_version_from_filename("faloonai-installer-v0.2.0.exe").as_deref(),
            Some("0.2.0")
        );
        assert_eq!(extract_version_from_filename("faloonai-installer.exe"), None);
    }
}
