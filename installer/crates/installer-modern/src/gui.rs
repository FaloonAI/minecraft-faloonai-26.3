use eframe::egui::{self, Align, Color32, Layout, Margin, RichText, Rounding, Sense, Stroke, Vec2};
use faloonai_core::debugger::{
    create_debug_bundle, default_debug_bundle_path, open_in_explorer, DebugBundleRequest,
};
use faloonai_core::hardware::{self, HardwareInfo};
use faloonai_core::launchers::{
    configure_launcher_instance, detect_available_launchers, install_freesm_launcher,
    launcher_post_install_note, read_installed_channel, read_installed_pack_version,
    resolve_mc_dir, write_installed_channel, DetectedLauncher, LauncherKind,
};
use faloonai_core::mrpack::{install_mrpack_to_mc_dir, materialize_mrpack, resolve_mrpack_source};
use faloonai_core::profiles::{
    apply_profile_to_mc_dir, get_profile_settings, resolve_profile, HardwareProfile,
};
use faloonai_core::system_opt::{apply_system_optimizations, SystemOptConfig};
use faloonai_core::updater::{check_for_updates, self_update_from_url, UpdateStatus};
use faloonai_core::{CliProfile, UpdateChannel, INSTANCE_NAME};
use std::env;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

#[derive(Clone, Copy)]
struct Palette {
    bg_window: Color32,
    bg_titlebar: Color32,
    bg_row_hover: Color32,
    bg_active_tab: Color32,
    bg_control: Color32,
    border: Color32,
    border_active: Color32,
    text_primary: Color32,
    text_secondary: Color32,
    accent: Color32,
    accent_text: Color32,
    ok_bg: Color32,
    ok_fg: Color32,
    warn_bg: Color32,
    warn_fg: Color32,
    err_bg: Color32,
    err_fg: Color32,
}

