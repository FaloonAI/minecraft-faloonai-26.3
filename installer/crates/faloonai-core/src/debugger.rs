use crate::hardware::HardwareInfo;
use crate::launchers::{read_installed_pack_version, DetectedLauncher, LauncherKind};
use crate::profiles::HardwareProfile;
use crate::{UpdateChannel, INSTANCE_NAME};
use serde::Serialize;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use zip::write::SimpleFileOptions;
use zip::CompressionMethod;
use zip::ZipWriter;

const MAX_LATEST_LOG_BYTES: usize = 2 * 1024 * 1024;
const MAX_CRASH_REPORT_BYTES: usize = 512 * 1024;
const MAX_CRASH_REPORTS_COUNT: usize = 3;

#[derive(Debug, Clone)]
pub struct DebugBundleRequest<'a> {
    pub installer_version: &'a str,
    pub installer_variant: &'a str,
    pub hw: &'a HardwareInfo,
    pub target_launcher: LauncherKind,
    pub selected_profile: HardwareProfile,
    pub update_channel: UpdateChannel,
    pub detected_launchers: &'a [DetectedLauncher],
    pub mc_dir: &'a Path,
    pub installer_logs: &'a [String],
    pub output_path: &'a Path,
}

#[derive(Debug, Clone)]
pub struct DebugBundleSummary {
    pub zip_path: PathBuf,
    pub included_files: Vec<String>,
    pub bytes_written: u64,
}

#[derive(Serialize)]
struct DebugSystemReport {
    installer_version: String,
    installer_variant: String,
    generated_unix_secs: u64,
    hardware: DebugHardwareSnapshot,
    target_launcher: String,
    selected_profile: String,
    update_channel: String,
    installed_pack_version: Option<String>,
    mc_dir: String,
    detected_launchers: Vec<DebugLauncherSnapshot>,
}

#[derive(Serialize)]
struct DebugHardwareSnapshot {
    os_name: String,
    os_build: u32,
    ram_gb: u64,
    ram_mb: u64,
    cpu_name: String,
    cpu_cores: usize,
    gpu_name: String,
    is_discrete_gpu: bool,
    is_ancient_gpu: bool,
}

#[derive(Serialize)]
struct DebugLauncherSnapshot {
    name: String,
    is_installed: bool,
    data_dir: String,
}

pub fn default_debug_bundle_path() -> PathBuf {
    let ts = format_utc_timestamp(SystemTime::now());
    let file_name = format!("faloonai-debug-{ts}.zip");

    if let Ok(profile) = std::env::var("USERPROFILE") {
        let desktop = PathBuf::from(profile).join("Desktop");
        if desktop.is_dir() {
            return desktop.join(file_name);
        }
    }
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(file_name)
}

pub fn create_debug_bundle(req: &DebugBundleRequest<'_>) -> Result<DebugBundleSummary, String> {
    let username = std::env::var("USERNAME").ok();
    create_debug_bundle_with_username(req, username.as_deref())
}

