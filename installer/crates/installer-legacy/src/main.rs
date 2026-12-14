mod gui;

use clap::Parser;
use faloonai_core::debugger::{
    create_debug_bundle, default_debug_bundle_path, DebugBundleRequest,
};
use faloonai_core::hardware;
use faloonai_core::launchers::{
    configure_launcher_instance, detect_available_launchers, install_freesm_launcher,
    read_installed_channel, read_installed_pack_version, resolve_mc_dir, write_installed_channel,
    LauncherKind,
};
use faloonai_core::mrpack::{install_mrpack_to_mc_dir, materialize_mrpack, resolve_mrpack_source};
use faloonai_core::profiles::{apply_profile_to_mc_dir, get_profile_settings, resolve_profile};
use faloonai_core::system_opt::{apply_system_optimizations, SystemOptConfig};
use faloonai_core::updater::{check_for_updates, self_update_from_url};
use faloonai_core::{CliLauncher, CliProfile, UpdateChannel, INSTANCE_NAME};
use std::env;
use std::io::{self, Write};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "faloonai-installer-legacy",
    version,
    about = "Установщик и обновлятор FaloonAI Vanilla+ 26.3 (Legacy Windows)"
)]
pub struct CliArgs {
    #[arg(long)]
    pub headless: bool,

    #[arg(long)]
    pub dry_run: bool,

    #[arg(long, value_enum, default_value_t = CliLauncher::Auto)]
    pub launcher: CliLauncher,

    #[arg(long, value_enum, default_value_t = CliProfile::Auto)]
    pub profile: CliProfile,

    #[arg(long, value_enum)]
    pub channel: Option<UpdateChannel>,

    #[arg(long)]
    pub check_update: bool,

    #[arg(long)]
    pub preserve_options: bool,

    #[arg(long)]
    pub no_system_opt: bool,

    #[arg(long)]
    pub debug_bundle: bool,

    #[arg(long)]
    pub debug_out: Option<PathBuf>,
}

fn main() {
    let args = CliArgs::parse();

    if args.headless || args.dry_run || args.check_update || args.debug_bundle {
        if let Err(e) = run_cli(&args) {
            eprintln!("Ошибка: {e}");
            std::process::exit(1);
        }
    } else {
        gui::run_gui();
    }
}

fn run_cli(args: &CliArgs) -> Result<(), String> {
    let hw = hardware::detect_hardware();
    println!(
        "Система: {} | RAM: {} ГБ | CPU: {} ({} ядер) | GPU: {}",
        hw.os_name, hw.ram_gb, hw.cpu_name, hw.cpu_cores, hw.gpu_name
    );

    let profile = profiles_resolve(args.profile, &hw);
    let settings = get_profile_settings(profile, hw.ram_mb);
    println!(
        "Выбранный профиль: {} (RAM: {}–{} МБ)",
        profile.as_str(),
        settings.min_mem_mb,
        settings.max_mem_mb
    );

    let detected = detect_available_launchers();
    let installed: Vec<_> = detected.iter().filter(|d| d.is_installed).collect();

    let kind = if args.launcher == CliLauncher::Auto && installed.len() > 1 && args.headless {
        println!("Найдено несколько лаунчеров:");
        for (i, d) in installed.iter().enumerate() {
            println!("  {}. {}", i + 1, d.kind.display_name());
        }
        print!("Выберите номер [1]: ");
        let _ = io::stdout().flush();
        let mut input = String::new();
        let _ = io::stdin().read_line(&mut input);
        let idx = input.trim().parse::<usize>().unwrap_or(1).saturating_sub(1);
        installed.get(idx).map(|d| d.kind).unwrap_or(installed[0].kind)
    } else {
        LauncherKind::from_cli(args.launcher, &detected)
    };

    let channel = args
        .channel
        .unwrap_or_else(|| read_installed_channel(kind, INSTANCE_NAME));
    let installed_ver = read_installed_pack_version(kind, INSTANCE_NAME);

    if args.debug_bundle {
        let mc_dir = resolve_mc_dir(kind, INSTANCE_NAME);
        let output_path = args
            .debug_out
            .clone()
            .unwrap_or_else(default_debug_bundle_path);
        let logs = vec![format!(
            "CLI debug-bundle: launcher={}, profile={}",
            kind.display_name(),
            profile.as_str()
        )];
        let summary = create_debug_bundle(&DebugBundleRequest {
            installer_version: env!("CARGO_PKG_VERSION"),
            installer_variant: "legacy-cli",
            hw: &hw,
            target_launcher: kind,
            selected_profile: profile,
            update_channel: channel,
            detected_launchers: &detected,
            mc_dir: &mc_dir,
            installer_logs: &logs,
            output_path: &output_path,
        })?;
        println!(
            "Отчёт Debugger создан: {} ({} файлов, {} байт)",
            summary.zip_path.display(),
            summary.included_files.len(),
            summary.bytes_written
        );
        return Ok(());
    }

    if args.check_update {
        let status = check_for_updates(installed_ver.as_deref(), channel)?;
        println!(
            "Канал: {} | Тег: {} | Сборка: {:?} -> обновление: {} | Установщик: {}",
            status.channel.as_str(),
            status.latest_tag,
            installed_ver,
            status.pack_update_available,
            status.installer_update_available
        );
        if status.installer_update_available {
            if let Some(url) = status.installer_download_url {
                println!("Доступно обновление установщика: {url}");
                if args.headless {
                    self_update_from_url(&url)?;
                }
            }
        }
        return Ok(());
    }

    let cache_dir = env::temp_dir().join("faloonai-cache");
    if !args.dry_run && kind == LauncherKind::Freesm && installed.is_empty() {
        install_freesm_launcher(&cache_dir, &mut |msg| println!("{msg}"))?;
    }

    let source = resolve_mrpack_source()?;
    let mrpack_path = materialize_mrpack(&source, &cache_dir, &mut |msg| println!("{msg}"))?;
    let mc_dir = resolve_mc_dir(kind, INSTANCE_NAME);

    let skip_shaders = profile == faloonai_core::profiles::HardwareProfile::Potato;
    let index = install_mrpack_to_mc_dir(
        &mrpack_path,
        &mc_dir,
        args.dry_run,
        skip_shaders,
        &mut |msg| println!("{msg}"),
    )?;

    if !args.dry_run {
        configure_launcher_instance(kind, INSTANCE_NAME, &mc_dir, &index, &settings)?;
        apply_profile_to_mc_dir(&mc_dir, &settings, args.preserve_options)?;
        write_installed_channel(&mc_dir, channel)?;
        if !args.no_system_opt {
            apply_system_optimizations(
                SystemOptConfig::default(),
                hw.is_modern_windows(),
                &mut |msg| println!("{msg}"),
            );
        }
        println!(
            "Готово! Сборка {} v{} установлена в {}.",
            index.name,
            index.version_id,
            mc_dir.display()
        );
    }
    Ok(())
}

fn profiles_resolve(
    req: CliProfile,
    hw: &hardware::HardwareInfo,
) -> faloonai_core::profiles::HardwareProfile {
    resolve_profile(req, hw)
}
