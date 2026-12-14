use crate::mrpack::{download_file, ModrinthIndex};
use crate::profiles::ProfileSettings;
use crate::{CliLauncher, UpdateChannel};
use serde_json::json;
use std::env;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use zip::ZipArchive;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LauncherKind {
    Freesm,
    Prism,
    Modrinth,
    CurseForge,
    TLauncher,
    Legacy,
    Minecraft,
}

impl LauncherKind {
    pub fn display_name(&self) -> &'static str {
        match self {
            LauncherKind::Freesm => "Freesm Launcher",
            LauncherKind::Prism => "Prism Launcher",
            LauncherKind::Modrinth => "Modrinth App",
            LauncherKind::CurseForge => "CurseForge App",
            LauncherKind::TLauncher => "TLauncher",
            LauncherKind::Legacy => "Legacy Launcher",
            LauncherKind::Minecraft => ".minecraft (стандартный)",
        }
    }

    pub fn from_cli(cli: CliLauncher, detected: &[DetectedLauncher]) -> Self {
        match cli {
            CliLauncher::Freesm => LauncherKind::Freesm,
            CliLauncher::Prism => LauncherKind::Prism,
            CliLauncher::Modrinth => LauncherKind::Modrinth,
            CliLauncher::CurseForge => LauncherKind::CurseForge,
            CliLauncher::TLauncher => LauncherKind::TLauncher,
            CliLauncher::Legacy => LauncherKind::Legacy,
            CliLauncher::Minecraft => LauncherKind::Minecraft,
            CliLauncher::Auto => detected
                .iter()
                .find(|d| d.is_installed)
                .map(|d| d.kind)
                .unwrap_or(LauncherKind::Freesm),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DetectedLauncher {
    pub kind: LauncherKind,
    pub data_dir: PathBuf,
    pub is_installed: bool,
}

fn appdata_dir() -> PathBuf {
    env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn local_appdata_dir() -> PathBuf {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(appdata_dir)
}

fn userprofile_dir() -> PathBuf {
    env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn detect_available_launchers() -> Vec<DetectedLauncher> {
    detect_available_launchers_in(
        &appdata_dir(),
        &local_appdata_dir(),
        &userprofile_dir(),
    )
}

pub fn detect_available_launchers_in(
    appdata: &Path,
    local_appdata: &Path,
    userprofile: &Path,
) -> Vec<DetectedLauncher> {
    let freesm_portable = local_appdata.join("FreesmLauncher").join("FreesmLauncher.exe");
    let freesm_appdata = appdata.join("FreesmLauncher");
    let freesm_installed = freesm_appdata.is_dir() || freesm_portable.is_file();

    let modrinth_dir = appdata.join("ModrinthApp");
    let curseforge_dir = userprofile.join("curseforge").join("minecraft");
    let legacy_dir = appdata
        .join(".tlauncher")
        .join("legacy")
        .join("Minecraft")
        .join("game");

    vec![
        DetectedLauncher {
            kind: LauncherKind::Freesm,
            data_dir: if freesm_appdata.is_dir() {
                freesm_appdata
            } else {
                local_appdata.join("FreesmLauncher")
            },
            is_installed: freesm_installed,
        },
        DetectedLauncher {
            kind: LauncherKind::Prism,
            data_dir: appdata.join("PrismLauncher"),
            is_installed: appdata.join("PrismLauncher").is_dir(),
        },
        DetectedLauncher {
            kind: LauncherKind::Modrinth,
            data_dir: modrinth_dir.clone(),
            is_installed: modrinth_dir.is_dir(),
        },
        DetectedLauncher {
            kind: LauncherKind::CurseForge,
            data_dir: curseforge_dir.clone(),
            is_installed: curseforge_dir.is_dir(),
        },
        DetectedLauncher {
            kind: LauncherKind::TLauncher,
            data_dir: appdata.join(".tlauncher"),
            is_installed: appdata.join(".tlauncher").is_dir(),
        },
        DetectedLauncher {
            kind: LauncherKind::Legacy,
            data_dir: legacy_dir.clone(),
            is_installed: legacy_dir.is_dir(),
        },
        DetectedLauncher {
            kind: LauncherKind::Minecraft,
            data_dir: appdata.join(".minecraft"),
            is_installed: appdata.join(".minecraft").is_dir(),
        },
    ]
}

pub fn resolve_mc_dir(kind: LauncherKind, instance_name: &str) -> PathBuf {
    resolve_mc_dir_with_roots(
        kind,
        instance_name,
        &appdata_dir(),
        &local_appdata_dir(),
        &userprofile_dir(),
    )
}

pub fn resolve_mc_dir_in(
    kind: LauncherKind,
    instance_name: &str,
    appdata: &Path,
    userprofile: &Path,
) -> PathBuf {
    resolve_mc_dir_with_roots(kind, instance_name, appdata, appdata, userprofile)
}

fn resolve_prism_family_root(dir_name: &str, appdata: &Path, local_appdata: &Path) -> PathBuf {
    let local_dir = local_appdata.join(dir_name);
    if local_dir.join("UserData").is_dir() {
        return local_dir.join("UserData");
    }
    if local_dir.join("portable.txt").is_file() {
        return local_dir;
    }
    let appdata_dir = appdata.join(dir_name);
    if appdata_dir.is_dir() {
        return appdata_dir;
    }
    if local_dir.join(format!("{dir_name}.exe")).is_file() {
        return local_dir;
    }
    appdata_dir
}

fn resolve_prism_family_instances_dir(data_root: &Path, cfg_name: &str) -> PathBuf {
    let cfg_path = data_root.join(cfg_name);
    if let Ok(content) = fs::read_to_string(&cfg_path) {
        for line in content.lines() {
            let trimmed = line.trim();
            if let Some(raw) = trimmed.strip_prefix("InstanceDir=") {
                let val = raw.trim().trim_matches('"');
                if !val.is_empty() {
                    let p = PathBuf::from(val);
                    return if p.is_absolute() {
                        p
                    } else {
                        data_root.join(p)
                    };
                }
            }
        }
    }
    data_root.join("instances")
}

pub fn resolve_mc_dir_with_roots(
    kind: LauncherKind,
    instance_name: &str,
    appdata: &Path,
    local_appdata: &Path,
    userprofile: &Path,
) -> PathBuf {
    match kind {
        LauncherKind::Freesm => {
            let root = resolve_prism_family_root("FreesmLauncher", appdata, local_appdata);
            resolve_prism_family_instances_dir(&root, "freesmlauncher.cfg")
                .join(instance_name)
                .join("minecraft")
        }
        LauncherKind::Prism => {
            let root = resolve_prism_family_root("PrismLauncher", appdata, local_appdata);
            resolve_prism_family_instances_dir(&root, "prismlauncher.cfg")
                .join(instance_name)
                .join("minecraft")
        }
        LauncherKind::Modrinth => appdata
            .join("ModrinthApp")
            .join("profiles")
            .join(instance_name),
        LauncherKind::CurseForge => userprofile
            .join("curseforge")
            .join("minecraft")
            .join("Instances")
            .join(instance_name),
        LauncherKind::TLauncher | LauncherKind::Minecraft => appdata.join(".minecraft"),
        LauncherKind::Legacy => {
            let leg = appdata
                .join(".tlauncher")
                .join("legacy")
                .join("Minecraft")
                .join("game");
            if leg.is_dir() {
                leg
            } else {
                appdata.join(".minecraft")
            }
        }
    }
}

/// Читает установленную версию сборки из .faloonai-version.
pub fn read_installed_pack_version(kind: LauncherKind, instance_name: &str) -> Option<String> {
    let marker = resolve_mc_dir(kind, instance_name).join(".faloonai-version");
    fs::read_to_string(marker)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Читает и сохраняет канал обновлений (.faloonai-channel).
pub fn read_installed_channel(kind: LauncherKind, instance_name: &str) -> UpdateChannel {
    let marker = resolve_mc_dir(kind, instance_name).join(".faloonai-channel");
    fs::read_to_string(marker)
        .ok()
        .map(|s| UpdateChannel::from_str_lossy(&s))
        .unwrap_or(UpdateChannel::Stable)
}

pub fn write_installed_channel(
    mc_dir: &Path,
    channel: UpdateChannel,
) -> Result<(), String> {
    fs::create_dir_all(mc_dir).map_err(|e| format!("Ошибка создания папки игры: {e}"))?;
    fs::write(mc_dir.join(".faloonai-channel"), channel.as_str().as_bytes())
        .map_err(|e| format!("Ошибка записи .faloonai-channel: {e}"))
}

/// Настраивает инстанс / профиль под конкретный лаунчер.
pub fn configure_launcher_instance(
    kind: LauncherKind,
    instance_name: &str,
    mc_dir: &Path,
    index: &ModrinthIndex,
    settings: &ProfileSettings,
) -> Result<(), String> {
    let mc_ver = index
        .dependencies
        .get("minecraft")
        .cloned()
        .unwrap_or_else(|| "26.3".to_string());
    let fabric_ver = index
        .dependencies
        .get("fabric-loader")
        .cloned()
        .unwrap_or_else(|| "0.20.1".to_string());

    match kind {
        LauncherKind::Freesm | LauncherKind::Prism => {
            write_prism_instance_files(mc_dir, instance_name, &mc_ver, &fabric_ver, settings)
        }
        LauncherKind::CurseForge => {
            write_curseforge_instance_file(mc_dir, instance_name, &mc_ver, &fabric_ver, settings)
        }
        LauncherKind::Modrinth => {
            write_modrinth_profile_hint(mc_dir, instance_name, &mc_ver, &fabric_ver, settings)
        }
        LauncherKind::TLauncher | LauncherKind::Legacy | LauncherKind::Minecraft => {
            write_vanilla_launcher_profile(mc_dir, instance_name, &mc_ver, &fabric_ver, settings)
        }
    }
}

fn write_prism_instance_files(
    mc_dir: &Path,
    instance_name: &str,
    mc_ver: &str,
    fabric_ver: &str,
    settings: &ProfileSettings,
) -> Result<(), String> {
    let inst_dir = mc_dir
        .parent()
        .ok_or_else(|| "Некорректный путь инстанса".to_string())?;
    fs::create_dir_all(inst_dir).map_err(|e| format!("Ошибка создания папки инстанса: {e}"))?;

    let instance_cfg = format!(
        "[General]\n\
        ConfigVersion=1.3\n\
        InstanceType=OneSix\n\
        name={name}\n\
        OverrideMemory=true\n\
        MinMemAlloc={min_mem}\n\
        MaxMemAlloc={max_mem}\n\
        OverrideJavaArgs=true\n\
        JvmArgs=-XX:+UseG1GC -XX:+AlwaysPreTouch\n",
        name = instance_name,
        min_mem = settings.min_mem_mb,
        max_mem = settings.max_mem_mb,
    );
    fs::write(inst_dir.join("instance.cfg"), instance_cfg.as_bytes())
        .map_err(|e| format!("Ошибка записи instance.cfg: {e}"))?;

    let mmc_pack = json!({
        "formatVersion": 1,
        "components": [
            {
                "cachedConflicts": [{ "uid": "org.lwjgl" }],
                "cachedName": "LWJGL 3",
                "cachedVersion": "3.4.3",
                "cachedVolatile": true,
                "dependencyOnly": true,
                "uid": "org.lwjgl3",
                "version": "3.4.3"
            },
            {
                "cachedName": "Minecraft",
                "cachedRequires": [{ "suggests": "3.4.3", "uid": "org.lwjgl3" }],
                "cachedVersion": mc_ver,
                "important": true,
                "uid": "net.minecraft",
                "version": mc_ver
            },
            {
                "cachedName": "Intermediary Mappings",
                "cachedRequires": [{ "equals": mc_ver, "uid": "net.minecraft" }],
                "cachedVersion": mc_ver,
                "cachedVolatile": true,
                "dependencyOnly": true,
                "uid": "net.fabricmc.intermediary",
                "version": mc_ver
            },
            {
                "cachedName": "Fabric Loader",
                "cachedRequires": [{ "uid": "net.fabricmc.intermediary" }],
                "cachedVersion": fabric_ver,
                "uid": "net.fabricmc.fabric-loader",
                "version": fabric_ver
            }
        ]
    });

    let json_text = serde_json::to_string_pretty(&mmc_pack)
        .map_err(|e| format!("Ошибка сериализации mmc-pack.json: {e}"))?;
    fs::write(inst_dir.join("mmc-pack.json"), json_text.as_bytes())
        .map_err(|e| format!("Ошибка записи mmc-pack.json: {e}"))?;

    Ok(())
}

fn deterministic_uuid_v4(seed: &str) -> String {
    use sha2::{Digest, Sha256};
    let hash = Sha256::digest(seed.as_bytes());
    let mut b = [0u8; 16];
    b.copy_from_slice(&hash[..16]);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

fn write_curseforge_instance_file(
    mc_dir: &Path,
    instance_name: &str,
    mc_ver: &str,
    fabric_ver: &str,
    settings: &ProfileSettings,
) -> Result<(), String> {
    fs::create_dir_all(mc_dir).map_err(|e| format!("Ошибка создания папки CurseForge: {e}"))?;
    let instance_file = mc_dir.join("minecraftinstance.json");
    let existing: Option<serde_json::Value> = fs::read_to_string(&instance_file)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok());

    let guid = existing
        .as_ref()
        .and_then(|v| v.get("guid").and_then(|g| g.as_str()))
        .map(str::to_string)
        .unwrap_or_else(|| deterministic_uuid_v4(&format!("faloonai:{instance_name}")));

    let installed_addons = existing
        .as_ref()
        .and_then(|v| v.get("installedAddons").cloned())
        .unwrap_or_else(|| json!([]));

    let cf_json = json!({
        "guid": guid,
        "name": instance_name,
        "gameTypeID": 4323,
        "gameVersion": mc_ver,
        "isValid": true,
        "installPath": mc_dir.to_string_lossy(),
        "baseModLoader": {
            "name": format!("fabric-{fabric_ver}-{mc_ver}"),
            "fabricVersion": fabric_ver,
            "type": 4,
            "minecraftVersion": mc_ver,
            "filename": format!("fabric-loader-{fabric_ver}-{mc_ver}.jar"),
            "installMethod": 0,
            "latest": false,
            "recommended": true,
            "downloadUrl": format!("https://meta.fabricmc.net/v2/versions/loader/{mc_ver}/{fabric_ver}/profile/json")
        },
        "installedAddons": installed_addons,
        "allocatedMemory": settings.max_mem_mb,
        "javaArgsOverride": "-XX:+UseG1GC -XX:+AlwaysPreTouch"
    });
    let text = serde_json::to_string_pretty(&cf_json)
        .map_err(|e| format!("Ошибка сериализации minecraftinstance.json: {e}"))?;
    fs::write(instance_file, text.as_bytes())
        .map_err(|e| format!("Ошибка записи minecraftinstance.json: {e}"))
}

fn write_modrinth_profile_hint(
    mc_dir: &Path,
    instance_name: &str,
    mc_ver: &str,
    fabric_ver: &str,
    settings: &ProfileSettings,
) -> Result<(), String> {
    fs::create_dir_all(mc_dir).map_err(|e| format!("Ошибка создания папки Modrinth: {e}"))?;
    let meta = json!({
        "name": instance_name,
        "game_version": mc_ver,
        "loader": "fabric",
        "loader_version": fabric_ver,
        "memory_mb": settings.max_mem_mb,
        "java_args": ["-XX:+UseG1GC", "-XX:+AlwaysPreTouch"]
    });
    let text = serde_json::to_string_pretty(&meta)
        .map_err(|e| format!("Ошибка сериализации profile.json: {e}"))?;
    fs::write(mc_dir.join("profile.json"), text.as_bytes())
        .map_err(|e| format!("Ошибка записи profile.json: {e}"))
}

fn write_vanilla_launcher_profile(
    mc_dir: &Path,
    instance_name: &str,
    mc_ver: &str,
    fabric_ver: &str,
    settings: &ProfileSettings,
) -> Result<(), String> {
    fs::create_dir_all(mc_dir).map_err(|e| format!("Ошибка создания папки игры: {e}"))?;
    let profiles_path = mc_dir.join("launcher_profiles.json");
    let mut root: serde_json::Value = if profiles_path.is_file() {
        fs::read_to_string(&profiles_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| json!({ "profiles": {} }))
    } else {
        json!({ "profiles": {} })
    };

    if root.get("profiles").and_then(|p| p.as_object()).is_none() {
        root["profiles"] = json!({});
    }

    let java_args = format!(
        "-Xms{}M -Xmx{}M -XX:+UseG1GC -XX:+AlwaysPreTouch",
        settings.min_mem_mb, settings.max_mem_mb
    );
    let version_id = format!("fabric-loader-{fabric_ver}-{mc_ver}");
    root["profiles"]["faloonai-26-3"] = json!({
        "name": instance_name,
        "type": "custom",
        "lastVersionId": version_id,
        "javaArgs": java_args
    });

    let text = serde_json::to_string_pretty(&root)
        .map_err(|e| format!("Ошибка сериализации launcher_profiles.json: {e}"))?;
    fs::write(&profiles_path, text.as_bytes())
        .map_err(|e| format!("Ошибка записи launcher_profiles.json: {e}"))?;

    // Best-effort: скачать JSON профиля Fabric в versions/, чтобы TLauncher / Legacy / Vanilla
    // сразу видели fabric-loader-<fabric>-<mc> без ручного запуска установщика Fabric.
    let _ = ensure_fabric_version_json(mc_dir, mc_ver, fabric_ver);
    Ok(())
}

pub fn write_fabric_version_json(
    mc_dir: &Path,
    mc_ver: &str,
    fabric_ver: &str,
    profile_json: &str,
) -> Result<PathBuf, String> {
    let version_id = format!("fabric-loader-{fabric_ver}-{mc_ver}");
    let ver_dir = mc_dir.join("versions").join(&version_id);
    fs::create_dir_all(&ver_dir).map_err(|e| format!("Ошибка создания папки версии Fabric: {e}"))?;
    let json_path = ver_dir.join(format!("{version_id}.json"));
    fs::write(&json_path, profile_json.as_bytes())
        .map_err(|e| format!("Ошибка записи профиля Fabric JSON: {e}"))?;
    Ok(json_path)
}

fn ensure_fabric_version_json(mc_dir: &Path, mc_ver: &str, fabric_ver: &str) -> Result<PathBuf, String> {
    let version_id = format!("fabric-loader-{fabric_ver}-{mc_ver}");
    let json_path = mc_dir
        .join("versions")
        .join(&version_id)
        .join(format!("{version_id}.json"));
    if json_path.is_file() {
        return Ok(json_path);
    }
    let url = format!(
        "https://meta.fabricmc.net/v2/versions/loader/{mc_ver}/{fabric_ver}/profile/json"
    );
    let resp = ureq::get(&url)
        .set("User-Agent", "FaloonAI-Installer")
        .call()
        .map_err(|e| format!("Не удалось скачать профиль Fabric Meta API: {e}"))?;
    let body = resp
        .into_string()
        .map_err(|e| format!("Ошибка чтения профиля Fabric Meta API: {e}"))?;
    write_fabric_version_json(mc_dir, mc_ver, fabric_ver, &body)
}

/// Автоустановка Freesm Launcher с GitHub Releases:
/// Приоритет: Portable ZIP в %LOCALAPPDATA%\FreesmLauncher (без UAC) -> fallback на Setup.exe /S.
pub fn install_freesm_launcher(cache_dir: &Path, log: &mut dyn FnMut(&str)) -> Result<(), String> {
    log("Поиск последнего релиза Freesm Launcher на GitHub...");
    let resp = ureq::get("https://api.github.com/repos/FreesmTeam/FreesmLauncher/releases/latest")
        .set("User-Agent", "FaloonAI-Installer")
        .call()
        .map_err(|e| format!("Не удалось запросить релиз Freesm Launcher: {e}"))?;

    let val: serde_json::Value = resp
        .into_json()
        .map_err(|e| format!("Ошибка JSON ответа GitHub: {e}"))?;

    let assets = val["assets"]
        .as_array()
        .ok_or_else(|| "В релизе Freesm Launcher нет файлов".to_string())?;

    let portable_url = assets
        .iter()
        .filter_map(|a| a["browser_download_url"].as_str())
        .find(|u| {
            let l = u.to_lowercase();
            l.contains("windows") && l.contains("portable") && l.ends_with(".zip")
        });

    if let Some(zip_url) = portable_url {
        fs::create_dir_all(cache_dir).map_err(|e| format!("Ошибка кэша: {e}"))?;
        let zip_path = cache_dir.join("FreesmLauncher-Portable.zip");
        log(&format!("Скачивание Portable Freesm Launcher: {zip_url}"));
        download_file(zip_url, &zip_path, None)?;

        let install_dir = local_appdata_dir().join("FreesmLauncher");
        fs::create_dir_all(&install_dir)
            .map_err(|e| format!("Ошибка создания папки FreesmLauncher: {e}"))?;

        let file = File::open(&zip_path).map_err(|e| format!("Ошибка открытия ZIP: {e}"))?;
        let mut archive = ZipArchive::new(file).map_err(|e| format!("Некорректный ZIP: {e}"))?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| format!("Ошибка ZIP: {e}"))?;
            if entry.is_dir() {
                continue;
            }
            let out_path = install_dir.join(entry.name());
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("Ошибка папки: {e}"))?;
            }
            let mut out = File::create(&out_path).map_err(|e| format!("Ошибка файла: {e}"))?;
            io::copy(&mut entry, &mut out).map_err(|e| format!("Ошибка распаковки: {e}"))?;
        }

        let exe_path = install_dir.join("FreesmLauncher.exe");
        if !install_dir.join("portable.txt").exists() && !install_dir.join("UserData").is_dir() {
            let _ = fs::write(install_dir.join("portable.txt"), b"");
        }
        if exe_path.is_file() {
            create_desktop_shortcut(&exe_path, "Freesm Launcher");
        }
        log(&format!(
            "Freesm Launcher (Portable) установлен в {}.",
            install_dir.display()
        ));
        return Ok(());
    }

    let setup_url = assets
        .iter()
        .filter_map(|a| a["browser_download_url"].as_str())
        .find(|u| u.to_lowercase().contains("setup") && u.to_lowercase().ends_with(".exe"))
        .ok_or_else(|| "Не найден Windows Portable ZIP или Setup .exe для Freesm Launcher".to_string())?;

    fs::create_dir_all(cache_dir).map_err(|e| format!("Ошибка кэша: {e}"))?;
    let installer_path = cache_dir.join("FreesmLauncher-Setup.exe");
    log(&format!("Скачивание Freesm Launcher Setup: {setup_url}"));
    download_file(setup_url, &installer_path, None)?;

    log("Запуск тихой установки Freesm Launcher...");
    let status = Command::new(&installer_path)
        .arg("/S")
        .status()
        .map_err(|e| format!("Не удалось запустить установщик Freesm: {e}"))?;

    if !status.success() {
        return Err(format!("Установщик Freesm завершился с кодом {status}"));
    }

    log("Freesm Launcher установлен.");
    Ok(())
}

fn create_desktop_shortcut(target_exe: &Path, name: &str) {
    let ps = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $lnk = $ws.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Desktop')) '{name}.lnk')); \
         $lnk.TargetPath = '{}'; \
         $lnk.WorkingDirectory = '{}'; \
         $lnk.Save()",
        target_exe.display(),
        target_exe.parent().unwrap_or(target_exe).display()
    );
    let _ = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
        .status();
}