impl Palette {
    fn dark() -> Self {
        // Нейтральный тёмный графит в духе rustyfiles (без синего оттенка)
        Self {
            bg_window: Color32::from_rgb(16, 16, 20),
            bg_titlebar: Color32::from_rgb(12, 12, 15),
            bg_row_hover: Color32::from_rgb(26, 26, 32),
            bg_active_tab: Color32::from_rgb(30, 30, 37),
            bg_control: Color32::from_rgb(24, 24, 30),
            border: Color32::from_rgb(38, 38, 46),
            border_active: Color32::from_rgb(66, 66, 80),
            text_primary: Color32::from_rgb(236, 236, 240),
            text_secondary: Color32::from_rgb(148, 148, 160),
            accent: Color32::from_rgb(59, 130, 246),
            accent_text: Color32::WHITE,
            ok_bg: Color32::from_rgb(20, 56, 38),
            ok_fg: Color32::from_rgb(134, 239, 172),
            warn_bg: Color32::from_rgb(62, 44, 16),
            warn_fg: Color32::from_rgb(253, 211, 109),
            err_bg: Color32::from_rgb(72, 24, 30),
            err_fg: Color32::from_rgb(252, 165, 165),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavTab {
    Install,
    Launchers,
    Optimization,
    UpdatesAndLogs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ActionState {
    Idle,
    Running(String),
    Success(String),
    Error(String),
}

enum WorkerMsg {
    Log(String),
    Progress(f32, String),
    Finished(Result<String, String>),
    UpdateChecked(Result<UpdateStatus, String>),
}

struct InstallerApp {
    hw: HardwareInfo,
    detected: Vec<DetectedLauncher>,
    selected_launcher_idx: usize,
    selected_profile: CliProfile,
    channel: UpdateChannel,
    preserve_options: bool,
    sys_opt: SystemOptConfig,
    active_tab: NavTab,
    busy: bool,
    progress: f32,
    action_state: ActionState,
    logs: Vec<String>,
    update_status: Option<UpdateStatus>,
    debug_consent: bool,
    last_debug_zip: Option<String>,
    tx: Sender<WorkerMsg>,
    rx: Receiver<WorkerMsg>,
}

impl InstallerApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_fonts(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx, Palette::dark());

        let hw = hardware::detect_hardware();
        let detected = detect_available_launchers();
        let default_idx = detected.iter().position(|d| d.is_installed).unwrap_or(0);
        let default_kind = detected
            .get(default_idx)
            .map(|d| d.kind)
            .unwrap_or(LauncherKind::Freesm);
        let channel = read_installed_channel(default_kind, INSTANCE_NAME);
        let (tx, rx) = mpsc::channel();

        let installed_count = detected.iter().filter(|d| d.is_installed).count();
        let initial_status = if installed_count == 0 {
            "Лаунчеры не найдены: при установке поставим Freesm Launcher".to_string()
        } else if installed_count > 1 {
            format!("Найдено лаунчеров: {installed_count}. Проверьте выбранный вариант")
        } else {
            format!("Готов к установке в {}", default_kind.display_name())
        };

        let logs = vec![
            format!("Система: {} | {} ГБ ОЗУ | {}", hw.os_name, hw.ram_gb, hw.gpu_name),
            initial_status,
        ];

        Self {
            hw,
            detected,
            selected_launcher_idx: default_idx,
            selected_profile: CliProfile::Auto,
            channel,
            preserve_options: true,
            sys_opt: SystemOptConfig::default(),
            active_tab: NavTab::Install,
            busy: false,
            progress: 0.0,
            action_state: ActionState::Idle,
            logs,
            update_status: None,
            debug_consent: false,
            last_debug_zip: None,
            tx,
            rx,
        }
    }

    fn current_kind(&self) -> LauncherKind {
        self.detected
            .get(self.selected_launcher_idx)
            .map(|d| d.kind)
            .unwrap_or(LauncherKind::Freesm)
    }

    fn start_install(&mut self) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.progress = 0.05;
        self.action_state = ActionState::Running("Подготовка к установке...".to_string());

        let kind = self.current_kind();
        let need_freesm = kind == LauncherKind::Freesm
            && !self
                .detected
                .iter()
                .any(|d| d.kind == LauncherKind::Freesm && d.is_installed);
        let p_sel = self.selected_profile;
        let channel = self.channel;
        let preserve = self.preserve_options;
        let sys_opt = self.sys_opt;
        let hw = self.hw.clone();
        let tx = self.tx.clone();

        thread::spawn(move || {
            let res = (|| -> Result<String, String> {
                let cache_dir = env::temp_dir().join("faloonai-cache");
                if need_freesm {
                    let _ = tx.send(WorkerMsg::Progress(
                        0.12,
                        "Установка Freesm Launcher...".to_string(),
                    ));
                    install_freesm_launcher(&cache_dir, &mut |m| {
                        let _ = tx.send(WorkerMsg::Log(m.to_string()));
                    })?;
                }
                let _ = tx.send(WorkerMsg::Progress(
                    0.28,
                    "Получение архива сборки (.mrpack)...".to_string(),
                ));

                let source = resolve_mrpack_source()?;
                let mrpack_path = materialize_mrpack(&source, &cache_dir, &mut |m| {
                    let _ = tx.send(WorkerMsg::Log(m.to_string()));
                })?;
                let _ = tx.send(WorkerMsg::Progress(
                    0.48,
                    "Распаковка и скачивание модов...".to_string(),
                ));

                let profile = resolve_profile(p_sel, &hw);
                let settings = get_profile_settings(profile, hw.ram_mb);
                let mc_dir = resolve_mc_dir(kind, INSTANCE_NAME);
                let skip_shaders = profile == HardwareProfile::Potato;

                let index = install_mrpack_to_mc_dir(
                    &mrpack_path,
                    &mc_dir,
                    false,
                    skip_shaders,
                    &mut |m| {
                        let _ = tx.send(WorkerMsg::Log(m.to_string()));
                    },
                )?;
                let _ = tx.send(WorkerMsg::Progress(
                    0.82,
                    "Настройка лаунчера и параметров игры...".to_string(),
                ));

                configure_launcher_instance(kind, INSTANCE_NAME, &mc_dir, &index, &settings)?;
                apply_profile_to_mc_dir(&mc_dir, &settings, preserve)?;
                write_installed_channel(&mc_dir, channel)?;

                if let Some(note) = launcher_post_install_note(kind, &mc_dir, Some(&mrpack_path)) {
                    let _ = tx.send(WorkerMsg::Log(note));
                }

                let _ = tx.send(WorkerMsg::Progress(
                    0.94,
                    "Применение системных оптимизаций Windows...".to_string(),
                ));
                apply_system_optimizations(sys_opt, hw.is_modern_windows(), &mut |m| {
                    let _ = tx.send(WorkerMsg::Log(m.to_string()));
                });
                let _ = tx.send(WorkerMsg::Progress(1.0, "Установка завершена".to_string()));

                Ok(format!(
                    "Готово: {} v{} ({}) установлена в {}",
                    index.name,
                    index.version_id,
                    channel.as_str(),
                    mc_dir.display()
                ))
            })();
            let _ = tx.send(WorkerMsg::Finished(res));
        });
    }

    fn start_check_update(&mut self) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.progress = 0.25;
        self.action_state = ActionState::Running("Проверка релизов на GitHub...".to_string());
        let kind = self.current_kind();
        let channel = self.channel;
        let installed = read_installed_pack_version(kind, INSTANCE_NAME);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = check_for_updates(installed.as_deref(), channel);
            let _ = tx.send(WorkerMsg::UpdateChecked(res));
        });
    }
}

