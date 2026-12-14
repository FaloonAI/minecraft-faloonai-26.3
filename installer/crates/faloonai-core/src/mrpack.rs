use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha512};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use zip::ZipArchive;

pub const MRPACK_FILENAME: &str = "FaloonAI-VanillaPlus-26.3.mrpack";
pub const GITHUB_REPO: &str = "FaloonAI/minecraft-faloonai-26.3";
const MAX_BACKUPS: usize = 3;

#[derive(Debug, Deserialize)]
pub struct ModrinthIndex {
    pub name: String,
    #[serde(rename = "versionId")]
    pub version_id: String,
    pub dependencies: HashMap<String, String>,
    pub files: Vec<ModrinthFile>,
}

#[derive(Debug, Deserialize)]
pub struct ModrinthFile {
    pub path: String,
    pub downloads: Vec<String>,
    pub hashes: ModrinthHashes,
    pub env: Option<ModrinthEnv>,
}

#[derive(Debug, Deserialize)]
pub struct ModrinthHashes {
    pub sha512: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ModrinthEnv {
    pub client: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Default)]
struct ManagedManifest {
    version_id: String,
    managed_files: Vec<String>,
}

pub enum MrpackSource {
    LocalFile(PathBuf),
    Embedded,
    DownloadUrl(String),
}

/// Проверяет, что относительный путь из .mrpack безопасен (без path traversal и абсолютных префиксов).
pub fn sanitize_relative_path(raw: &str) -> Result<PathBuf, String> {
    let normalized = raw.replace('\\', "/");
    let trimmed = normalized.trim_start_matches("./");
    if trimmed.is_empty() || trimmed.starts_with('/') {
        return Err(format!("Небезопасный или пустой путь в архиве: '{raw}'"));
    }

    let mut clean = PathBuf::new();
    for comp in Path::new(trimmed).components() {
        match comp {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("Обнаружен path traversal в пути: '{raw}'"));
            }
        }
    }

    if clean.as_os_str().is_empty() {
        return Err(format!("Пустой путь после нормализации: '{raw}'"));
    }
    Ok(clean)
}

/// Определяет источник .mrpack:
/// 1) рядом с .exe или в dist/, 2) вшитый (если включён feature embedded-mrpack), 3) GitHub Releases.
pub fn resolve_mrpack_source() -> Result<MrpackSource, String> {
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            let beside = exe_dir.join(MRPACK_FILENAME);
            if beside.is_file() {
                return Ok(MrpackSource::LocalFile(beside));
            }
            let dist_path = exe_dir.join("dist").join(MRPACK_FILENAME);
            if dist_path.is_file() {
                return Ok(MrpackSource::LocalFile(dist_path));
            }
        }
    }

    let cwd_dist = Path::new("dist").join(MRPACK_FILENAME);
    if cwd_dist.is_file() {
        return Ok(MrpackSource::LocalFile(cwd_dist));
    }

    #[cfg(feature = "embedded-mrpack")]
    {
        return Ok(MrpackSource::Embedded);
    }

    #[allow(unreachable_code)]
    Ok(MrpackSource::DownloadUrl(format!(
        "https://github.com/{GITHUB_REPO}/releases/latest/download/{MRPACK_FILENAME}"
    )))
}

pub fn materialize_mrpack(
    source: &MrpackSource,
    cache_dir: &Path,
    log: &mut dyn FnMut(&str),
) -> Result<PathBuf, String> {
    match source {
        MrpackSource::LocalFile(p) => {
            log(&format!("Используется локальный .mrpack: {}", p.display()));
            Ok(p.clone())
        }
        MrpackSource::Embedded => {
            fs::create_dir_all(cache_dir).map_err(|e| format!("Ошибка создания кэша: {e}"))?;
            let out = cache_dir.join(MRPACK_FILENAME);
            #[cfg(feature = "embedded-mrpack")]
            {
                let bytes: &[u8] = include_bytes!("../../../dist/FaloonAI-VanillaPlus-26.3.mrpack");
                fs::write(&out, bytes).map_err(|e| format!("Ошибка записи .mrpack: {e}"))?;
                log("Извлечён встроенный .mrpack из установщика.");
            }
            Ok(out)
        }
        MrpackSource::DownloadUrl(url) => {
            fs::create_dir_all(cache_dir).map_err(|e| format!("Ошибка создания кэша: {e}"))?;
            let out = cache_dir.join(MRPACK_FILENAME);
            log(&format!("Скачивание сборки: {url}"));
            download_file(url, &out, None)?;
            Ok(out)
        }
    }
}

