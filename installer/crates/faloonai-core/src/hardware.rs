use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

#[derive(Debug, Clone)]
pub struct HardwareInfo {
    pub os_name: String,
    pub os_build: u32,
    pub ram_gb: u64,
    pub ram_mb: u64,
    pub cpu_name: String,
    pub cpu_cores: usize,
    pub gpu_name: String,
    pub is_discrete_gpu: bool,
    pub is_ancient_gpu: bool,
}

impl HardwareInfo {
    /// Возвращает true для Windows 10 (build >= 10240) и Windows 11 (build >= 22000).
    pub fn is_modern_windows(&self) -> bool {
        self.os_build >= 10240
    }
}

pub fn detect_hardware() -> HardwareInfo {
    // Запрашиваем только RAM и CPU (без медленного опроса SWAP и списка процессов на Windows)
    let mut sys = System::new_with_specifics(
        RefreshKind::nothing()
            .with_memory(MemoryRefreshKind::nothing().with_ram())
            .with_cpu(CpuRefreshKind::nothing()),
    );
    sys.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());

    let ram_mb = sys.total_memory() / (1024 * 1024);
    let ram_gb = (ram_mb + 512) / 1024;
    let cpu_cores = sys.cpus().len();
    let cpu_name = sys
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown CPU".to_string());

    let os_name = System::long_os_version().unwrap_or_else(|| "Windows".to_string());
    let os_build = detect_windows_build();

    let gpus = detect_gpus_win32();
    let (gpu_name, is_discrete_gpu, is_ancient_gpu) = classify_gpus(&gpus);

    HardwareInfo {
        os_name,
        os_build,
        ram_gb,
        ram_mb,
        cpu_name,
        cpu_cores,
        gpu_name,
        is_discrete_gpu,
        is_ancient_gpu,
    }
}

fn detect_windows_build() -> u32 {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    if let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
    {
        for val_name in ["CurrentBuildNumber", "CurrentBuild"] {
            if let Ok(s) = key.get_value::<String, _>(val_name) {
                if let Ok(n) = s.trim().parse::<u32>() {
                    if n > 0 {
                        return n;
                    }
                }
            }
        }
    }

    System::os_version()
        .map(|v| parse_windows_build_from_str(&v))
        .unwrap_or(0)
}

fn parse_windows_build_from_str(v: &str) -> u32 {
    v.split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<u32>().ok())
        .last()
        .unwrap_or(0)
}

fn detect_gpus_win32() -> Vec<String> {
    use winapi::um::wingdi::{DISPLAY_DEVICEW, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP};
    use winapi::um::winuser::EnumDisplayDevicesW;

    let mut result = Vec::new();
    let mut idx = 0u32;

    loop {
        let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        dd.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;

        let ok = unsafe { EnumDisplayDevicesW(std::ptr::null(), idx, &mut dd, 0) };
        if ok == 0 {
            break;
        }
        idx += 1;

        if (dd.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP) == 0 && idx > 4 {
            continue;
        }

        let len = dd
            .DeviceString
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(dd.DeviceString.len());
        let name = OsString::from_wide(&dd.DeviceString[..len])
            .to_string_lossy()
            .trim()
            .to_string();

        if !name.is_empty()
            && !name.contains("Microsoft Basic Display")
            && !result.contains(&name)
        {
            result.push(name);
        }
    }

    result
}

pub fn classify_gpus(gpus: &[String]) -> (String, bool, bool) {
    if gpus.is_empty() {
        return ("Unknown GPU".to_string(), false, true);
    }

    let mut chosen = gpus[0].clone();
    let mut is_discrete = false;

    for g in gpus {
        let upper = g.to_uppercase();
        let discrete = (upper.contains("NVIDIA")
            || upper.contains("GEFORCE")
            || upper.contains("RTX")
            || upper.contains("GTX")
            || upper.contains("RADEON RX")
            || upper.contains("RADEON R9")
            || upper.contains("RADEON R7")
            || upper.contains("ARC "))
            && !upper.contains("GRAPHICS");

        if discrete {
            chosen = g.clone();
            is_discrete = true;
            break;
        }
    }

    let upper = chosen.to_uppercase();
    let is_ancient = upper.contains("HD GRAPHICS 2000")
        || upper.contains("HD GRAPHICS 3000")
        || upper.contains("HD GRAPHICS 4000")
        || upper.contains("GMA")
        || upper.contains("GT 2")
        || upper.contains("GT 4")
        || upper.contains("GT 6")
        || upper.contains("GT 7")
        || upper.contains("RADEON HD")
        || (!is_discrete && (upper.contains("INTEL") || !upper.contains("VEGA")));

    (chosen, is_discrete, is_ancient)
}

pub fn is_high_end_gpu(gpu_name: &str) -> bool {
    let upper = gpu_name.to_uppercase();
    let markers = [
        "RTX 306", "RTX 307", "RTX 308", "RTX 309",
        "RTX 40", "RTX 50",
        "RX 67", "RX 68", "RX 69",
        "RX 77", "RX 78", "RX 79",
        "RX 90",
    ];
    markers.iter().any(|m| upper.contains(m))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_gpus_prefers_discrete() {
        let gpus = vec![
            "Intel(R) UHD Graphics 630".to_string(),
            "NVIDIA GeForce RTX 3060".to_string(),
        ];
        let (name, discrete, ancient) = classify_gpus(&gpus);
        assert_eq!(name, "NVIDIA GeForce RTX 3060");
        assert!(discrete);
        assert!(!ancient);
        assert!(is_high_end_gpu(&name));
    }

    #[test]
    fn test_classify_ancient_igpu() {
        let gpus = vec!["Intel(R) HD Graphics 3000".to_string()];
        let (_name, discrete, ancient) = classify_gpus(&gpus);
        assert!(!discrete);
        assert!(ancient);
    }

    #[test]
    fn test_modern_windows_detection() {
        let win7 = HardwareInfo {
            os_name: "Windows 7".into(),
            os_build: 7601,
            ram_gb: 8,
            ram_mb: 8192,
            cpu_name: "CPU".into(),
            cpu_cores: 4,
            gpu_name: "GPU".into(),
            is_discrete_gpu: true,
            is_ancient_gpu: false,
        };
        assert!(!win7.is_modern_windows());

        let win11 = HardwareInfo {
            os_build: 22631,
            ..win7
        };
        assert!(win11.is_modern_windows());
    }

    #[test]
    fn test_windows_build_detection_and_parsing() {
        assert_eq!(parse_windows_build_from_str("11 (26100)"), 26100);
        assert_eq!(parse_windows_build_from_str("10.0.19045"), 19045);
        assert!(detect_windows_build() > 0);
    }
}