impl eframe::App for InstallerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                WorkerMsg::Log(s) => self.logs.push(s),
                WorkerMsg::Progress(p, st) => {
                    self.progress = p;
                    self.action_state = ActionState::Running(st);
                }
                WorkerMsg::Finished(res) => {
                    self.busy = false;
                    match res {
                        Ok(m) => {
                            self.progress = 1.0;
                            self.action_state = ActionState::Success(m.clone());
                            self.logs.push(m);
                            self.detected = detect_available_launchers();
                        }
                        Err(e) => {
                            self.action_state = ActionState::Error(e.clone());
                            self.logs.push(format!("ОШИБКА: {e}"));
                        }
                    }
                }
                WorkerMsg::UpdateChecked(res) => {
                    self.busy = false;
                    self.progress = 0.0;
                    match res {
                        Ok(st) => {
                            let summary = if st.pack_update_available {
                                format!("Доступно обновление сборки: {}", st.latest_tag)
                            } else {
                                format!("Установлена актуальная версия ({})", st.latest_tag)
                            };
                            self.action_state = ActionState::Success(summary.clone());
                            self.logs.push(summary);
                            self.update_status = Some(st);
                        }
                        Err(e) => {
                            let msg = format!("Не удалось проверить обновления: {e}");
                            self.action_state = ActionState::Error(msg.clone());
                            self.logs.push(msg);
                        }
                    }
                }
            }
        }

        if self.busy {
            ctx.request_repaint();
        }

        let pal = Palette::dark();

        // 1. Нижняя строка статуса (как "10 items" в rustyfiles)
        egui::TopBottomPanel::bottom("status_strip")
            .exact_height(28.0)
            .frame(
                egui::Frame::none()
                    .fill(pal.bg_titlebar)
                    .inner_margin(Margin::symmetric(12.0, 5.0))
                    .stroke(Stroke::new(1.0_f32, pal.border)),
            )
            .show(ctx, |ui| {
                let status_text = match &self.action_state {
                    ActionState::Idle => format!(
                        "Готов к установке в {} | v{}",
                        self.current_kind().display_name(),
                        env!("CARGO_PKG_VERSION")
                    ),
                    ActionState::Running(s) => s.clone(),
                    ActionState::Success(s) => s.clone(),
                    ActionState::Error(s) => format!("Ошибка: {s}"),
                };
                let status_color = match &self.action_state {
                    ActionState::Error(_) => pal.err_fg,
                    ActionState::Success(_) => pal.ok_fg,
                    _ => pal.text_secondary,
                };

                ui.horizontal(|ui| {
                    let text_w = if self.busy {
                        (ui.available_width() - 160.0).max(120.0)
                    } else {
                        ui.available_width()
                    };
                    ui.add_sized(
                        [text_w, 18.0],
                        egui::Label::new(RichText::new(status_text).size(11.5).color(status_color))
                            .truncate(),
                    );
                    if self.busy {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_sized(
                                [140.0, 6.0],
                                egui::ProgressBar::new(self.progress).fill(pal.accent),
                            );
                        });
                    }
                });
            });

        // 4. Левая панель навигации (единая плоскость, тонкий правый бордер)
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(188.0)
            .frame(
                egui::Frame::none()
                    .fill(pal.bg_window)
                    .inner_margin(Margin::symmetric(10.0, 12.0))
                    .stroke(Stroke::new(1.0_f32, pal.border)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Навигация")
                        .size(11.0)
                        .color(pal.text_secondary),
                );
                ui.add_space(6.0);

                sidebar_item(ui, pal, &mut self.active_tab, NavTab::Install, "Обзор и установка");
                sidebar_item(ui, pal, &mut self.active_tab, NavTab::Launchers, "Лаунчеры");
                sidebar_item(
                    ui,
                    pal,
                    &mut self.active_tab,
                    NavTab::Optimization,
                    "Оптимизация ПК",
                );
                sidebar_item(
                    ui,
                    pal,
                    &mut self.active_tab,
                    NavTab::UpdatesAndLogs,
                    "Обновления и лог",
                );

                // Нижний блок в правильном порядке сверху вниз (vertical внутри bottom_up)
                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.vertical(|ui| {
                        ui.separator();
                        ui.add_space(6.0);
                        let rec = resolve_profile(CliProfile::Auto, &self.hw);
                        ui.label(
                            RichText::new("Текущий ПК")
                                .size(11.0)
                                .color(pal.text_secondary),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} ГБ ОЗУ, {} яд.",
                                self.hw.ram_gb, self.hw.cpu_cores
                            ))
                            .size(12.0)
                            .color(pal.text_primary),
                        );
                        ui.label(
                            RichText::new(format!("Профиль: {}", rec.as_str()))
                                .size(11.5)
                                .color(pal.text_secondary),
                        );
                    });
                });
            });

        // 5. Основная рабочая область (Command Toolbar + Таблица/список без карточек)
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(pal.bg_window)
                    .inner_margin(Margin::symmetric(16.0, 12.0)),
            )
            .show(ctx, |ui| {
                // Командный тулбар сверху (как "+ New" / действия в rustyfiles)
                ui.horizontal(|ui| {
                    let installed =
                        read_installed_pack_version(self.current_kind(), INSTANCE_NAME).is_some();
                    let primary_label = if self.busy {
                        "Выполняется..."
                    } else if installed {
                        "Обновить сборку"
                    } else {
                        "Установить сборку"
                    };

                    let primary = egui::Button::new(
                        RichText::new(primary_label)
                            .size(12.5)
                            .strong()
                            .color(pal.accent_text),
                    )
                    .fill(if self.busy { pal.bg_control } else { pal.accent })
                    .rounding(Rounding::same(5.0))
                    .min_size(Vec2::new(148.0, 28.0));
                    if ui
                        .add_enabled(!self.busy, primary)
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.start_install();
                    }

                    let check_btn = egui::Button::new(
                        RichText::new("Проверить обновления")
                            .size(12.0)
                            .color(pal.text_primary),
                    )
                    .fill(pal.bg_control)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .rounding(Rounding::same(5.0))
                    .min_size(Vec2::new(148.0, 28.0));
                    if ui
                        .add_enabled(!self.busy, check_btn)
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.start_check_update();
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        channel_pill(ui, pal, &mut self.channel, UpdateChannel::Beta, "Beta");
                        channel_pill(ui, pal, &mut self.channel, UpdateChannel::Stable, "Stable");
                        ui.label(
                            RichText::new("Канал:")
                                .size(12.0)
                                .color(pal.text_secondary),
                        );
                    });
                });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);

                egui::ScrollArea::vertical().show(ui, |ui| match self.active_tab {
                    NavTab::Install => self.ui_install_tab(ui, pal),
                    NavTab::Launchers => self.ui_launchers_tab(ui, pal),
                    NavTab::Optimization => self.ui_optimization_tab(ui, pal),
                    NavTab::UpdatesAndLogs => self.ui_updates_logs_tab(ui, pal),
                });
            });
    }
}