pub fn read_index(mrpack_path: &Path) -> Result<ModrinthIndex, String> {
    let file = File::open(mrpack_path).map_err(|e| format!("Не удалось открыть .mrpack: {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("Некорректный ZIP .mrpack: {e}"))?;
    let mut entry = archive
        .by_name("modrinth.index.json")
        .map_err(|e| format!("В .mrpack отсутствует modrinth.index.json: {e}"))?;

    let mut json_str = String::new();
    entry
        .read_to_string(&mut json_str)
        .map_err(|e| format!("Ошибка чтения modrinth.index.json: {e}"))?;

    serde_json::from_str(&json_str).map_err(|e| format!("Ошибка парсинга modrinth.index.json: {e}"))
}

pub fn install_mrpack_to_mc_dir(
    mrpack_path: &Path,
    mc_dir: &Path,
    dry_run: bool,
    skip_shaders: bool,
    log: &mut dyn FnMut(&str),
) -> Result<ModrinthIndex, String> {
    let index = read_index(mrpack_path)?;
    let client_files: Vec<&ModrinthFile> = index
        .files
        .iter()
        .filter(|f| {
            let client_env = f
                .env
                .as_ref()
                .and_then(|e| e.client.as_deref())
                .unwrap_or("required");
            client_env != "unsupported"
        })
        .collect();

    // Валидируем все пути заранее (включая DryRun)
    for mf in &client_files {
        sanitize_relative_path(&mf.path)?;
    }

    if dry_run {
        log(&format!(
            "[DryRun] Архив проверен: {} v{}, файлов клиента: {}",
            index.name,
            index.version_id,
            client_files.len()
        ));
        return Ok(index);
    }

    fs::create_dir_all(mc_dir).map_err(|e| format!("Ошибка создания папки игры: {e}"))?;
    backup_existing_user_data(mc_dir, log)?;

    // 1. Распаковка overrides/ и затем client-overrides/
    extract_overrides_prefix(mrpack_path, mc_dir, "overrides/", skip_shaders)?;
    extract_overrides_prefix(mrpack_path, mc_dir, "client-overrides/", skip_shaders)?;
    log("Распакованы overrides/ и client-overrides/ из .mrpack.");

    // 2. Собираем новый список управляемых файлов и удаляем устаревшие моды прошлой версии
    let mut new_managed: HashSet<String> = HashSet::new();
    for mf in &client_files {
        if skip_shaders && mf.path.starts_with("shaderpacks/") {
            continue;
        }
        let rel = sanitize_relative_path(&mf.path)?;
        new_managed.insert(rel.to_string_lossy().replace('\\', "/"));
    }
    cleanup_removed_managed_files(mc_dir, &new_managed, log);

    // 3. Скачивание файлов из modrinth.index.json с проверкой SHA-512 и fallback-зеркалами
    let total = client_files.len();
    for (idx, mf) in client_files.iter().enumerate() {
        if skip_shaders && mf.path.starts_with("shaderpacks/") {
            continue;
        }
        let rel = sanitize_relative_path(&mf.path)?;
        let target = mc_dir.join(&rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Ошибка создания папки: {e}"))?;
        }

        if let Some(expected_sha) = mf.hashes.sha512.as_deref() {
            if target.is_file() && verify_sha512(&target, expected_sha).unwrap_or(false) {
                continue;
            }
        }

        if mf.downloads.is_empty() {
            return Err(format!("Нет URL загрузки для {}", mf.path));
        }
        log(&format!("[{}/{}] Загрузка {}...", idx + 1, total, mf.path));
        download_with_mirrors(&mf.downloads, &target, mf.hashes.sha512.as_deref())?;
    }

    // 4. Сохраняем манифест управляемых файлов и маркер версии
    save_managed_manifest(mc_dir, &index.version_id, &new_managed)?;
    let marker = mc_dir.join(".faloonai-version");
    let _ = fs::write(&marker, index.version_id.as_bytes());

    Ok(index)
}

fn extract_overrides_prefix(
    mrpack_path: &Path,
    mc_dir: &Path,
    prefix: &str,
    skip_shaders: bool,
) -> Result<(), String> {
    let file = File::open(mrpack_path).map_err(|e| format!("Ошибка открытия .mrpack: {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("Ошибка ZIP: {e}"))?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| format!("Ошибка чтения ZIP: {e}"))?;
        let name = entry.name().to_string();
        if !name.starts_with(prefix) || entry.is_dir() {
            continue;
        }
        let rel_raw = &name[prefix.len()..];
        if rel_raw.is_empty() {
            continue;
        }
        let rel = sanitize_relative_path(rel_raw)?;
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if skip_shaders && rel_str.starts_with("shaderpacks/") {
            continue;
        }

        let target = mc_dir.join(&rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Ошибка создания папки: {e}"))?;
        }
        let mut out = File::create(&target).map_err(|e| format!("Ошибка создания файла: {e}"))?;
        io::copy(&mut entry, &mut out).map_err(|e| format!("Ошибка записи файла: {e}"))?;
    }
    Ok(())
}

fn cleanup_removed_managed_files(
    mc_dir: &Path,
    new_managed: &HashSet<String>,
    log: &mut dyn FnMut(&str),
) {
    let manifest_path = mc_dir.join(".faloonai-managed.json");
    let Ok(raw) = fs::read_to_string(&manifest_path) else {
        return;
    };
    let Ok(prev) = serde_json::from_str::<ManagedManifest>(&raw) else {
        return;
    };

    for old_rel in prev.managed_files {
        if new_managed.contains(&old_rel) {
            continue;
        }
        let Ok(clean_rel) = sanitize_relative_path(&old_rel) else {
            continue;
        };
        let target = mc_dir.join(&clean_rel);
        if target.is_file() {
            if fs::remove_file(&target).is_ok() {
                log(&format!("Удалён устаревший файл сборки: {old_rel}"));
            }
        }
        // Также проверяем .disabled версию (если был отключён на профиле Potato)
        let disabled = PathBuf::from(format!("{}.disabled", target.display()));
        if disabled.is_file() {
            let _ = fs::remove_file(&disabled);
        }
    }
}

fn save_managed_manifest(
    mc_dir: &Path,
    version_id: &str,
    managed: &HashSet<String>,
) -> Result<(), String> {
    let mut files: Vec<String> = managed.iter().cloned().collect();
    files.sort();
    let manifest = ManagedManifest {
        version_id: version_id.to_string(),
        managed_files: files,
    };
    let json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("Ошибка сериализации .faloonai-managed.json: {e}"))?;
    fs::write(mc_dir.join(".faloonai-managed.json"), json.as_bytes())
        .map_err(|e| format!("Ошибка записи .faloonai-managed.json: {e}"))?;
    Ok(())
}

/// Создаёт резервную копию критичных пользовательских данных и ротирует до MAX_BACKUPS копий.
pub fn backup_existing_user_data(mc_dir: &Path, log: &mut dyn FnMut(&str)) -> Result<(), String> {
    let items_to_backup = [
        "options.txt",
        "servers.dat",
        "config",
    ];
    let has_any = items_to_backup.iter().any(|p| mc_dir.join(p).exists());
    if !has_any {
        return Ok(());
    }

    let backups_dir = mc_dir.join(".faloonai").join("backups");
    fs::create_dir_all(&backups_dir).map_err(|e| format!("Ошибка создания каталога бэкапов: {e}"))?;

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let backup_root = backups_dir.join(format!("backup-{ts}"));
    fs::create_dir_all(&backup_root).map_err(|e| format!("Ошибка создания бэкапа: {e}"))?;

    for item in items_to_backup {
        let src = mc_dir.join(item);
        let dst = backup_root.join(item);
        if src.is_file() {
            let _ = fs::copy(&src, &dst);
        } else if src.is_dir() {
            let _ = copy_dir_recursive(&src, &dst);
        }
    }

    // Ротация: оставляем последние MAX_BACKUPS
    if let Ok(entries) = fs::read_dir(&backups_dir) {
        let mut dirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        while dirs.len() > MAX_BACKUPS {
            let oldest = dirs.remove(0);
            let _ = fs::remove_dir_all(oldest);
        }
    }

    log(&format!("Создан бэкап настроек: {}", backup_root.display()));
    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let dst_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &dst_path)?;
        } else if ty.is_file() {
            fs::copy(entry.path(), dst_path)?;
        }
    }
    Ok(())
}