pub fn create_debug_bundle_with_username(
    req: &DebugBundleRequest<'_>,
    username: Option<&str>,
) -> Result<DebugBundleSummary, String> {
    if let Some(parent) = req.output_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Не удалось создать папку для отчёта: {e}"))?;
        }
    }

    let file = File::create(req.output_path)
        .map_err(|e| format!("Не удалось создать ZIP-отчёт '{}': {e}", req.output_path.display()))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut included_files = Vec::new();

    // 1. system.json
    let installed_pack_version = read_installed_pack_version(req.target_launcher, INSTANCE_NAME);
    let report = DebugSystemReport {
        installer_version: req.installer_version.to_string(),
        installer_variant: req.installer_variant.to_string(),
        generated_unix_secs: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        hardware: DebugHardwareSnapshot {
            os_name: req.hw.os_name.clone(),
            os_build: req.hw.os_build,
            ram_gb: req.hw.ram_gb,
            ram_mb: req.hw.ram_mb,
            cpu_name: req.hw.cpu_name.clone(),
            cpu_cores: req.hw.cpu_cores,
            gpu_name: req.hw.gpu_name.clone(),
            is_discrete_gpu: req.hw.is_discrete_gpu,
            is_ancient_gpu: req.hw.is_ancient_gpu,
        },
        target_launcher: req.target_launcher.display_name().to_string(),
        selected_profile: req.selected_profile.as_str().to_string(),
        update_channel: req.update_channel.as_str().to_string(),
        installed_pack_version,
        mc_dir: redact_user_paths(&req.mc_dir.to_string_lossy(), username),
        detected_launchers: req
            .detected_launchers
            .iter()
            .map(|d| DebugLauncherSnapshot {
                name: d.kind.display_name().to_string(),
                is_installed: d.is_installed,
                data_dir: redact_user_paths(&d.data_dir.to_string_lossy(), username),
            })
            .collect(),
    };
    let system_json = serde_json::to_string_pretty(&report)
        .map_err(|e| format!("Ошибка сериализации system.json: {e}"))?;
    write_zip_text(&mut zip, options, "system.json", &system_json)?;
    included_files.push("system.json".to_string());

    // 2. installer.log
    let installer_log = if req.installer_logs.is_empty() {
        "(журнал установщика пуст)\n".to_string()
    } else {
        let joined = req.installer_logs.join("\n");
        format!("{}\n", redact_user_paths(&joined, username))
    };
    write_zip_text(&mut zip, options, "installer.log", &installer_log)?;
    included_files.push("installer.log".to_string());

    // 3. mods.txt
    let mods_dir = req.mc_dir.join("mods");
    if mods_dir.is_dir() {
        let mut mod_names = Vec::new();
        if let Ok(entries) = fs::read_dir(&mods_dir) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    mod_names.push(name.to_string());
                }
            }
        }
        mod_names.sort();
        let mods_txt = if mod_names.is_empty() {
            "(папка mods пуста)\n".to_string()
        } else {
            format!("{}\n", mod_names.join("\n"))
        };
        write_zip_text(&mut zip, options, "mods.txt", &mods_txt)?;
        included_files.push("mods.txt".to_string());
    }

    // 4. Конфиги Minecraft
    let config_targets = [
        (req.mc_dir.join("options.txt"), "minecraft/options.txt"),
        (
            req.mc_dir.join("config").join("DistantHorizons.toml"),
            "minecraft/config/DistantHorizons.toml",
        ),
        (
            req.mc_dir.join("config").join("iris.properties"),
            "minecraft/config/iris.properties",
        ),
    ];
    for (src, zip_name) in config_targets {
        if src.is_file() {
            if let Ok(content) = read_redacted_text_tail(&src, MAX_LATEST_LOG_BYTES, username) {
                write_zip_text(&mut zip, options, zip_name, &content)?;
                included_files.push(zip_name.to_string());
            }
        }
    }

    // 5. minecraft/logs/latest.log
    let latest_log = req.mc_dir.join("logs").join("latest.log");
    if latest_log.is_file() {
        if let Ok(content) = read_redacted_text_tail(&latest_log, MAX_LATEST_LOG_BYTES, username) {
            write_zip_text(&mut zip, options, "minecraft/logs/latest.log", &content)?;
            included_files.push("minecraft/logs/latest.log".to_string());
        }
    }

    // 6. Последние crash-reports/*.txt (до 3 самых свежих)
    let crash_dir = req.mc_dir.join("crash-reports");
    if crash_dir.is_dir() {
        let mut crashes: Vec<(SystemTime, PathBuf, String)> = Vec::new();
        if let Ok(entries) = fs::read_dir(&crash_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file()
                    && p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("txt"))
                {
                    let modified = entry
                        .metadata()
                        .and_then(|m| m.modified())
                        .unwrap_or(UNIX_EPOCH);
                    if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                        crashes.push((modified, p.clone(), name.to_string()));
                    }
                }
            }
        }
        crashes.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.2.cmp(&a.2)));
        for (_, path, name) in crashes.into_iter().take(MAX_CRASH_REPORTS_COUNT) {
            if let Ok(content) = read_redacted_text_tail(&path, MAX_CRASH_REPORT_BYTES, username) {
                let zip_name = format!("minecraft/crash-reports/{name}");
                write_zip_text(&mut zip, options, &zip_name, &content)?;
                included_files.push(zip_name);
            }
        }
    }

    zip.finish()
        .map_err(|e| format!("Ошибка завершения ZIP-архива: {e}"))?;

    let bytes_written = fs::metadata(req.output_path)
        .map(|m| m.len())
        .unwrap_or(0);

    Ok(DebugBundleSummary {
        zip_path: req.output_path.to_path_buf(),
        included_files,
        bytes_written,
    })
}