impl InstallerApp {
    fn ui_install_tab(&mut self, ui: &mut egui::Ui, pal: Palette) {
        if let ActionState::Error(err) = &self.action_state {
            banner_box(ui, pal.err_bg, pal.err_fg, err);
            ui.add_space(8.0);
        } else if let Some(st) = &self.update_status {
            if st.pack_update_available || st.installer_update_available {
                let text = format!(
                    "Доступен релиз {} (канал {}). Нажмите «Обновить сборку» в панели сверху.",
                    st.latest_tag,
                    st.channel.as_str()
                );
                banner_box(ui, pal.warn_bg, pal.warn_fg, &text);
                ui.add_space(8.0);
            }
        }

        let kind = self.current_kind();
        let installed_ver = read_installed_pack_version(kind, INSTANCE_NAME);
        let is_found = self
            .detected
            .get(self.selected_launcher_idx)
            .map(|d| d.is_installed)
            .unwrap_or(false);
        let mc_dir = resolve_mc_dir(kind, INSTANCE_NAME);
        let resolved = resolve_profile(self.selected_profile, &self.hw);
        let settings = get_profile_settings(resolved, self.hw.ram_mb);

        // Заголовок таблицы (как Name | Type | Status в rustyfiles)
        egui::Grid::new("overview_table")
            .num_columns(4)
            .spacing([14.0, 8.0])
            .min_col_width(90.0)
            .show(ui, |ui| {
                for h in ["Параметр", "Значение", "Состояние", ""] {
                    ui.label(RichText::new(h).size(11.5).color(pal.text_secondary));
                }
                ui.end_row();

                // Строка 1: Лаунчер
                ui.label(RichText::new("Лаунчер").size(12.5).color(pal.text_primary));
                ui.label(
                    RichText::new(kind.display_name())
                        .size(12.5)
                        .strong()
                        .color(pal.text_primary),
                );
                if is_found {
                    status_tag(ui, "Найден", pal.ok_bg, pal.ok_fg);
                } else if kind == LauncherKind::Freesm {
                    status_tag(ui, "Автоустановка", pal.warn_bg, pal.warn_fg);
                } else {
                    status_tag(ui, "Не найден", pal.warn_bg, pal.warn_fg);
                }
                if ui.small_button("Изменить").clicked() {
                    self.active_tab = NavTab::Launchers;
                }
                ui.end_row();

                // Строка 2: Профиль
                ui.label(RichText::new("Профиль").size(12.5).color(pal.text_primary));
                ui.label(
                    RichText::new(format!(
                        "{} ({}..{} МБ RAM, {} чанков)",
                        resolved.as_str(),
                        settings.min_mem_mb,
                        settings.max_mem_mb,
                        settings.render_distance
                    ))
                    .size(12.5)
                    .color(pal.text_primary),
                );
                status_tag(
                    ui,
                    if resolved == HardwareProfile::Potato {
                        "Без шейдеров"
                    } else {
                        "Шейдеры доступны"
                    },
                    pal.bg_control,
                    pal.text_secondary,
                );
                if ui.small_button("Настроить").clicked() {
                    self.active_tab = NavTab::Optimization;
                }
                ui.end_row();

                // Строка 3: Версия сборки
                ui.label(RichText::new("Сборка").size(12.5).color(pal.text_primary));
                ui.label(
                    RichText::new(
                        installed_ver
                            .as_ref()
                            .map(|v| format!("v{v} ({})", self.channel.as_str()))
                            .unwrap_or_else(|| "Не установлена".to_string()),
                    )
                    .size(12.5)
                    .color(pal.text_primary),
                );
                if installed_ver.is_some() {
                    status_tag(ui, "Установлена", pal.ok_bg, pal.ok_fg);
                } else {
                    status_tag(ui, "Готова к установке", pal.bg_control, pal.text_secondary);
                }
                ui.label("");
                ui.end_row();

                // Строка 4: Папка игры (с переносом/усечением, чтобы не выталкивать столбцы справа)
                ui.label(RichText::new("Каталог").size(12.5).color(pal.text_primary));
                ui.add_sized(
                    [260.0, 18.0],
                    egui::Label::new(
                        RichText::new(mc_dir.display().to_string())
                            .size(11.5)
                            .monospace()
                            .color(pal.text_secondary),
                    )
                    .truncate(),
                );
                ui.label("");
                ui.label("");
                ui.end_row();
            });

        if kind == LauncherKind::Modrinth {
            ui.add_space(10.0);
            banner_box(
                ui,
                pal.warn_bg,
                pal.warn_fg,
                "Modrinth App хранит профили в SQLite-базе app.db. Если профиль не появится сам, импортируйте .mrpack через Create Instance -> From File.",
            );
        }

        ui.add_space(14.0);
        ui.separator();
        ui.add_space(10.0);

        ui.label(
            RichText::new("Быстрые параметры")
                .size(12.0)
                .color(pal.text_secondary),
        );
        ui.add_space(6.0);
        ui.checkbox(
            &mut self.preserve_options,
            "Сохранить текущие настройки игры (options.txt)",
        );
        ui.checkbox(
            &mut self.sys_opt.prefer_discrete_gpu,
            "Назначить дискретную GPU для javaw.exe",
        );
        ui.checkbox(
            &mut self.sys_opt.enable_game_mode,
            "Включить Игровой режим Windows (Game Mode)",
        );
    }