fn download_with_mirrors(
    urls: &[String],
    dest: &Path,
    expected_sha512: Option<&str>,
) -> Result<(), String> {
    let mut last_err = String::from("Нет доступных URL");
    for url in urls {
        for attempt in 1..=3 {
            match download_file(url, dest, expected_sha512) {
                Ok(()) => return Ok(()),
                Err(e) => {
                    last_err = format!("{url} (попытка {attempt}/3): {e}");
                    if attempt < 3 {
                        std::thread::sleep(Duration::from_millis(400 * attempt as u64));
                    }
                }
            }
        }
    }
    Err(format!("Не удалось скачать файл: {last_err}"))
}

pub fn download_file(url: &str, dest: &Path, expected_sha512: Option<&str>) -> Result<(), String> {
    let resp = ureq::get(url)
        .set("User-Agent", "FaloonAI-Installer")
        .call()
        .map_err(|e| format!("Ошибка загрузки {url}: {e}"))?;

    let mut reader = resp.into_reader();
    let tmp = dest.with_extension("part");
    {
        let mut out = File::create(&tmp).map_err(|e| format!("Ошибка создания файла: {e}"))?;
        io::copy(&mut reader, &mut out).map_err(|e| format!("Ошибка записи файла: {e}"))?;
        out.flush().map_err(|e| format!("Ошибка flush: {e}"))?;
    }

    if let Some(expected) = expected_sha512 {
        if !verify_sha512(&tmp, expected)? {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Не совпал SHA-512 для {}", dest.display()));
        }
    }

    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&tmp, dest).map_err(|e| format!("Ошибка перемещения файла: {e}"))?;
    Ok(())
}