pub fn open_in_explorer(path: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let arg = format!("/select,{}", path.display());
        let _ = Command::new("explorer.exe")
            .arg(arg)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
}

pub fn redact_user_paths(input: &str, username: Option<&str>) -> String {
    let Some(user) = username.map(str::trim).filter(|u| !u.is_empty()) else {
        return input.to_string();
    };
    let mut out = input.to_string();
    for prefix in [
        format!(r"C:\Users\{user}"),
        format!(r"c:\Users\{user}"),
        format!(r"C:/Users/{user}"),
        format!(r"c:/Users/{user}"),
    ] {
        out = replace_ascii_case_insensitive(&out, &prefix, r"C:\Users\<USER>");
    }
    out
}

fn replace_ascii_case_insensitive(haystack: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return haystack.to_string();
    }
    let hay_lower = haystack.to_ascii_lowercase();
    let needle_lower = needle.to_ascii_lowercase();
    let mut result = String::with_capacity(haystack.len());
    let mut start = 0;

    while let Some(pos) = hay_lower[start..].find(&needle_lower) {
        let abs_pos = start + pos;
        result.push_str(&haystack[start..abs_pos]);
        result.push_str(replacement);
        start = abs_pos + needle.len();
    }
    result.push_str(&haystack[start..]);
    result
}

fn read_redacted_text_tail(
    path: &Path,
    max_bytes: usize,
    username: Option<&str>,
) -> Result<String, String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).map_err(|e| e.to_string())?;

    let (slice, truncated) = if buf.len() > max_bytes {
        (&buf[buf.len() - max_bytes..], true)
    } else {
        (buf.as_slice(), false)
    };

    let text = String::from_utf8_lossy(slice);
    let redacted = redact_user_paths(&text, username);
    if truncated {
        Ok(format!(
            "[... усечено до последних {} КБ ...]\n{}",
            max_bytes / 1024,
            redacted
        ))
    } else {
        Ok(redacted)
    }
}

fn write_zip_text(
    zip: &mut ZipWriter<File>,
    options: SimpleFileOptions,
    name: &str,
    content: &str,
) -> Result<(), String> {
    zip.start_file(name, options)
        .map_err(|e| format!("Ошибка записи '{name}' в ZIP: {e}"))?;
    zip.write_all(content.as_bytes())
        .map_err(|e| format!("Ошибка записи содержимого '{name}': {e}"))?;
    Ok(())
}