/// Дополнительное примечание после установки для лаунчеров с собственной БД (например, Modrinth App).
pub fn launcher_post_install_note(
    kind: LauncherKind,
    mc_dir: &Path,
    mrpack_path: Option<&Path>,
) -> Option<String> {
    match kind {
        LauncherKind::Modrinth => {
            let pack_hint = mrpack_path
                .map(|p| format!(" ({})", p.display()))
                .unwrap_or_default();
            Some(format!(
                "Modrinth App хранит список профилей в SQLite-базе app.db. Если '{}' не появился в списке автоматически, нажмите Create Instance -> From File и выберите .mrpack{pack_hint}.",
                mc_dir.display()
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::{get_profile_settings, HardwareProfile};
    use std::collections::HashMap;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp(tag: &str) -> PathBuf {
        let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("faloonai-launcher-{tag}-{ts}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_detects_all_6_launchers() {
        let root = make_temp("detect");
        let appdata = root.join("AppData");
        let local = root.join("LocalAppData");
        let user = root.join("User");

        fs::create_dir_all(appdata.join("FreesmLauncher")).unwrap();
        fs::create_dir_all(appdata.join("PrismLauncher")).unwrap();
        fs::create_dir_all(appdata.join("ModrinthApp")).unwrap();
        fs::create_dir_all(user.join("curseforge").join("minecraft")).unwrap();
        fs::create_dir_all(appdata.join(".tlauncher").join("legacy").join("Minecraft").join("game")).unwrap();

        let detected = detect_available_launchers_in(&appdata, &local, &user);
        let installed_count = detected.iter().filter(|d| d.is_installed).count();
        assert_eq!(installed_count, 6);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_resolve_mc_dir_all_launchers_and_custom_instance_dir() {
        let root = make_temp("resolve");
        let appdata = root.join("AppData");
        let local = root.join("LocalAppData");
        let user = root.join("User");

        // 1. Standard Freesm / Prism / Modrinth / CurseForge / TLauncher / Minecraft
        assert_eq!(
            resolve_mc_dir_with_roots(LauncherKind::Freesm, "FaloonAI 26.3", &appdata, &local, &user),
            appdata.join("FreesmLauncher").join("instances").join("FaloonAI 26.3").join("minecraft")
        );
        assert_eq!(
            resolve_mc_dir_with_roots(LauncherKind::Prism, "FaloonAI 26.3", &appdata, &local, &user),
            appdata.join("PrismLauncher").join("instances").join("FaloonAI 26.3").join("minecraft")
        );
        assert_eq!(
            resolve_mc_dir_with_roots(LauncherKind::Modrinth, "FaloonAI 26.3", &appdata, &local, &user),
            appdata.join("ModrinthApp").join("profiles").join("FaloonAI 26.3")
        );
        assert_eq!(
            resolve_mc_dir_with_roots(LauncherKind::CurseForge, "FaloonAI 26.3", &appdata, &local, &user),
            user.join("curseforge").join("minecraft").join("Instances").join("FaloonAI 26.3")
        );
        assert_eq!(
            resolve_mc_dir_with_roots(LauncherKind::TLauncher, "FaloonAI 26.3", &appdata, &local, &user),
            appdata.join(".minecraft")
        );
        assert_eq!(
            resolve_mc_dir_with_roots(LauncherKind::Minecraft, "FaloonAI 26.3", &appdata, &local, &user),
            appdata.join(".minecraft")
        );

        // 2. Legacy Launcher: fallback to .minecraft when legacy dir absent, else legacy/Minecraft/game
        assert_eq!(
            resolve_mc_dir_with_roots(LauncherKind::Legacy, "FaloonAI 26.3", &appdata, &local, &user),
            appdata.join(".minecraft")
        );
        let legacy_game = appdata.join(".tlauncher").join("legacy").join("Minecraft").join("game");
        fs::create_dir_all(&legacy_game).unwrap();
        assert_eq!(
            resolve_mc_dir_with_roots(LauncherKind::Legacy, "FaloonAI 26.3", &appdata, &local, &user),
            legacy_game
        );

        // 3. Portable FreesmLauncher with portable.txt + custom InstanceDir in freesmlauncher.cfg
        let portable_freesm = local.join("FreesmLauncher");
        fs::create_dir_all(&portable_freesm).unwrap();
        fs::write(portable_freesm.join("portable.txt"), b"").unwrap();
        fs::write(
            portable_freesm.join("freesmlauncher.cfg"),
            b"[General]\nInstanceDir=CustomInstances\n",
        )
        .unwrap();
        assert_eq!(
            resolve_mc_dir_with_roots(LauncherKind::Freesm, "FaloonAI 26.3", &appdata, &local, &user),
            portable_freesm.join("CustomInstances").join("FaloonAI 26.3").join("minecraft")
        );

        // 4. Portable PrismLauncher with UserData
        let prism_userdata = local.join("PrismLauncher").join("UserData");
        fs::create_dir_all(&prism_userdata).unwrap();
        assert_eq!(
            resolve_mc_dir_with_roots(LauncherKind::Prism, "FaloonAI 26.3", &appdata, &local, &user),
            prism_userdata.join("instances").join("FaloonAI 26.3").join("minecraft")
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_configure_all_launchers_schemas() {
        let root = make_temp("cfg");
        let mut deps = HashMap::new();
        deps.insert("minecraft".to_string(), "26.3".to_string());
        deps.insert("fabric-loader".to_string(), "0.20.1".to_string());
        let index = ModrinthIndex {
            name: "FaloonAI".to_string(),
            version_id: "1.1.4".to_string(),
            dependencies: deps,
            files: vec![],
        };
        let settings = get_profile_settings(HardwareProfile::Balanced, 16384);

        // Freesm & Prism
        for (kind, tag) in [(LauncherKind::Freesm, "freesm"), (LauncherKind::Prism, "prism")] {
            let mc_dir = root.join(tag).join("FaloonAI 26.3").join("minecraft");
            configure_launcher_instance(kind, "FaloonAI 26.3", &mc_dir, &index, &settings).unwrap();
            let inst_dir = mc_dir.parent().unwrap();
            let cfg = fs::read_to_string(inst_dir.join("instance.cfg")).unwrap();
            assert!(cfg.contains("ConfigVersion=1.3"));
            assert!(cfg.contains("name=FaloonAI 26.3"));
            assert!(cfg.contains(&format!("MaxMemAlloc={}", settings.max_mem_mb)));
            assert!(cfg.contains("JvmArgs=-XX:+UseG1GC -XX:+AlwaysPreTouch"));

            let mmc: serde_json::Value =
                serde_json::from_str(&fs::read_to_string(inst_dir.join("mmc-pack.json")).unwrap()).unwrap();
            let components = mmc["components"].as_array().unwrap();
            assert_eq!(components.len(), 4);
            assert_eq!(components[0]["uid"], "org.lwjgl3");
            assert_eq!(components[0]["version"], "3.4.3");
            assert_eq!(components[1]["uid"], "net.minecraft");
            assert_eq!(components[1]["version"], "26.3");
            assert_eq!(components[3]["uid"], "net.fabricmc.fabric-loader");
            assert_eq!(components[3]["version"], "0.20.1");
        }

        // CurseForge: validates required fields and GUID preservation
        let cf_mc = root.join("cf").join("FaloonAI 26.3");
        configure_launcher_instance(LauncherKind::CurseForge, "FaloonAI 26.3", &cf_mc, &index, &settings).unwrap();
        let cf_val: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(cf_mc.join("minecraftinstance.json")).unwrap()).unwrap();
        let first_guid = cf_val["guid"].as_str().unwrap().to_string();
        assert_eq!(first_guid.len(), 36);
        assert_eq!(cf_val["gameTypeID"], 4323);
        assert_eq!(cf_val["isValid"], true);
        assert_eq!(cf_val["gameVersion"], "26.3");
        assert_eq!(cf_val["baseModLoader"]["type"], 4);
        assert_eq!(cf_val["baseModLoader"]["fabricVersion"], "0.20.1");
        assert_eq!(cf_val["baseModLoader"]["name"], "fabric-0.20.1-26.3");
        configure_launcher_instance(LauncherKind::CurseForge, "FaloonAI 26.3", &cf_mc, &index, &settings).unwrap();
        let cf_val2: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(cf_mc.join("minecraftinstance.json")).unwrap()).unwrap();
        assert_eq!(cf_val2["guid"].as_str().unwrap(), first_guid);

        // Modrinth: profile.json + post-install note
        let modrinth_mc = root.join("modrinth").join("FaloonAI 26.3");
        configure_launcher_instance(LauncherKind::Modrinth, "FaloonAI 26.3", &modrinth_mc, &index, &settings).unwrap();
        let mr_val: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(modrinth_mc.join("profile.json")).unwrap()).unwrap();
        assert_eq!(mr_val["loader"], "fabric");
        assert_eq!(mr_val["loader_version"], "0.20.1");
        assert_eq!(mr_val["game_version"], "26.3");
        assert!(launcher_post_install_note(LauncherKind::Modrinth, &modrinth_mc, None).is_some());

        // TLauncher, Legacy, Minecraft: preserves existing profiles + writes Fabric version JSON
        for (kind, tag) in [
            (LauncherKind::TLauncher, "tlauncher"),
            (LauncherKind::Legacy, "legacy"),
            (LauncherKind::Minecraft, "vanilla"),
        ] {
            let mc_dir = root.join(tag);
            fs::create_dir_all(&mc_dir).unwrap();
            fs::write(
                mc_dir.join("launcher_profiles.json"),
                r#"{"profiles":{"existing":{"name":"Old"}}}"#,
            )
            .unwrap();
            configure_launcher_instance(kind, "FaloonAI 26.3", &mc_dir, &index, &settings).unwrap();
            let lp: serde_json::Value =
                serde_json::from_str(&fs::read_to_string(mc_dir.join("launcher_profiles.json")).unwrap()).unwrap();
            assert_eq!(lp["profiles"]["existing"]["name"], "Old");
            assert_eq!(
                lp["profiles"]["faloonai-26-3"]["lastVersionId"],
                "fabric-loader-0.20.1-26.3"
            );

            let ver_json = write_fabric_version_json(&mc_dir, "26.3", "0.20.1", "{\"id\":\"fabric-loader-0.20.1-26.3\"}").unwrap();
            assert!(ver_json.is_file());
        }

        let _ = fs::remove_dir_all(&root);
    }
}