    fn ui_launchers_tab(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let installed_any = self.detected.iter().any(|d| d.is_installed);
        if !installed_any {
            banner_box(
                ui,
                pal.warn_bg,
                pal.warn_fg,
                "Установленные лаунчеры не найдены. Оставьте Freesm Launcher для автоматической установки.",
            );
            ui.add_space(8.0);
        }

        for idx in 0..self.detected.len() {
            let d = &self.detected[idx];
            let selected = self.selected_launcher_idx == idx;
            let fill = if selected {
                pal.bg_active_tab
            } else {
                Color32::TRANSPARENT
            };
            let stroke = if selected {
                Stroke::new(1.0_f32, pal.border_active)
            } else {
                Stroke::NONE
            };

            let resp = egui::Frame::none()
                .fill(fill)
                .stroke(stroke)
                .rounding(Rounding::same(5.0))
                .inner_margin(Margin::symmetric(10.0, 8.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(d.kind.display_name())
                                .size(13.0)
                                .strong()
                                .color(pal.text_primary),
                        );
                        if d.is_installed {
                            status_tag(ui, "Найден", pal.ok_bg, pal.ok_fg);
                        } else if d.kind == LauncherKind::Freesm {
                            status_tag(ui, "Автоустановка", pal.warn_bg, pal.warn_fg);
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if selected {
                                ui.label(
                                    RichText::new("Выбран")
                                        .size(11.5)
                                        .strong()
                                        .color(pal.accent),
                                );
                            }
                            ui.label(
                                RichText::new(d.data_dir.display().to_string())
                                    .size(11.0)
                                    .monospace()
                                    .color(pal.text_secondary),
                            );
                        });
                    });
                })
                .response;

            if resp
                .interact(Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                self.selected_launcher_idx = idx;
                self.channel = read_installed_channel(self.current_kind(), INSTANCE_NAME);
            }
        }
    }

    fn ui_optimization_tab(&mut self, ui: &mut egui::Ui, pal: Palette) {
        ui.label(
            RichText::new("Профиль производительности")
                .size(13.0)
                .strong()
                .color(pal.text_primary),
        );
        ui.add_space(6.0);

        for (prof, title, desc) in [
            (
                CliProfile::Auto,
                "Auto (рекомендуется)",
                "Автоматический подбор по GPU, CPU и объёму ОЗУ.",
            ),
            (
                CliProfile::Potato,
                "Potato",
                "Минимум ОЗУ, низкая дальность прорисовки и отключение тяжёлых модов/шейдеров.",
            ),
            (
                CliProfile::Low,
                "Low",
                "Облегчённые настройки для ноутбуков и встроенной графики.",
            ),
            (
                CliProfile::Balanced,
                "Balanced",
                "Баланс плавности FPS и качества графики.",
            ),
            (
                CliProfile::High,
                "High",
                "Повышенная дальность LOD и полный набор визуальных модов.",
            ),
        ] {
            ui.radio_value(&mut self.selected_profile, prof, title);
            ui.indent(format!("prof_desc_{:?}", prof), |ui| {
                ui.label(RichText::new(desc).size(11.5).color(pal.text_secondary));
            });
            ui.add_space(4.0);
        }

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);

        ui.label(
            RichText::new("Системные параметры Windows")
                .size(13.0)
                .strong()
                .color(pal.text_primary),
        );
        ui.add_space(6.0);
        ui.checkbox(
            &mut self.sys_opt.prefer_discrete_gpu,
            "Назначить дискретную GPU для javaw.exe (High Performance)",
        );
        ui.checkbox(
            &mut self.sys_opt.enable_game_mode,
            "Включить Игровой режим Windows (Game Mode)",
        );
        ui.checkbox(
            &mut self.sys_opt.high_perf_power_plan,
            "Схема питания «Высокая производительность»",
        );
    }

    fn ui_updates_logs_tab(&mut self, ui: &mut egui::Ui, pal: Palette) {
        if let Some(st) = &self.update_status {
            let installed = read_installed_pack_version(self.current_kind(), INSTANCE_NAME);
            ui.label(
                RichText::new(format!(
                    "Последний релиз ({}): {} | Установлена: {}",
                    st.channel.as_str(),
                    st.latest_tag,
                    installed.as_deref().unwrap_or("не установлена")
                ))
                .size(12.5)
                .color(pal.text_primary),
            );
            if st.installer_update_available {
                if let Some(url) = st.installer_download_url.clone() {
                    ui.add_space(6.0);
                    if ui
                        .button(format!("Обновить установщик до {}", st.latest_tag))
                        .clicked()
                    {
                        let _ = self_update_from_url(&url);
                    }
                }
            }
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
        }

        ui.label(
            RichText::new("Журнал операций")
                .size(12.5)
                .strong()
                .color(pal.text_primary),
        );
        ui.add_space(6.0);

        egui::Frame::none()
            .fill(pal.bg_titlebar)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .rounding(Rounding::same(5.0))
            .inner_margin(Margin::same(10.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical()
                    .max_height(280.0)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        if self.logs.is_empty() {
                            ui.label(
                                RichText::new("Записей пока нет.")
                                    .size(11.5)
                                    .color(pal.text_secondary),
                            );
                        } else {
                            for line in &self.logs {
                                ui.label(
                                    RichText::new(line)
                                        .size(11.5)
                                        .monospace()
                                        .color(pal.text_secondary),
                                );
                            }
                        }
                    });
            });

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(8.0);

        ui.label(
            RichText::new("Debugger")
                .size(12.5)
                .strong()
                .color(pal.text_primary),
        );
        ui.add_space(4.0);
        ui.checkbox(
            &mut self.debug_consent,
            "Согласен включить в ZIP характеристики ПК, логи и конфиги Minecraft",
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let can_collect = self.debug_consent && !self.busy;
            if ui
                .add_enabled(can_collect, egui::Button::new("Собрать отчёт (.zip)"))
                .clicked()
            {
                self.collect_debug_bundle();
            }
            if let Some(path) = &self.last_debug_zip {
                ui.label(
                    RichText::new(format!("Сохранено: {path}"))
                        .size(11.5)
                        .color(pal.text_secondary),
                );
            }
        });
    }

    fn collect_debug_bundle(&mut self) {
        let kind = self.current_kind();
        let profile = resolve_profile(self.selected_profile, &self.hw);
        let mc_dir = resolve_mc_dir(kind, INSTANCE_NAME);
        let output_path = default_debug_bundle_path();

        match create_debug_bundle(&DebugBundleRequest {
            installer_version: env!("CARGO_PKG_VERSION"),
            installer_variant: "modern-gui",
            hw: &self.hw,
            target_launcher: kind,
            selected_profile: profile,
            update_channel: self.channel,
            detected_launchers: &self.detected,
            mc_dir: &mc_dir,
            installer_logs: &self.logs,
            output_path: &output_path,
        }) {
            Ok(summary) => {
                let path_str = summary.zip_path.display().to_string();
                self.logs.push(format!(
                    "Debugger: отчёт сохранён в {} ({} файлов, {} байт).",
                    path_str,
                    summary.included_files.len(),
                    summary.bytes_written
                ));
                self.last_debug_zip = Some(path_str);
                open_in_explorer(&summary.zip_path);
            }
            Err(e) => {
                self.logs.push(format!("Debugger: ошибка сбора отчёта: {e}"));
            }
        }
    }
}

