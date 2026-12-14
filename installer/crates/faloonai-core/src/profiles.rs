use crate::hardware::{is_high_end_gpu, HardwareInfo};
use crate::CliProfile;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HardwareProfile {
    Potato,
    Low,
    Balanced,
    High,
}

impl HardwareProfile {
    pub fn as_str(&self) -> &'static str {
        match self {
            HardwareProfile::Potato => "Potato",
            HardwareProfile::Low => "Low",
            HardwareProfile::Balanced => "Balanced",
            HardwareProfile::High => "High",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProfileSettings {
    pub profile: HardwareProfile,
    pub min_mem_mb: u64,
    pub max_mem_mb: u64,
    pub render_distance: u32,
    pub simulation_distance: u32,
    pub particles: u32,
    pub entity_distance: &'static str,
    pub biome_blend: u32,
    pub mipmap_levels: u32,
    pub graphics_mode: Option<u32>,
    pub dh_distance: u32,
    pub dh_quality: &'static str,
    pub shader_pack: &'static str,
    pub enable_shaders: bool,
    pub disable_heavy_mods: bool,
}

/// Префиксы имён .jar модов, отключаемых на профиле Potato.
pub const POTATO_DISABLED_MOD_PREFIXES: &[&str] = &[
    "iris-",
    "distanthorizons-",
    "chunksmith-",
    "sound-physics-remastered-",
    "notenoughanimations-",
    "bettergrassify-",
];

pub fn resolve_profile(requested: CliProfile, hw: &HardwareInfo) -> HardwareProfile {
    match requested {
        CliProfile::Potato => HardwareProfile::Potato,
        CliProfile::Low => HardwareProfile::Low,
        CliProfile::Balanced => HardwareProfile::Balanced,
        CliProfile::High => HardwareProfile::High,
        CliProfile::Auto => {
            if hw.ram_gb <= 6 || hw.cpu_cores <= 2 || (hw.is_ancient_gpu && hw.ram_gb < 12) {
                HardwareProfile::Potato
            } else if hw.ram_gb < 14 || (!hw.is_discrete_gpu && hw.ram_gb < 24) {
                HardwareProfile::Low
            } else if hw.ram_gb >= 28 && is_high_end_gpu(&hw.gpu_name) {
                HardwareProfile::High
            } else {
                HardwareProfile::Balanced
            }
        }
    }
}

pub fn get_profile_settings(profile: HardwareProfile, hw_ram_mb: u64) -> ProfileSettings {
    match profile {
        HardwareProfile::Potato => {
            // На системах с <= 4.5 ГБ ОЗУ сама Windows 10/11 занимает ~2.5 ГБ;
            // ограничиваемся 1536 МБ, чтобы избежать предупреждений лаунчера и свопинга.
            let (min_mem, max_mem) = if hw_ram_mb <= 4608 {
                (1024, 1536)
            } else {
                let safe_cap = ((hw_ram_mb * 55) / 100).clamp(1536, 3072);
                let max_m = (safe_cap / 256) * 256;
                let min_m = if max_m >= 2560 { 1536 } else { 1024 };
                (min_m, max_m)
            };
            ProfileSettings {
                profile,
                min_mem_mb: min_mem,
                max_mem_mb: max_mem,
                render_distance: 5,
                simulation_distance: 4,
                particles: 2,
                entity_distance: "0.5",
                biome_blend: 0,
                mipmap_levels: 0,
                graphics_mode: Some(0),
                dh_distance: 32,
                dh_quality: "LOW",
                shader_pack: "",
                enable_shaders: false,
                disable_heavy_mods: true,
            }
        }
        HardwareProfile::Low => ProfileSettings {
            profile,
            min_mem_mb: 2048,
            max_mem_mb: 4096,
            render_distance: 6,
            simulation_distance: 5,
            particles: 2,
            entity_distance: "0.75",
            biome_blend: 1,
            mipmap_levels: 2,
            graphics_mode: None,
            dh_distance: 64,
            dh_quality: "LOW",
            shader_pack: "Mellow v3.5.1.zip",
            enable_shaders: false,
            disable_heavy_mods: false,
        },
        HardwareProfile::Balanced => ProfileSettings {
            profile,
            min_mem_mb: 4096,
            max_mem_mb: 6144,
            render_distance: 8,
            simulation_distance: 6,
            particles: 1,
            entity_distance: "1.0",
            biome_blend: 2,
            mipmap_levels: 4,
            graphics_mode: None,
            dh_distance: 128,
            dh_quality: "MEDIUM",
            shader_pack: "MakeUp-UltraFast-9.6b.zip",
            enable_shaders: false,
            disable_heavy_mods: false,
        },
        HardwareProfile::High => ProfileSettings {
            profile,
            min_mem_mb: 4096,
            max_mem_mb: 8192,
            render_distance: 12,
            simulation_distance: 6,
            particles: 0,
            entity_distance: "1.25",
            biome_blend: 3,
            mipmap_levels: 4,
            graphics_mode: None,
            dh_distance: 192,
            dh_quality: "MEDIUM",
            shader_pack: "ComplementaryReimagined_r5.10.1.zip",
            enable_shaders: false,
            disable_heavy_mods: false,
        },
    }
}

/// Применяет профиль к options.txt, DistantHorizons.toml, iris.properties (строго UTF-8 без BOM)
/// и управляет .jar.disabled в mods/.
pub fn apply_profile_to_mc_dir(
    mc_dir: &Path,
    settings: &ProfileSettings,
    skip_options: bool,
) -> Result<(), String> {
    if !skip_options {
        let opt_path = mc_dir.join("options.txt");
        if opt_path.is_file() {
            let content = fs::read_to_string(&opt_path)
                .map_err(|e| format!("Ошибка чтения options.txt: {e}"))?;
            let updated = update_options_txt(&content, settings);
            fs::write(&opt_path, updated.as_bytes())
                .map_err(|e| format!("Ошибка записи options.txt: {e}"))?;
        }
    }

    let dh_path = mc_dir.join("config").join("DistantHorizons.toml");
    if dh_path.is_file() {
        let content = fs::read_to_string(&dh_path)
            .map_err(|e| format!("Ошибка чтения DistantHorizons.toml: {e}"))?;
        let updated = update_dh_toml(&content, settings);
        fs::write(&dh_path, updated.as_bytes())
            .map_err(|e| format!("Ошибка записи DistantHorizons.toml: {e}"))?;
    }

    let iris_path = mc_dir.join("config").join("iris.properties");
    if iris_path.is_file() {
        let content = fs::read_to_string(&iris_path)
            .map_err(|e| format!("Ошибка чтения iris.properties: {e}"))?;
        let updated = update_iris_properties(&content, settings);
        fs::write(&iris_path, updated.as_bytes())
            .map_err(|e| format!("Ошибка записи iris.properties: {e}"))?;
    }

    let mods_dir = mc_dir.join("mods");
    if mods_dir.is_dir() {
        toggle_heavy_mods(&mods_dir, settings.disable_heavy_mods)?;
    }

    Ok(())
}

fn replace_kv_line(text: &str, key: &str, sep: &str, new_val: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let prefix_len = line.len() - trimmed.len();
        let line_ending = if line.ends_with("\r\n") {
            "\r\n"
        } else if line.ends_with('\n') {
            "\n"
        } else {
            ""
        };

        if let Some(rest) = trimmed.strip_prefix(key) {
            let after_key = rest.trim_start();
            let sep_trimmed = sep.trim_start();
            if rest.starts_with(sep) || (!sep_trimmed.is_empty() && after_key.starts_with(sep_trimmed)) {
                out.push_str(&line[..prefix_len]);
                out.push_str(key);
                out.push_str(sep);
                out.push_str(new_val);
                out.push_str(line_ending);
                continue;
            }
        }
        out.push_str(line);
    }
    out
}

fn update_options_txt(content: &str, s: &ProfileSettings) -> String {
    let mut out = content.to_string();
    out = replace_kv_line(&out, "renderDistance", ":", &s.render_distance.to_string());
    out = replace_kv_line(&out, "simulationDistance", ":", &s.simulation_distance.to_string());
    out = replace_kv_line(&out, "particles", ":", &s.particles.to_string());
    out = replace_kv_line(&out, "entityDistanceScaling", ":", s.entity_distance);
    out = replace_kv_line(&out, "biomeBlendRadius", ":", &s.biome_blend.to_string());
    out = replace_kv_line(&out, "mipmapLevels", ":", &s.mipmap_levels.to_string());
    if let Some(gm) = s.graphics_mode {
        out = replace_kv_line(&out, "graphicsMode", ":", &gm.to_string());
    }
    out
}

fn update_dh_toml(content: &str, s: &ProfileSettings) -> String {
    let mut out = content.to_string();
    out = replace_kv_line(&out, "lodChunkRenderDistanceRadius", " = ", &s.dh_distance.to_string());
    out = replace_kv_line(&out, "verticalQuality", " = ", &format!("\"{}\"", s.dh_quality));
    out = replace_kv_line(&out, "horizontalQuality", " = ", &format!("\"{}\"", s.dh_quality));
    out = replace_kv_line(&out, "enableSsao", " = ", "false");
    out
}

fn update_iris_properties(content: &str, s: &ProfileSettings) -> String {
    let mut out = content.to_string();
    out = replace_kv_line(&out, "shaderPack", "=", s.shader_pack);
    out = replace_kv_line(
        &out,
        "enableShaders",
        "=",
        if s.enable_shaders { "true" } else { "false" },
    );
    out
}

fn toggle_heavy_mods(mods_dir: &Path, disable: bool) -> Result<(), String> {
    let entries = fs::read_dir(mods_dir)
        .map_err(|e| format!("Ошибка чтения папки mods: {e}"))?;

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower = file_name.to_lowercase();
        let is_heavy = POTATO_DISABLED_MOD_PREFIXES
            .iter()
            .any(|p| lower.starts_with(p));
        if !is_heavy {
            continue;
        }

        if disable && lower.ends_with(".jar") {
            let target = mods_dir.join(format!("{file_name}.disabled"));
            fs::rename(&path, &target)
                .map_err(|e| format!("Не удалось отключить {file_name}: {e}"))?;
        } else if !disable && lower.ends_with(".jar.disabled") {
            let orig_name = &file_name[..file_name.len() - ".disabled".len()];
            let target = mods_dir.join(orig_name);
            fs::rename(&path, &target)
                .map_err(|e| format!("Не удалось включить {file_name}: {e}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_hw(ram_gb: u64, cpu_cores: usize, gpu_name: &str, is_discrete_gpu: bool, is_ancient_gpu: bool) -> HardwareInfo {
        HardwareInfo {
            os_name: "Windows 11".into(),
            os_build: 22631,
            ram_gb,
            ram_mb: ram_gb * 1024,
            cpu_name: "Test CPU".into(),
            cpu_cores,
            gpu_name: gpu_name.into(),
            is_discrete_gpu,
            is_ancient_gpu,
        }
    }

    fn make_temp_dir(tag: &str) -> PathBuf {
        let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("faloonai-profiles-{tag}-{ts}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_potato_profile_selection() {
        let hw = HardwareInfo {
            os_name: "Windows 7".into(),
            os_build: 7601,
            ..make_hw(4, 2, "Intel HD Graphics 3000", false, true)
        };
        assert_eq!(resolve_profile(CliProfile::Auto, &hw), HardwareProfile::Potato);
        let s = get_profile_settings(HardwareProfile::Potato, hw.ram_mb);
        assert_eq!(s.min_mem_mb, 1024);
        assert_eq!(s.max_mem_mb, 1536);
        assert!(s.disable_heavy_mods);
    }

    #[test]
    fn test_resolve_low_balanced_high_profiles() {
        let low_igpu = make_hw(16, 4, "Intel(R) UHD Graphics 630", false, false);
        assert_eq!(resolve_profile(CliProfile::Auto, &low_igpu), HardwareProfile::Low);

        let low_12gb = make_hw(12, 6, "NVIDIA GeForce GTX 1650", true, false);
        assert_eq!(resolve_profile(CliProfile::Auto, &low_12gb), HardwareProfile::Low);

        let balanced = make_hw(32, 12, "Radeon RX 580 Series", true, false);
        assert_eq!(resolve_profile(CliProfile::Auto, &balanced), HardwareProfile::Balanced);

        let high = make_hw(32, 16, "NVIDIA GeForce RTX 4070", true, false);
        assert_eq!(resolve_profile(CliProfile::Auto, &high), HardwareProfile::High);

        // Явный выбор переопределяет Auto
        assert_eq!(resolve_profile(CliProfile::High, &low_igpu), HardwareProfile::High);
        assert_eq!(resolve_profile(CliProfile::Low, &high), HardwareProfile::Low);
    }

    #[test]
    fn test_toggle_heavy_mods_and_restore() {
        let root = make_temp_dir("mods");
        let mods_dir = root.join("mods");
        fs::create_dir_all(&mods_dir).unwrap();

        let iris = mods_dir.join("iris-1.8.0.jar");
        let dh = mods_dir.join("DistantHorizons-3.4.1.jar");
        let sodium = mods_dir.join("sodium-0.6.0.jar");
        fs::write(&iris, b"iris").unwrap();
        fs::write(&dh, b"dh").unwrap();
        fs::write(&sodium, b"sodium").unwrap();

        // Potato отключает тяжёлые моды, но не трогает sodium
        let potato = get_profile_settings(HardwareProfile::Potato, 4096);
        apply_profile_to_mc_dir(&root, &potato, true).unwrap();
        assert!(!iris.exists());
        assert!(!dh.exists());
        assert!(mods_dir.join("iris-1.8.0.jar.disabled").is_file());
        assert!(mods_dir.join("DistantHorizons-3.4.1.jar.disabled").is_file());
        assert!(sodium.is_file());

        // Balanced возвращает тяжёлые моды обратно в .jar
        let balanced = get_profile_settings(HardwareProfile::Balanced, 16384);
        apply_profile_to_mc_dir(&root, &balanced, true).unwrap();
        assert!(iris.is_file());
        assert!(dh.is_file());
        assert!(!mods_dir.join("iris-1.8.0.jar.disabled").exists());
        assert!(sodium.is_file());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_utf8_no_bom_updates() {
        let opt = "renderDistance:12\nparticles:0\n";
        let s = get_profile_settings(HardwareProfile::Potato, 4096);
        let res = update_options_txt(opt, &s);
        assert!(res.contains("renderDistance:5"));
        assert!(res.contains("particles:2"));
        assert!(!res.starts_with('\u{feff}'));
    }

    #[test]
    fn test_update_dh_toml_and_iris_properties_no_bom() {
        let root = make_temp_dir("configs");
        fs::create_dir_all(root.join("config")).unwrap();
        fs::write(
            root.join("config").join("DistantHorizons.toml"),
            "lodChunkRenderDistanceRadius = 256\nverticalQuality = \"HIGH\"\nhorizontalQuality = \"HIGH\"\nenableSsao = true\n",
        )
        .unwrap();
        fs::write(
            root.join("config").join("iris.properties"),
            "shaderPack=Old.zip\nenableShaders=true\n",
        )
        .unwrap();

        let high = get_profile_settings(HardwareProfile::High, 32768);
        apply_profile_to_mc_dir(&root, &high, true).unwrap();

        let dh_bytes = fs::read(root.join("config").join("DistantHorizons.toml")).unwrap();
        assert!(!dh_bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
        let dh_str = String::from_utf8(dh_bytes).unwrap();
        assert!(dh_str.contains("lodChunkRenderDistanceRadius = 192"));
        assert!(dh_str.contains("verticalQuality = \"MEDIUM\""));
        assert!(dh_str.contains("enableSsao = false"));

        let iris_bytes = fs::read(root.join("config").join("iris.properties")).unwrap();
        assert!(!iris_bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
        let iris_str = String::from_utf8(iris_bytes).unwrap();
        assert!(iris_str.contains("shaderPack=ComplementaryReimagined_r5.10.1.zip"));
        assert!(iris_str.contains("enableShaders=false"));

        let _ = fs::remove_dir_all(&root);
    }
}
