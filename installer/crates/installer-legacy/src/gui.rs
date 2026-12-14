use faloonai_core::debugger::{
    create_debug_bundle, default_debug_bundle_path, open_in_explorer, DebugBundleRequest,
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
use faloonai_core::updater::{check_for_updates, self_update_from_url, UpdateStatus};
use faloonai_core::{CliProfile, UpdateChannel, INSTANCE_NAME};
use native_windows_gui as nwg;
use std::cell::RefCell;
use std::env;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::thread;

enum WorkerEvent {
    Log(String),
    Progress(u32),
    Done(Result<String, String>),
    UpdateCheck(Result<UpdateStatus, String>),
}

pub fn run_gui() {
    nwg::init().expect("Не удалось инициализировать Win32 GUI");
    let _ = nwg::Font::set_global_family("Segoe UI");

    let hw = hardware::detect_hardware();
    let rec_profile = resolve_profile(CliProfile::Auto, &hw);
    let detected = detect_available_launchers();

    let mut window = Default::default();
    let mut lbl_sys = Default::default();
    let mut lbl_launcher = Default::default();
    let mut cmb_launcher = Default::default();
    let mut lbl_profile = Default::default();
    let mut cmb_profile = Default::default();
    let mut lbl_channel = Default::default();
    let mut cmb_channel = Default::default();
    let mut chk_preserve_opts = Default::default();
    let mut chk_sys_opt = Default::default();
    let mut btn_install = Default::default();
    let mut btn_update = Default::default();
    let mut progress = Default::default();
    let mut txt_log = Default::default();
    let mut chk_debug_consent = Default::default();
    let mut btn_debug = Default::default();
    let mut notice = Default::default();

    nwg::Window::builder()
        .size((560, 534))
        .position((250, 160))
        .title(&format!(
            "FaloonAI Vanilla+ 26.3 — Legacy Установщик v{}",
            env!("CARGO_PKG_VERSION")
        ))
        .flags(nwg::WindowFlags::WINDOW | nwg::WindowFlags::VISIBLE | nwg::WindowFlags::MINIMIZE_BOX)
        .build(&mut window)
        .unwrap();

    let installed_count = detected.iter().filter(|d| d.is_installed).count();
    let launcher_hint = if installed_count == 0 {
        "Лаунчеры не найдены — будет установлен Freesm Launcher"
    } else if installed_count > 1 {
        "Найдено несколько лаунчеров — выберите нужный"
    } else {
        "Лаунчер определён автоматически"
    };

    let sys_text = format!(
        "ПК: {} | RAM: {} ГБ | CPU: {} ({} яд.)\r\nGPU: {} | Профиль: {} | {}",
        hw.os_name,
        hw.ram_gb,
        hw.cpu_name,
        hw.cpu_cores,
        hw.gpu_name,
        rec_profile.as_str(),
        launcher_hint
    );

    nwg::Label::builder()
        .text(&sys_text)
        .position((16, 12))
        .size((528, 38))
        .parent(&window)
        .build(&mut lbl_sys)
        .unwrap();

    nwg::Label::builder()
        .text("Целевой лаунчер:")
        .position((16, 62))
        .size((130, 22))
        .parent(&window)
        .build(&mut lbl_launcher)
        .unwrap();

    let launcher_items: Vec<String> = detected
        .iter()
        .map(|d| {
            if d.is_installed {
                format!("{} (найден)", d.kind.display_name())
            } else {
                d.kind.display_name().to_string()
            }
        })
        .collect();
    let default_launcher_idx = detected.iter().position(|d| d.is_installed).unwrap_or(0);

    nwg::ComboBox::builder()
        .collection(launcher_items)
        .selected_index(Some(default_launcher_idx))
        .position((152, 58))
        .size((390, 26))
        .parent(&window)
        .build(&mut cmb_launcher)
        .unwrap();

    nwg::Label::builder()
        .text("Профиль железа:")
        .position((16, 98))
        .size((130, 22))
        .parent(&window)
        .build(&mut lbl_profile)
        .unwrap();

    let profile_items = vec![
        format!("Auto (рекомендуется: {})", rec_profile.as_str()),
        "Potato (очень слабый ПК, без шейдеров и DH)".to_string(),
        "Low (слабый ПК, минимум графики)".to_string(),
        "Balanced (средний ПК, оптимально)".to_string(),
        "High (мощный ПК, высокая дальность)".to_string(),
    ];

    nwg::ComboBox::builder()
        .collection(profile_items)
        .selected_index(Some(0))
        .position((152, 94))
        .size((390, 26))
        .parent(&window)
        .build(&mut cmb_profile)
        .unwrap();

    nwg::Label::builder()
        .text("Канал обновлений:")
        .position((16, 134))
        .size((130, 22))
        .parent(&window)
        .build(&mut lbl_channel)
        .unwrap();

    let default_kind = detected
        .get(default_launcher_idx)
        .map(|d| d.kind)
        .unwrap_or(LauncherKind::Freesm);
    let saved_channel = read_installed_channel(default_kind, INSTANCE_NAME);
    let channel_idx = if saved_channel == UpdateChannel::Beta {
        1
    } else {
        0
    };

    nwg::ComboBox::builder()
        .collection(vec![
            "Stable (основные релизы)".to_string(),
            "Beta (тестовые сборки)".to_string(),
        ])
        .selected_index(Some(channel_idx))
        .position((152, 130))
        .size((390, 26))
        .parent(&window)
        .build(&mut cmb_channel)
        .unwrap();

    nwg::CheckBox::builder()
        .text("Сохранить текущие настройки игры (options.txt)")
        .check_state(nwg::CheckBoxState::Checked)
        .position((16, 168))
        .size((520, 22))
        .parent(&window)
        .build(&mut chk_preserve_opts)
        .unwrap();

    nwg::CheckBox::builder()
        .text("Оптимизировать Windows (GPU для Java, Game Mode, питание)")
        .check_state(nwg::CheckBoxState::Checked)
        .position((16, 194))
        .size((520, 22))
        .parent(&window)
        .build(&mut chk_sys_opt)
        .unwrap();

    nwg::Button::builder()
        .text("Установить / Обновить сборку")
        .position((16, 228))
        .size((260, 34))
        .parent(&window)
        .build(&mut btn_install)
        .unwrap();

    nwg::Button::builder()
        .text("Проверить обновления")
        .position((286, 228))
        .size((256, 34))
        .parent(&window)
        .build(&mut btn_update)
        .unwrap();

    nwg::ProgressBar::builder()
        .position((16, 272))
        .size((526, 18))
        .range(0..100)
        .parent(&window)
        .build(&mut progress)
        .unwrap();

    nwg::TextBox::builder()
        .position((16, 300))
        .size((526, 180))
        .readonly(true)
        .flags(
            nwg::TextBoxFlags::VISIBLE
                | nwg::TextBoxFlags::VSCROLL
                | nwg::TextBoxFlags::AUTOVSCROLL,
        )
        .parent(&window)
        .build(&mut txt_log)
        .unwrap();

    nwg::CheckBox::builder()
        .text("Согласен включить в ZIP характеристики ПК, логи и конфиги")
        .check_state(nwg::CheckBoxState::Unchecked)
        .position((16, 492))
        .size((372, 22))
        .parent(&window)
        .build(&mut chk_debug_consent)
        .unwrap();

    nwg::Button::builder()
        .text("Собрать отчёт (.zip)")
        .position((394, 488))
        .size((148, 28))
        .parent(&window)
        .build(&mut btn_debug)
        .unwrap();

    let events: Arc<Mutex<Vec<WorkerEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let sender = nwg::Notice::builder()
        .parent(&window)
        .build(&mut notice)
        .map(|_| notice.sender())
        .unwrap();

    let hw = Rc::new(hw);
    let detected = Rc::new(detected);
    let window_rc = Rc::new(window);
    let cmb_launcher = Rc::new(cmb_launcher);
    let cmb_profile = Rc::new(cmb_profile);
    let cmb_channel = Rc::new(cmb_channel);
    let chk_preserve_opts = Rc::new(chk_preserve_opts);
    let chk_sys_opt = Rc::new(chk_sys_opt);
    let btn_install = Rc::new(btn_install);
    let btn_update = Rc::new(btn_update);
    let progress = Rc::new(progress);
    let txt_log = Rc::new(txt_log);
    let chk_debug_consent = Rc::new(chk_debug_consent);
    let btn_debug = Rc::new(btn_debug);
    let log_buf = Rc::new(RefCell::new(String::new()));
    let log_lines = Rc::new(RefCell::new(Vec::<String>::new()));

    let append_log = {
        let txt_log = txt_log.clone();
        let log_buf = log_buf.clone();
        let log_lines = log_lines.clone();
        move |line: &str| {
            log_lines.borrow_mut().push(line.to_string());
            let mut buf = log_buf.borrow_mut();
            if !buf.is_empty() {
                buf.push_str("\r\n");
            }
            buf.push_str(line);
            txt_log.set_text(&buf);
        }
    };

    append_log("Готов к установке или обновлению FaloonAI Vanilla+ 26.3.");

    let events_handler = events.clone();
    let btn_install_h = btn_install.clone();
    let btn_update_h = btn_update.clone();
    let btn_debug_h = btn_debug.clone();
    let progress_h = progress.clone();
    let window_h = window_rc.clone();

    let handler = nwg::full_bind_event_handler(&window_rc.handle, move |evt, _evt_data, handle| {
        match evt {
            nwg::Event::OnWindowClose => {
                if handle == window_h.handle {
                    nwg::stop_thread_dispatch();
                }
            }
            nwg::Event::OnButtonClick => {
                if handle == btn_install_h.handle {
                    let l_idx = cmb_launcher.selection().unwrap_or(0);
                    let kind = detected
                        .get(l_idx)
                        .map(|d| d.kind)
                        .unwrap_or(LauncherKind::Freesm);
                    let need_install_freesm = kind == LauncherKind::Freesm
                        && !detected.iter().any(|d| d.kind == LauncherKind::Freesm && d.is_installed);

                    let p_sel = match cmb_profile.selection().unwrap_or(0) {
                        1 => CliProfile::Potato,
                        2 => CliProfile::Low,
                        3 => CliProfile::Balanced,
                        4 => CliProfile::High,
                        _ => CliProfile::Auto,
                    };
                    let channel = if cmb_channel.selection().unwrap_or(0) == 1 {
                        UpdateChannel::Beta
                    } else {
                        UpdateChannel::Stable
                    };
                    let preserve = chk_preserve_opts.check_state() == nwg::CheckBoxState::Checked;
                    let apply_sys = chk_sys_opt.check_state() == nwg::CheckBoxState::Checked;
                    let hw_clone = (*hw).clone();

                    btn_install_h.set_enabled(false);
                    btn_update_h.set_enabled(false);
                    progress_h.set_pos(5);

                    let ev_tx = events_handler.clone();
                    let s_tx = sender;
                    thread::spawn(move || {
                        let push = |ev: WorkerEvent| {
                            ev_tx.lock().unwrap().push(ev);
                            s_tx.notice();
                        };

                        let res = (|| -> Result<String, String> {
                            let cache_dir = env::temp_dir().join("faloonai-cache");
                            if need_install_freesm {
                                install_freesm_launcher(&cache_dir, &mut |m| {
                                    push(WorkerEvent::Log(m.to_string()));
                                })?;
                            }
                            push(WorkerEvent::Progress(20));

                            let source = resolve_mrpack_source()?;
                            let mrpack_path = materialize_mrpack(&source, &cache_dir, &mut |m| {
                                push(WorkerEvent::Log(m.to_string()));
                            })?;
                            push(WorkerEvent::Progress(40));

                            let profile = resolve_profile(p_sel, &hw_clone);
                            let settings = get_profile_settings(profile, hw_clone.ram_mb);
                            let mc_dir = resolve_mc_dir(kind, INSTANCE_NAME);
                            let skip_shaders =
                                profile == faloonai_core::profiles::HardwareProfile::Potato;

                            let index = install_mrpack_to_mc_dir(
                                &mrpack_path,
                                &mc_dir,
                                false,
                                skip_shaders,
                                &mut |m| push(WorkerEvent::Log(m.to_string())),
                            )?;
                            push(WorkerEvent::Progress(80));

                            configure_launcher_instance(
                                kind,
                                INSTANCE_NAME,
                                &mc_dir,
                                &index,
                                &settings,
                            )?;
                            apply_profile_to_mc_dir(&mc_dir, &settings, preserve)?;
                            write_installed_channel(&mc_dir, channel)?;

                            if apply_sys {
                                apply_system_optimizations(
                                    SystemOptConfig::default(),
                                    hw_clone.is_modern_windows(),
                                    &mut |m| push(WorkerEvent::Log(m.to_string())),
                                );
                            }
                            push(WorkerEvent::Progress(100));

                            Ok(format!(
                                "Успешно! {} v{} ({}) установлена в {}",
                                index.name,
                                index.version_id,
                                channel.as_str(),
                                mc_dir.display()
                            ))
                        })();

                        push(WorkerEvent::Done(res));
                    });
                } else if handle == btn_update_h.handle {
                    let l_idx = cmb_launcher.selection().unwrap_or(0);
                    let kind = detected
                        .get(l_idx)
                        .map(|d| d.kind)
                        .unwrap_or(LauncherKind::Freesm);
                    let channel = if cmb_channel.selection().unwrap_or(0) == 1 {
                        UpdateChannel::Beta
                    } else {
                        UpdateChannel::Stable
                    };
                    let installed = read_installed_pack_version(kind, INSTANCE_NAME);

                    btn_update_h.set_enabled(false);
                    let ev_tx = events_handler.clone();
                    let s_tx = sender;
                    thread::spawn(move || {
                        let res = check_for_updates(installed.as_deref(), channel);
                        ev_tx.lock().unwrap().push(WorkerEvent::UpdateCheck(res));
                        s_tx.notice();
                    });
                } else if handle == btn_debug_h.handle {
                    if chk_debug_consent.check_state() != nwg::CheckBoxState::Checked {
                        nwg::modal_info_message(
                            &*window_h,
                            "Требуется согласие",
                            "Отметьте чекбокс согласия слева, чтобы собрать ZIP-отчёт с характеристиками ПК, логами и конфигами.",
                        );
                        return;
                    }
                    let l_idx = cmb_launcher.selection().unwrap_or(0);
                    let kind = detected
                        .get(l_idx)
                        .map(|d| d.kind)
                        .unwrap_or(LauncherKind::Freesm);
                    let p_sel = match cmb_profile.selection().unwrap_or(0) {
                        1 => CliProfile::Potato,
                        2 => CliProfile::Low,
                        3 => CliProfile::Balanced,
                        4 => CliProfile::High,
                        _ => CliProfile::Auto,
                    };
                    let profile = resolve_profile(p_sel, &hw);
                    let channel = if cmb_channel.selection().unwrap_or(0) == 1 {
                        UpdateChannel::Beta
                    } else {
                        UpdateChannel::Stable
                    };
                    let mc_dir = resolve_mc_dir(kind, INSTANCE_NAME);
                    let output_path = default_debug_bundle_path();
                    let logs_snapshot = log_lines.borrow().clone();

                    match create_debug_bundle(&DebugBundleRequest {
                        installer_version: env!("CARGO_PKG_VERSION"),
                        installer_variant: "legacy-gui",
                        hw: &hw,
                        target_launcher: kind,
                        selected_profile: profile,
                        update_channel: channel,
                        detected_launchers: &detected,
                        mc_dir: &mc_dir,
                        installer_logs: &logs_snapshot,
                        output_path: &output_path,
                    }) {
                        Ok(summary) => {
                            let msg = format!(
                                "Debugger: отчёт сохранён в {} ({} файлов, {} байт).",
                                summary.zip_path.display(),
                                summary.included_files.len(),
                                summary.bytes_written
                            );
                            append_log(&msg);
                            open_in_explorer(&summary.zip_path);
                            nwg::modal_info_message(&*window_h, "Debugger", &msg);
                        }
                        Err(e) => {
                            let msg = format!("Debugger: ошибка сбора отчёта: {e}");
                            append_log(&msg);
                            nwg::modal_error_message(&*window_h, "Debugger", &msg);
                        }
                    }
                }
            }
            nwg::Event::OnNotice => {
                if handle == notice.handle {
                    let drained: Vec<WorkerEvent> = {
                        let mut q = events_handler.lock().unwrap();
                        std::mem::take(&mut *q)
                    };
                    for ev in drained {
                        match ev {
                            WorkerEvent::Log(m) => append_log(&m),
                            WorkerEvent::Progress(p) => progress_h.set_pos(p),
                            WorkerEvent::Done(res) => {
                                btn_install_h.set_enabled(true);
                                btn_update_h.set_enabled(true);
                                match res {
                                    Ok(msg) => {
                                        append_log(&msg);
                                        nwg::modal_info_message(&*window_h, "Готово", &msg);
                                    }
                                    Err(err) => {
                                        append_log(&format!("ОШИБКА: {err}"));
                                        nwg::modal_error_message(&*window_h, "Ошибка", &err);
                                    }
                                }
                            }
                            WorkerEvent::UpdateCheck(res) => {
                                btn_update_h.set_enabled(true);
                                match res {
                                    Ok(st) => {
                                        let msg = format!(
                                            "Канал: {} | Актуальный релиз: {} | Обновление сборки: {}",
                                            st.channel.as_str(),
                                            st.latest_tag,
                                            if st.pack_update_available { "доступно" } else { "не требуется" }
                                        );
                                        append_log(&msg);
                                        if st.installer_update_available {
                                            if let Some(url) = st.installer_download_url {
                                                let answer = nwg::modal_message(
                                                    &*window_h,
                                                    &nwg::MessageParams {
                                                        title: "Обновление установщика",
                                                        content: &format!(
                                                            "Доступна новая версия установщика ({}). Обновить сейчас?",
                                                            st.latest_tag
                                                        ),
                                                        buttons: nwg::MessageButtons::YesNo,
                                                        icons: nwg::MessageIcons::Question,
                                                    },
                                                );
                                                if answer == nwg::MessageChoice::Yes {
                                                    let _ = self_update_from_url(&url);
                                                }
                                            }
                                        }
                                    }
                                    Err(e) => append_log(&format!("Ошибка проверки обновлений: {e}")),
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    });

    nwg::dispatch_thread_events();
    nwg::unbind_event_handler(&handler);
}