fn format_utc_timestamp(time: SystemTime) -> String {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3_600;
    let min = (rem % 3_600) / 60;
    let sec = rem % 60;

    // Алгоритм Ховарда Хиннанта: количество дней с 1970-01-01 -> (год, месяц, день)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    format!("{year:04}{m:02}{d:02}-{hour:02}{min:02}{sec:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread::sleep;
    use std::time::Duration;
    use zip::ZipArchive;

    fn sample_hw() -> HardwareInfo {
        HardwareInfo {
            os_name: "Windows 11 Pro".to_string(),
            os_build: 26100,
            ram_gb: 16,
            ram_mb: 16384,
            cpu_name: "AMD Ryzen 5 5600".to_string(),
            cpu_cores: 12,
            gpu_name: "NVIDIA GeForce RTX 3060".to_string(),
            is_discrete_gpu: true,
            is_ancient_gpu: false,
        }
    }

    #[test]
    fn test_redact_user_paths_masks_username_case_insensitively() {
        let raw = r"Path: C:\Users\Faloon\AppData\Roaming\FreesmLauncher and c:/users/faloon/Desktop";
        let masked = redact_user_paths(raw, Some("Faloon"));
        assert!(!masked.contains("Faloon"));
        assert!(!masked.contains("faloon"));
        assert!(masked.contains(r"C:\Users\<USER>\AppData\Roaming\FreesmLauncher"));
    }

    #[test]
    fn test_create_debug_bundle_collects_all_artifacts_and_limits_crashes() {
        let tmp = std::env::temp_dir().join(format!(
            "faloonai_debug_test_{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mc_dir = tmp.join("mc");
        fs::create_dir_all(mc_dir.join("mods")).unwrap();
        fs::create_dir_all(mc_dir.join("config")).unwrap();
        fs::create_dir_all(mc_dir.join("logs")).unwrap();
        fs::create_dir_all(mc_dir.join("crash-reports")).unwrap();

        fs::write(mc_dir.join("mods").join("sodium.jar"), b"mod").unwrap();
        fs::write(mc_dir.join("options.txt"), b"renderDistance:8\n").unwrap();
        fs::write(
            mc_dir.join("config").join("DistantHorizons.toml"),
            b"lodChunkRenderDistanceRadius = 64\n",
        )
        .unwrap();
        fs::write(
            mc_dir.join("config").join("iris.properties"),
            b"enableShaders=false\n",
        )
        .unwrap();
        fs::write(
            mc_dir.join("logs").join("latest.log"),
            br"[main/INFO]: User C:\Users\SecretUser\mc started",
        )
        .unwrap();

        // Создаём 4 crash-report файла с разными mtime — в ZIP должно попасть не более 3 свежих
        for i in 1..=4 {
            let p = mc_dir
                .join("crash-reports")
                .join(format!("crash-2026-12-14_0{i}.txt"));
            fs::write(&p, format!("crash {i}")).unwrap();
            sleep(Duration::from_millis(20));
        }

        let zip_path = tmp.join("out").join("debug.zip");
        let hw = sample_hw();
        let detected = vec![DetectedLauncher {
            kind: LauncherKind::Freesm,
            is_installed: true,
            data_dir: PathBuf::from(r"C:\Users\SecretUser\FreesmLauncher"),
        }];
        let logs = vec![
            r"Установка в C:\Users\SecretUser\AppData\Roaming\FreesmLauncher".to_string(),
            "Профиль: Balanced".to_string(),
        ];

        let req = DebugBundleRequest {
            installer_version: "0.2.0",
            installer_variant: "modern",
            hw: &hw,
            target_launcher: LauncherKind::Freesm,
            selected_profile: HardwareProfile::Balanced,
            update_channel: UpdateChannel::Stable,
            detected_launchers: &detected,
            mc_dir: &mc_dir,
            installer_logs: &logs,
            output_path: &zip_path,
        };

        let summary = create_debug_bundle_with_username(&req, Some("SecretUser")).unwrap();
        assert!(summary.zip_path.is_file());
        assert!(summary.bytes_written > 0);

        let file = File::open(&zip_path).unwrap();
        let mut archive = ZipArchive::new(file).unwrap();

        let mut names = Vec::new();
        for i in 0..archive.len() {
            names.push(archive.by_index(i).unwrap().name().to_string());
        }

        assert!(names.contains(&"system.json".to_string()));
        assert!(names.contains(&"installer.log".to_string()));
        assert!(names.contains(&"mods.txt".to_string()));
        assert!(names.contains(&"minecraft/options.txt".to_string()));
        assert!(names.contains(&"minecraft/config/DistantHorizons.toml".to_string()));
        assert!(names.contains(&"minecraft/config/iris.properties".to_string()));
        assert!(names.contains(&"minecraft/logs/latest.log".to_string()));

        let crash_entries: Vec<_> = names
            .iter()
            .filter(|n| n.starts_with("minecraft/crash-reports/"))
            .collect();
        assert_eq!(crash_entries.len(), 3);
        assert!(!names.contains(&"minecraft/crash-reports/crash-2026-12-14_01.txt".to_string()));

        // Проверяем, что имя пользователя замаскировано и в system.json, и в installer.log, и в latest.log
        for target in ["system.json", "installer.log", "minecraft/logs/latest.log"] {
            let mut s = String::new();
            archive.by_name(target).unwrap().read_to_string(&mut s).unwrap();
            assert!(!s.contains("SecretUser"), "{target} leaked username");
        }

        let _ = fs::remove_dir_all(&tmp);
    }
}