fn configure_fonts(ctx: &egui::Context) {
    let font_path = Path::new(r"C:\Windows\Fonts\segoeui.ttf");
    if let Ok(bytes) = std::fs::read(font_path) {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "segoe_ui".to_owned(),
            egui::FontData::from_owned(bytes).into(),
        );
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe_ui".to_owned());
        ctx.set_fonts(fonts);
    }
}

fn apply_theme(ctx: &egui::Context, pal: Palette) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = pal.bg_window;
    visuals.panel_fill = pal.bg_window;
    visuals.extreme_bg_color = pal.bg_titlebar;
    visuals.faint_bg_color = pal.bg_row_hover;
    visuals.widgets.noninteractive.bg_fill = pal.bg_window;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    visuals.widgets.inactive.bg_fill = pal.bg_control;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    visuals.widgets.hovered.bg_fill = pal.bg_row_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.border_active);
    visuals.selection.bg_fill = pal.accent;
    visuals.selection.stroke = Stroke::new(1.0_f32, pal.accent);
    ctx.set_visuals(visuals);
}

fn sidebar_item(
    ui: &mut egui::Ui,
    pal: Palette,
    active: &mut NavTab,
    target: NavTab,
    label: &str,
) {
    let is_active = *active == target;
    let fill = if is_active {
        pal.bg_active_tab
    } else {
        Color32::TRANSPARENT
    };
    let text_color = if is_active {
        pal.text_primary
    } else {
        pal.text_secondary
    };

    let btn = egui::Button::new(RichText::new(label).size(12.5).color(text_color))
        .fill(fill)
        .stroke(if is_active {
            Stroke::new(1.0_f32, pal.border_active)
        } else {
            Stroke::NONE
        })
        .rounding(Rounding::same(5.0))
        .min_size(Vec2::new(166.0, 30.0));

    if ui
        .add(btn)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        *active = target;
    }
    ui.add_space(3.0);
}

