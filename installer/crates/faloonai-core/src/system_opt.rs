use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;
use winreg::enums::{HKEY_CURRENT_USER, KEY_WRITE};
use winreg::RegKey;

#[derive(Debug, Clone, Copy)]
pub struct SystemOptConfig {
    pub prefer_discrete_gpu: bool,
    pub enable_game_mode: bool,
    pub high_perf_power_plan: bool,
}

impl Default for SystemOptConfig {
    fn default() -> Self {
        Self {
            prefer_discrete_gpu: true,
            enable_game_mode: true,
            high_perf_power_plan: true,
        }
    }
}

/// Парсит мажорную версию Java из вывода `java -version`.
pub fn parse_java_major_version(stderr_or_stdout: &str) -> Option<u32> {
    for line in stderr_or_stdout.lines() {
        let trimmed = line.trim();
        if let Some(start) = trimmed.find('"') {
            let rest = &trimmed[start + 1..];
            if let Some(end) = rest.find('"') {
                let ver_str = &rest[..end];
                let major_part = ver_str.split(['.', '-', '_']).next()?;
                if let Ok(major) = major_part.parse::<u32>() {
                    return Some(major);
                }
            }
        }
    }
    None
}

pub fn check_java_major(java_exe: &Path) -> Option<u32> {
    let out = Command::new(java_exe).arg("-version").output().ok()?;
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    parse_java_major_version(&combined)
}

/// Ищет установленные `javaw.exe` версии 25+ на ПК.
pub fn find_java_25_executables() -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    if let Some(jh) = env::var_os("JAVA_HOME") {
        candidates.push(PathBuf::from(jh).join("bin").join("javaw.exe"));
    }

    if let Some(appdata) = env::var_os("APPDATA") {
        let app = PathBuf::from(appdata);
        for launcher in ["FreesmLauncher", "PrismLauncher"] {
            let jdir = app.join(launcher).join("java");
            if let Ok(entries) = std::fs::read_dir(jdir) {
                for e in entries.flatten() {
                    candidates.push(e.path().join("bin").join("javaw.exe"));
                }
            }
        }
    }

    for pf in ["C:\\Program Files\\Eclipse Adoptium", "C:\\Program Files\\Java"] {
        if let Ok(entries) = std::fs::read_dir(pf) {
            for e in entries.flatten() {
                candidates.push(e.path().join("bin").join("javaw.exe"));
            }
        }
    }

    if let Ok(out) = Command::new("where").arg("javaw.exe").output() {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let p = PathBuf::from(line.trim());
            if !p.as_os_str().is_empty() {
                candidates.push(p);
            }
        }
    }

    let mut valid = Vec::new();
    for c in candidates {
        if !c.is_file() || valid.contains(&c) {
            continue;
        }
        let java_cli = c.with_file_name("java.exe");
        let probe = if java_cli.is_file() { &java_cli } else { &c };
        if check_java_major(probe).unwrap_or(0) >= 25 {
            valid.push(c);
        }
    }
    valid
}

/// Применяет безопасные оптимизации Windows для Minecraft.
pub fn apply_system_optimizations(
    cfg: SystemOptConfig,
    is_modern_windows: bool,
    log: &mut dyn FnMut(&str),
) {
    let java_exes = find_java_25_executables();
    if java_exes.is_empty() {
        log("Предупреждение: Java 25+ не найдена в стандартных путях (Freesm скачает её при запуске).");
    } else {
        log(&format!("Найдено Java 25+: {} шт.", java_exes.len()));
    }

    if cfg.prefer_discrete_gpu && is_modern_windows && !java_exes.is_empty() {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok((key, _)) = hkcu.create_subkey_with_flags(
            "Software\\Microsoft\\DirectX\\UserGpuPreferences",
            KEY_WRITE,
        ) {
            let mut count = 0usize;
            for exe in &java_exes {
                let exe_str = exe.to_string_lossy().to_string();
                if key.set_value(&exe_str, &"GpuPreference=2;").is_ok() {
                    count += 1;
                }
            }
            if count > 0 {
                log(&format!("Включена высокая производительность GPU для {count} путей javaw.exe."));
            }
        }
    }

    if cfg.enable_game_mode && is_modern_windows {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok((key, _)) =
            hkcu.create_subkey_with_flags("Software\\Microsoft\\GameBar", KEY_WRITE)
        {
            if key.set_value("AutoGameModeEnabled", &1u32).is_ok() {
                log("Включён Игровой режим Windows (Game Mode).");
            }
        }
    }

    if cfg.high_perf_power_plan {
        // GUID стандартной схемы "Высокая производительность"
        let status = Command::new("powercfg")
            .args(["/setactive", "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c"])
            .status();
        if matches!(status, Ok(s) if s.success()) {
            log("Активирована схема электропитания «Высокая производительность».");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_java_major_version() {
        let jdk25 = "openjdk version \"25.0.1\" 2025-10-21\nOpenJDK Runtime Environment";
        assert_eq!(parse_java_major_version(jdk25), Some(25));

        let jdk21 = "java version \"21.0.2\" 2024-01-16 LTS";
        assert_eq!(parse_java_major_version(jdk21), Some(21));

        let invalid = "not a java output";
        assert_eq!(parse_java_major_version(invalid), None);
    }
}