pub fn verify_sha512(path: &Path, expected_hex: &str) -> Result<bool, String> {
    let mut file = File::open(path).map_err(|e| format!("Ошибка открытия файла: {e}"))?;
    let mut hasher = Sha512::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("Ошибка чтения файла: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let actual = format!("{:x}", hasher.finalize());
    Ok(actual.eq_ignore_ascii_case(expected_hex))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    fn make_temp_dir(name: &str) -> PathBuf {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("faloonai-test-{name}-{ts}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn build_test_mrpack(path: &Path, version_id: &str, files_json: &str) {
        let f = File::create(path).unwrap();
        let mut zip = ZipWriter::new(f);
        let opts = SimpleFileOptions::default();

        let index_json = format!(
            r#"{{
                "formatVersion": 1,
                "game": "minecraft",
                "name": "Test Pack",
                "versionId": "{version_id}",
                "dependencies": {{ "minecraft": "26.3", "fabric-loader": "0.20.1" }},
                "files": {files_json}
            }}"#
        );
        zip.start_file("modrinth.index.json", opts).unwrap();
        zip.write_all(index_json.as_bytes()).unwrap();

        zip.start_file("overrides/options.txt", opts).unwrap();
        zip.write_all(b"renderDistance:8\n").unwrap();

        zip.start_file("client-overrides/config/test.txt", opts).unwrap();
        zip.write_all(b"client=true\n").unwrap();

        zip.finish().unwrap();
    }

    #[test]
    fn test_sanitize_relative_path_rejects_traversal() {
        assert!(sanitize_relative_path("../evil.jar").is_err());
        assert!(sanitize_relative_path("mods/../../evil.jar").is_err());
        assert!(sanitize_relative_path("/etc/passwd").is_err());
        assert!(sanitize_relative_path("C:\\Windows\\system32").is_err());
        assert_eq!(
            sanitize_relative_path("mods/sodium.jar").unwrap(),
            PathBuf::from("mods").join("sodium.jar")
        );
    }

    #[test]
    fn test_mrpack_extracts_overrides_and_cleans_removed_mods() {
        let root = make_temp_dir("mrpack");
        let mc_dir = root.join("mc");
        fs::create_dir_all(mc_dir.join("mods")).unwrap();
        fs::create_dir_all(mc_dir.join("saves").join("world1")).unwrap();
        fs::write(mc_dir.join("saves").join("world1").join("level.dat"), b"save").unwrap();

        // Создаём "старый" мод, который был управляем версией 1.0.0
        let old_mod = mc_dir.join("mods").join("old-mod.jar");
        fs::write(&old_mod, b"old-jar-bytes").unwrap();
        let mut prev_set = HashSet::new();
        prev_set.insert("mods/old-mod.jar".to_string());
        save_managed_manifest(&mc_dir, "1.0.0", &prev_set).unwrap();

        // Новая версия 1.1.0 без old-mod.jar
        let mrpack = root.join("pack.mrpack");
        build_test_mrpack(&mrpack, "1.1.0", "[]");

        let mut logs = Vec::new();
        let idx = install_mrpack_to_mc_dir(&mrpack, &mc_dir, false, false, &mut |m| {
            logs.push(m.to_string());
        })
        .unwrap();

        assert_eq!(idx.version_id, "1.1.0");
        assert!(!old_mod.exists(), "Устаревший мод должен быть удалён");
        assert!(mc_dir.join("saves").join("world1").join("level.dat").is_file(), "Миры должны сохраниться");
        assert!(mc_dir.join("config").join("test.txt").is_file(), "client-overrides должен распаковаться");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_backup_rotation_keeps_max_3() {
        let root = make_temp_dir("backup");
        fs::write(root.join("options.txt"), b"renderDistance:8\n").unwrap();

        for _ in 0..5 {
            std::thread::sleep(Duration::from_millis(5));
            backup_existing_user_data(&root, &mut |_| {}).unwrap();
        }

        let count = fs::read_dir(root.join(".faloonai").join("backups"))
            .unwrap()
            .count();
        assert_eq!(count, MAX_BACKUPS);

        let _ = fs::remove_dir_all(&root);
    }
}