fn channel_pill(
    ui: &mut egui::Ui,
    pal: Palette,
    current: &mut UpdateChannel,
    target: UpdateChannel,
    label: &str,
) {
    let selected = *current == target;
    let btn = egui::Button::new(RichText::new(label).size(12.0).color(if selected {
        pal.accent_text
    } else {
        pal.text_secondary
    }))
    .fill(if selected { pal.accent } else { pal.bg_control })
    .stroke(Stroke::new(
        1.0_f32,
        if selected { pal.accent } else { pal.border },
    ))
    .rounding(Rounding::same(4.0))
    .min_size(Vec2::new(56.0, 24.0));

    if ui
        .add(btn)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        *current = target;
    }
}

fn banner_box(ui: &mut egui::Ui, bg: Color32, fg: Color32, text: &str) {
    egui::Frame::none()
        .fill(bg)
        .rounding(Rounding::same(5.0))
        .inner_margin(Margin::symmetric(12.0, 8.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(text).size(12.0).color(fg));
        });
}

fn status_tag(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::none()
        .fill(bg)
        .rounding(Rounding::same(4.0))
        .inner_margin(Margin::symmetric(6.0, 2.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(fg));
        });
}

pub fn run_gui() {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([820.0, 500.0])
            .with_min_inner_size([720.0, 440.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(
        "FaloonAI Vanilla+ 26.3",
        options,
        Box::new(|cc| Ok(Box::new(InstallerApp::new(cc)))),
    ) {
        faloonai_core::show_error_dialog(
            "FaloonAI Vanilla+ 26.3 — Ошибка запуска GUI",
            &format!(
                "Не удалось инициализировать графический интерфейс ({e}).\n\nПопробуйте запустить faloonai-installer-legacy.exe или CLI-режим (--headless)."
            ),
        );
    }
}
