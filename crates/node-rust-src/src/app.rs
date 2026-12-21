use crate::config::{
    default_workspace, parse_port, preset_by_key, LogLevel, ServerConfig, ServerStatus,
    SERVER_PRESETS, SERVER_TYPES,
};
use crate::manager::ServerManager;
use crate::{APP_VERSION, EMBEDDED_LOGO_PNG, EMBEDDED_NODELANG_LOGO_PNG};
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Frame, Layout, Margin, RichText, ScrollArea,
    Stroke, TextureHandle, TextureOptions, Vec2, ViewportCommand,
};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

// Classic XAMPP Control Panel v3.3.0 palette
const WIN_BG: Color32 = Color32::from_rgb(0xF0, 0xF0, 0xF0);
const WIN_WHITE: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
const WIN_GROUP_BORDER: Color32 = Color32::from_rgb(0xDC, 0xDC, 0xDC);
const WIN_BTN: Color32 = Color32::from_rgb(0xFB, 0xFB, 0xFB);
const WIN_BTN_HOVER: Color32 = Color32::from_rgb(0xE5, 0xF1, 0xFB);
const WIN_BTN_DISABLED: Color32 = Color32::from_rgb(0xF5, 0xF5, 0xF5);
const WIN_BTN_BORDER: Color32 = Color32::from_rgb(0xAD, 0xAD, 0xAD);
const WIN_BTN_DISABLED_BORDER: Color32 = Color32::from_rgb(0xD4, 0xD4, 0xD4);
const WIN_TEXT: Color32 = Color32::from_rgb(0x11, 0x11, 0x11);
const WIN_TEXT_MUTED: Color32 = Color32::from_rgb(0x66, 0x66, 0x66);
const WIN_DISABLED_FG: Color32 = Color32::from_rgb(0x8C, 0x8C, 0x8C);
const WIN_RUNNING_BG: Color32 = Color32::from_rgb(0xB8, 0xF5, 0xB8);
const WIN_BUSY_BG: Color32 = Color32::from_rgb(0xFF, 0xF4, 0xCC);
const WIN_ERR_BG: Color32 = Color32::from_rgb(0xFA, 0xDB, 0xD8);
const WIN_LOG_BG: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
const WIN_LOG_BORDER: Color32 = Color32::from_rgb(0xA0, 0xA0, 0xA0);
const WIN_LOG_TIME: Color32 = Color32::from_rgb(0x66, 0x66, 0x66);
const WIN_LOG_SRC: Color32 = Color32::from_rgb(0x00, 0x33, 0xCC);
const WIN_LOG_ERR: Color32 = Color32::from_rgb(0xB9, 0x1C, 0x1C);
const WIN_LOG_WARN: Color32 = Color32::from_rgb(0x9A, 0x34, 0x12);

#[derive(Clone)]
struct ServerDialogState {
    editing_id: Option<String>,
    is_default: bool,
    name: String,
    server_type: String,
    host: String,
    port: String,
    workspace: String,
    start_command: String,
    logo_path: String,
    error: Option<String>,
    confirm_delete: bool,
}

impl ServerDialogState {
    fn for_add(manager: &ServerManager) -> Self {
        let preset = preset_by_key("vite");
        Self {
            editing_id: None,
            is_default: false,
            name: preset.name.to_string(),
            server_type: preset.key.to_string(),
            host: preset.host.to_string(),
            port: manager.next_available_port(preset.port).to_string(),
            workspace: default_workspace().to_string_lossy().to_string(),
            start_command: preset.start_command.to_string(),
            logo_path: String::new(),
            error: None,
            confirm_delete: false,
        }
    }

    fn for_edit(cfg: &ServerConfig) -> Self {
        Self {
            editing_id: Some(cfg.id.clone()),
            is_default: cfg.is_default,
            name: cfg.name.clone(),
            server_type: cfg.server_type.clone(),
            host: cfg.host.clone(),
            port: cfg.port.to_string(),
            workspace: cfg.workspace.clone(),
            start_command: cfg.start_command.clone(),
            logo_path: cfg.logo_path.clone(),
            error: None,
            confirm_delete: false,
        }
    }
}

pub struct SrcApp {
    manager: ServerManager,
    busy_ids: Arc<Mutex<HashSet<String>>>,
    stop_poller: Arc<AtomicBool>,
    allow_close: bool,
    show_close_confirm: bool,
    dialog: Option<ServerDialogState>,
    default_logo_tex: Option<TextureHandle>,
    nodelang_logo_tex: Option<TextureHandle>,
    custom_logo_cache: HashMap<String, Option<TextureHandle>>,
    last_log_count: usize,
    last_log_tail: String,
}

impl SrcApp {
    pub fn new(cc: &eframe::CreationContext<'_>, manager: ServerManager) -> Self {
        configure_classic_visuals(&cc.egui_ctx);
        manager.seed_initial_logs();

        let default_logo_tex =
            load_texture_from_bytes(&cc.egui_ctx, "noderust_default_logo", EMBEDDED_LOGO_PNG);
        let nodelang_logo_tex =
            load_texture_from_bytes(&cc.egui_ctx, "nodelang_default_logo", EMBEDDED_NODELANG_LOGO_PNG);
        let busy_ids = Arc::new(Mutex::new(HashSet::new()));
        let stop_poller = Arc::new(AtomicBool::new(false));

        {
            let mgr = manager.clone();
            let busy = Arc::clone(&busy_ids);
            let stop = Arc::clone(&stop_poller);
            let ctx = cc.egui_ctx.clone();
            thread::spawn(move || {
                let mut prev_statuses = mgr.statuses_snapshot();
                let mut prev_log_len = mgr.logs_snapshot().len();
                while !stop.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_millis(2000));
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    if !busy.lock().unwrap().is_empty() {
                        continue;
                    }
                    let next_statuses = mgr.refresh_status(None);
                    let next_log_len = mgr.logs_snapshot().len();
                    if next_statuses != prev_statuses || next_log_len != prev_log_len {
                        prev_statuses = next_statuses;
                        prev_log_len = next_log_len;
                        ctx.request_repaint();
                    }
                }
            });
        }

        Self {
            manager,
            busy_ids,
            stop_poller,
            allow_close: false,
            show_close_confirm: false,
            dialog: None,
            default_logo_tex,
            nodelang_logo_tex,
            custom_logo_cache: HashMap::new(),
            last_log_count: 0,
            last_log_tail: String::new(),
        }
    }

    fn active_workspace(&self) -> Option<String> {
        self.manager
            .servers_snapshot()
            .first()
            .map(|c| c.workspace.clone())
    }

    fn resolve_logo_texture(
        &mut self,
        ctx: &egui::Context,
        cfg: &ServerConfig,
    ) -> Option<TextureHandle> {
        if !cfg.logo_path.is_empty() {
            if !self.custom_logo_cache.contains_key(&cfg.logo_path) {
                let tex = std::fs::read(&cfg.logo_path).ok().and_then(|bytes| {
                    load_texture_from_bytes(ctx, &format!("logo_{}", cfg.logo_path), &bytes)
                });
                self.custom_logo_cache.insert(cfg.logo_path.clone(), tex);
            }
            if let Some(Some(handle)) = self.custom_logo_cache.get(&cfg.logo_path) {
                return Some(handle.clone());
            }
        }
        if cfg.server_type == "noderust" {
            return self.default_logo_tex.clone();
        }
        if cfg.server_type == "nodelang" {
            return self.nodelang_logo_tex.clone();
        }
        None
    }

    fn run_async<F>(&self, ctx: &egui::Context, server_id: Option<String>, task: F)
    where
        F: FnOnce(ServerManager) + Send + 'static,
    {
        {
            let mut busy = self.busy_ids.lock().unwrap();
            if let Some(ref sid) = server_id {
                busy.insert(sid.clone());
            } else {
                for s in self.manager.servers_snapshot() {
                    busy.insert(s.id);
                }
            }
        }
        ctx.request_repaint();

        let mgr = self.manager.clone();
        let busy = Arc::clone(&self.busy_ids);
        let ctx_clone = ctx.clone();
        thread::spawn(move || {
            task(mgr.clone());
            mgr.refresh_status(None);
            {
                let mut b = busy.lock().unwrap();
                if let Some(sid) = server_id {
                    b.remove(&sid);
                } else {
                    b.clear();
                }
            }
            ctx_clone.request_repaint();
        });
    }

    fn request_quit(&mut self, ctx: &egui::Context) {
        if self.manager.managed_running_count() > 0 {
            self.show_close_confirm = true;
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        } else {
            self.allow_close = true;
            self.stop_poller.store(true, Ordering::Relaxed);
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn render_header(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            Frame::new()
                .fill(WIN_WHITE)
                .stroke(Stroke::new(1.0_f32, WIN_GROUP_BORDER))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::same(3))
                .show(ui, |ui| {
                    let size = Vec2::splat(30.0);
                    if let Some(ref tex) = self.default_logo_tex {
                        ui.add(egui::Image::new(tex).fit_to_exact_size(size));
                    } else {
                        ui.allocate_ui_with_layout(
                            size,
                            Layout::centered_and_justified(egui::Direction::TopDown),
                            |ui| {
                                ui.label(RichText::new("NR").strong().size(13.0).color(WIN_TEXT));
                            },
                        );
                    }
                });

            ui.label(
                RichText::new(format!("Node Rust — Server Resource Control v{APP_VERSION}"))
                    .size(17.0)
                    .color(WIN_TEXT),
            );
        });
    }

    fn render_sidebar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.vertical(|ui| {
            ui.set_width(120.0);
            ui.add_space(14.0);
            ui.spacing_mut().item_spacing.y = 5.0;
            let btn_size = Vec2::new(120.0, 26.0);

            if classic_button(ui, "+ Add Server", btn_size, true).clicked() {
                self.dialog = Some(ServerDialogState::for_add(&self.manager));
            }
            if classic_button(ui, "Start All", btn_size, true).clicked() {
                self.run_async(ctx, None, |m| m.start_all());
            }
            if classic_button(ui, "Stop All", btn_size, true).clicked() {
                self.run_async(ctx, None, |m| m.stop_all());
            }
            if classic_button(ui, "Refresh", btn_size, true).clicked() {
                self.run_async(ctx, None, |m| {
                    m.refresh_status(None);
                });
            }
            if classic_button(ui, "Explorer", btn_size, true).clicked() {
                let ws = self.active_workspace();
                self.manager.open_explorer(ws.as_deref());
            }
            if classic_button(ui, "Shell", btn_size, true).clicked() {
                let ws = self.active_workspace();
                self.manager.open_shell(ws.as_deref());
            }
            if classic_button(ui, "Clear Logs", btn_size, true).clicked() {
                self.manager.clear_logs();
            }
            if classic_button(ui, "Quit", btn_size, true).clicked() {
                self.request_quit(ctx);
            }
        });
    }

    fn render_modules_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let servers = self.manager.servers_snapshot();
        let statuses = self.manager.statuses_snapshot();
        let busy_set = self.busy_ids.lock().unwrap().clone();

        Frame::new()
            .fill(WIN_BG)
            .stroke(Stroke::new(1.0_f32, WIN_GROUP_BORDER))
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("Modules").size(12.0).color(WIN_TEXT));
                ui.add_space(2.0);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    header_cell(ui, "Logo", 38.0);
                    header_cell(ui, "Module", 122.0);
                    header_cell(ui, "PID(s)", 62.0);
                    header_cell(ui, "Port(s)", 56.0);
                    ui.label(RichText::new("Actions").strong().size(12.0).color(WIN_TEXT));
                });
                ui.add_space(3.0);

                Frame::new()
                    .fill(WIN_WHITE)
                    .stroke(Stroke::new(1.0_f32, WIN_GROUP_BORDER))
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::same(4))
                    .show(ui, |ui| {
                        let avail_h = (ui.available_height() - 10.0).max(120.0);
                        ui.set_min_height(avail_h);
                        ScrollArea::vertical()
                            .id_salt("modules_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 4.0;
                                for cfg in servers {
                                    let st = statuses.get(&cfg.id).cloned().unwrap_or_default();
                                    let is_busy = busy_set.contains(&cfg.id)
                                        || st.state == "starting"
                                        || st.state == "stopping"
                                        || st.state == "restarting";
                                    self.render_server_row(ui, ctx, &cfg, &st, is_busy);
                                }
                            });
                    });
            });
    }

    fn render_server_row(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        cfg: &ServerConfig,
        st: &ServerStatus,
        is_busy: bool,
    ) {
        let mod_bg = match st.state.as_str() {
            "starting" | "stopping" | "restarting" => WIN_BUSY_BG,
            "error" => WIN_ERR_BG,
            _ if st.running => WIN_RUNNING_BG,
            _ => WIN_WHITE,
        };
        let pid_txt = if st.running {
            st.pid.map(|p| p.to_string()).unwrap_or_default()
        } else {
            String::new()
        };
        let toggle_label = if st.running { "Stop" } else { "Start" };
        let logo_tex = self.resolve_logo_texture(ctx, cfg);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;

            let logo_bg = if (cfg.server_type == "noderust" || cfg.server_type == "nodelang")
                && cfg.logo_path.is_empty()
            {
                WIN_WHITE
            } else {
                WIN_BG
            };
            ui.allocate_ui_with_layout(
                Vec2::new(38.0, 28.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.add_space(5.0);
                    Frame::new()
                        .fill(logo_bg)
                        .stroke(Stroke::new(1.0_f32, WIN_GROUP_BORDER))
                        .corner_radius(CornerRadius::ZERO)
                        .inner_margin(Margin::same(2))
                        .show(ui, |ui| {
                            let sz = Vec2::splat(20.0);
                            if let Some(ref tex) = logo_tex {
                                ui.add(egui::Image::new(tex).fit_to_exact_size(sz));
                            } else {
                                ui.allocate_ui_with_layout(
                                    sz,
                                    Layout::centered_and_justified(egui::Direction::TopDown),
                                    |ui| {
                                        ui.label(
                                            RichText::new(cfg.monogram())
                                                .monospace()
                                                .strong()
                                                .size(10.0)
                                                .color(WIN_TEXT),
                                        );
                                    },
                                );
                            }
                        });
                },
            );

            Frame::new()
                .fill(mod_bg)
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::symmetric(6, 4))
                .show(ui, |ui| {
                    ui.set_width(110.0);
                    ui.with_layout(
                        Layout::centered_and_justified(egui::Direction::LeftToRight),
                        |ui| {
                            ui.label(RichText::new(&cfg.name).size(12.0).color(WIN_TEXT));
                        },
                    );
                });

            ui.allocate_ui_with_layout(
                Vec2::new(62.0, 24.0),
                Layout::centered_and_justified(egui::Direction::LeftToRight),
                |ui| {
                    ui.label(RichText::new(pid_txt).size(12.0).color(WIN_TEXT));
                },
            );

            ui.allocate_ui_with_layout(
                Vec2::new(56.0, 24.0),
                Layout::centered_and_justified(egui::Direction::LeftToRight),
                |ui| {
                    ui.label(RichText::new(cfg.display_port()).size(12.0).color(WIN_TEXT));
                },
            );

            let act_sz = Vec2::new(64.0, 24.0);
            if classic_button(ui, toggle_label, act_sz, !is_busy).clicked() {
                let sid = cfg.id.clone();
                if st.running {
                    self.run_async(ctx, Some(sid.clone()), move |m| {
                        let _ = m.stop_server(&sid, Duration::from_secs(4));
                    });
                } else {
                    self.run_async(ctx, Some(sid.clone()), move |m| {
                        let _ = m.start_server(&sid, Duration::from_secs(8));
                    });
                }
            }
            if classic_button(ui, "Restart", act_sz, st.running && !is_busy).clicked() {
                let sid = cfg.id.clone();
                self.run_async(ctx, Some(sid.clone()), move |m| {
                    let _ = m.restart_server(&sid, Duration::from_secs(8));
                });
            }
            if classic_button(ui, "Admin", act_sz, st.running && !is_busy && cfg.port > 0).clicked()
            {
                if let Err(err) = self.manager.open_admin(&cfg.id) {
                    self.manager.emit_log(LogLevel::Err, err, &cfg.name);
                }
            }
            if classic_button(ui, "Config", act_sz, true).clicked() {
                self.dialog = Some(ServerDialogState::for_edit(cfg));
            }
        });
    }

    fn render_log_panel(&mut self, ui: &mut egui::Ui) {
        let logs = self.manager.logs_snapshot();
        let tail_key = logs
            .last()
            .map(|e| format!("{}{}", e.timestamp, e.message))
            .unwrap_or_default();
        let should_scroll = logs.len() != self.last_log_count || tail_key != self.last_log_tail;
        self.last_log_count = logs.len();
        self.last_log_tail = tail_key;

        Frame::new()
            .fill(WIN_LOG_BG)
            .stroke(Stroke::new(1.0_f32, WIN_LOG_BORDER))
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(Margin::symmetric(6, 4))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("log_scroll")
                    .auto_shrink([false, false])
                    .stick_to_bottom(should_scroll)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for entry in &logs {
                            let msg_color = match entry.level {
                                LogLevel::Err => WIN_LOG_ERR,
                                LogLevel::Warn => WIN_LOG_WARN,
                                LogLevel::Info | LogLevel::Ok => WIN_TEXT,
                            };
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.label(
                                    RichText::new(&entry.timestamp)
                                        .size(11.5)
                                        .color(WIN_LOG_TIME),
                                );
                                ui.label(
                                    RichText::new(format!("[{}]", entry.source))
                                        .size(11.5)
                                        .color(WIN_LOG_SRC),
                                );
                                ui.label(
                                    RichText::new(&entry.message).size(11.5).color(msg_color),
                                );
                            });
                        }
                    });
            });
    }

    fn render_server_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut dlg) = self.dialog.take() else {
            return;
        };
        let mut keep_open = true;
        let is_editing = dlg.editing_id.is_some();
        let title = if is_editing {
            "Module Config"
        } else {
            "Add Server Module"
        };

        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                Frame::new()
                    .fill(WIN_BG)
                    .stroke(Stroke::new(1.0_f32, WIN_BTN_BORDER))
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.set_min_width(490.0);
                Frame::new()
                    .fill(WIN_BG)
                    .stroke(Stroke::new(1.0_f32, WIN_GROUP_BORDER))
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::same(6))
                    .show(ui, |ui| {
                        ui.label(RichText::new("Preset").size(11.0).color(WIN_TEXT_MUTED));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            for p in SERVER_PRESETS {
                                if classic_button(ui, p.label, Vec2::new(76.0, 22.0), true).clicked()
                                {
                                    dlg.server_type = p.key.to_string();
                                    if !is_editing {
                                        dlg.name = p.name.to_string();
                                        dlg.port =
                                            self.manager.next_available_port(p.port).to_string();
                                    }
                                    dlg.start_command = p.start_command.to_string();
                                    dlg.error = None;
                                }
                            }
                        });
                    });
                ui.add_space(8.0);

                egui::Grid::new("server_form_grid")
                    .num_columns(3)
                    .spacing([8.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Name:").color(WIN_TEXT));
                        ui.add(egui::TextEdit::singleline(&mut dlg.name).desired_width(280.0));
                        ui.label("");
                        ui.end_row();

                        ui.label(RichText::new("Type:").color(WIN_TEXT));
                        egui::ComboBox::from_id_salt("srv_type_combo")
                            .selected_text(&dlg.server_type)
                            .width(120.0)
                            .show_ui(ui, |ui| {
                                for t in SERVER_TYPES {
                                    ui.selectable_value(&mut dlg.server_type, (*t).to_string(), *t);
                                }
                            });
                        ui.label("");
                        ui.end_row();

                        ui.label(RichText::new("Host:").color(WIN_TEXT));
                        ui.add(
                            egui::TextEdit::singleline(&mut dlg.host)
                                .font(FontId::monospace(12.0))
                                .desired_width(140.0),
                        );
                        ui.label("");
                        ui.end_row();

                        ui.label(RichText::new("Port (0=none):").color(WIN_TEXT));
                        ui.add(
                            egui::TextEdit::singleline(&mut dlg.port)
                                .font(FontId::monospace(12.0))
                                .desired_width(90.0),
                        );
                        ui.label("");
                        ui.end_row();

                        ui.label(RichText::new("Workspace:").color(WIN_TEXT));
                        ui.add(
                            egui::TextEdit::singleline(&mut dlg.workspace)
                                .font(FontId::monospace(11.5))
                                .desired_width(280.0),
                        );
                        if classic_button(ui, "Browse...", Vec2::new(72.0, 22.0), true).clicked() {
                            let mut fd = rfd::FileDialog::new();
                            if Path::new(&dlg.workspace).is_dir() {
                                fd = fd.set_directory(&dlg.workspace);
                            }
                            if let Some(dir) = fd.pick_folder() {
                                dlg.workspace = dir.to_string_lossy().to_string();
                            }
                        }
                        ui.end_row();

                        ui.label(RichText::new("Start Command:").color(WIN_TEXT));
                        ui.add(
                            egui::TextEdit::singleline(&mut dlg.start_command)
                                .font(FontId::monospace(11.5))
                                .desired_width(280.0),
                        );
                        ui.label("");
                        ui.end_row();

                        ui.label("");
                        ui.label(
                            RichText::new("blank = built-in Node Rust (7070) or NodeLang (6969)")
                                .size(10.0)
                                .color(WIN_TEXT_MUTED),
                        );
                        ui.label("");
                        ui.end_row();

                        ui.label(RichText::new("Custom Logo:").color(WIN_TEXT));
                        ui.add(
                            egui::TextEdit::singleline(&mut dlg.logo_path)
                                .font(FontId::monospace(11.5))
                                .desired_width(280.0),
                        );
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if classic_button(ui, "Browse...", Vec2::new(72.0, 22.0), true).clicked()
                            {
                                if let Some(file) = rfd::FileDialog::new()
                                    .add_filter("Image files", &["png", "gif", "jpg", "jpeg"])
                                    .pick_file()
                                {
                                    dlg.logo_path = file.to_string_lossy().to_string();
                                }
                            }
                            if classic_button(ui, "Clear", Vec2::new(46.0, 22.0), true).clicked() {
                                dlg.logo_path.clear();
                            }
                        });
                        ui.end_row();
                    });

                if let Some(ref err) = dlg.error {
                    ui.add_space(6.0);
                    ui.label(RichText::new(err).color(WIN_LOG_ERR).size(11.5));
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if let Some(ref edit_id) = dlg.editing_id {
                        if !dlg.is_default {
                            if !dlg.confirm_delete {
                                if classic_button(ui, "Delete Server", Vec2::new(98.0, 25.0), true)
                                    .clicked()
                                {
                                    dlg.confirm_delete = true;
                                }
                            } else {
                                ui.label(RichText::new("Sure?").color(WIN_LOG_ERR).size(11.5));
                                if classic_button(ui, "Yes, Delete", Vec2::new(82.0, 25.0), true)
                                    .clicked()
                                {
                                    let sid = edit_id.clone();
                                    self.run_async(ctx, Some(sid.clone()), move |m| {
                                        m.remove_server(&sid);
                                    });
                                    keep_open = false;
                                }
                                if classic_button(ui, "No", Vec2::new(40.0, 25.0), true).clicked() {
                                    dlg.confirm_delete = false;
                                }
                            }
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if classic_button(ui, "Cancel", Vec2::new(78.0, 25.0), true).clicked() {
                            keep_open = false;
                        }
                        let save_label = if is_editing { "Save" } else { "Add Server" };
                        if classic_button(ui, save_label, Vec2::new(92.0, 25.0), true).clicked() {
                            match parse_port(&dlg.port) {
                                Err(e) => dlg.error = Some(e),
                                Ok(port_u16) => {
                                    let res = if let Some(ref edit_id) = dlg.editing_id {
                                        self.manager.update_server(
                                            edit_id,
                                            &dlg.name,
                                            &dlg.host,
                                            port_u16,
                                            &dlg.workspace,
                                            &dlg.server_type,
                                            &dlg.start_command,
                                            &dlg.logo_path,
                                        )
                                    } else {
                                        self.manager.add_server(
                                            &dlg.name,
                                            &dlg.host,
                                            port_u16,
                                            &dlg.workspace,
                                            &dlg.server_type,
                                            &dlg.start_command,
                                            &dlg.logo_path,
                                        )
                                    };
                                    match res {
                                        Ok(_) => {
                                            self.custom_logo_cache.remove(&dlg.logo_path);
                                            keep_open = false;
                                        }
                                        Err(e) => dlg.error = Some(e),
                                    }
                                }
                            }
                        }
                    });
                });
            });

        if keep_open {
            self.dialog = Some(dlg);
        }
    }

    fn render_close_confirm(&mut self, ctx: &egui::Context) {
        if !self.show_close_confirm {
            return;
        }
        let running = self.manager.managed_running_count();
        egui::Window::new("Modules Still Running")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                Frame::new()
                    .fill(WIN_BG)
                    .stroke(Stroke::new(1.0_f32, WIN_BTN_BORDER))
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.set_min_width(340.0);
                ui.label(
                    RichText::new(format!(
                        "{running} managed server(s) are still running.\nWhat would you like to do?"
                    ))
                    .color(WIN_TEXT),
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if classic_button(ui, "Stop All & Quit", Vec2::new(112.0, 26.0), true).clicked()
                    {
                        self.manager.stop_all();
                        self.show_close_confirm = false;
                        self.allow_close = true;
                        self.stop_poller.store(true, Ordering::Relaxed);
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                    if classic_button(ui, "Keep Running & Quit", Vec2::new(136.0, 26.0), true)
                        .clicked()
                    {
                        self.show_close_confirm = false;
                        self.allow_close = true;
                        self.stop_poller.store(true, Ordering::Relaxed);
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                    if classic_button(ui, "Cancel", Vec2::new(72.0, 26.0), true).clicked() {
                        self.show_close_confirm = false;
                    }
                });
            });
    }
}

impl Drop for SrcApp {
    fn drop(&mut self) {
        self.stop_poller.store(true, Ordering::Relaxed);
    }
}

impl eframe::App for SrcApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            if self.manager.managed_running_count() > 0 {
                self.show_close_confirm = true;
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            } else {
                self.allow_close = true;
                self.stop_poller.store(true, Ordering::Relaxed);
            }
        }

        egui::TopBottomPanel::top("src_header")
            .frame(Frame::new().fill(WIN_BG).inner_margin(Margin::symmetric(14, 8)))
            .show_separator_line(false)
            .show(ctx, |ui| {
                self.render_header(ui);
            });

        egui::TopBottomPanel::bottom("src_logs")
            .resizable(false)
            .exact_height(132.0)
            .frame(Frame::new().fill(WIN_BG).inner_margin(Margin::symmetric(12, 10)))
            .show_separator_line(false)
            .show(ctx, |ui| {
                self.render_log_panel(ui);
            });

        egui::SidePanel::right("src_sidebar")
            .resizable(false)
            .exact_width(142.0)
            .frame(Frame::new().fill(WIN_BG).inner_margin(Margin {
                left: 4,
                right: 12,
                top: 0,
                bottom: 0,
            }))
            .show_separator_line(false)
            .show(ctx, |ui| {
                self.render_sidebar(ui, ctx);
            });

        egui::CentralPanel::default()
            .frame(Frame::new().fill(WIN_BG).inner_margin(Margin {
                left: 12,
                right: 6,
                top: 0,
                bottom: 0,
            }))
            .show(ctx, |ui| {
                self.render_modules_panel(ui, ctx);
            });

        self.render_server_dialog(ctx);
        self.render_close_confirm(ctx);
    }
}

fn header_cell(ui: &mut egui::Ui, text: &str, width: f32) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, 20.0),
        Layout::centered_and_justified(egui::Direction::LeftToRight),
        |ui| {
            ui.label(RichText::new(text).strong().size(12.0).color(WIN_TEXT));
        },
    );
}

fn classic_button(ui: &mut egui::Ui, text: &str, size: Vec2, enabled: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        size,
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    if ui.is_rect_visible(rect) {
        let hovered = enabled && response.hovered();
        let bg = if !enabled {
            WIN_BTN_DISABLED
        } else if hovered {
            WIN_BTN_HOVER
        } else {
            WIN_BTN
        };
        let border = if enabled {
            WIN_BTN_BORDER
        } else {
            WIN_BTN_DISABLED_BORDER
        };
        let fg = if enabled { WIN_TEXT } else { WIN_DISABLED_FG };
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::ZERO, bg);
        painter.rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            FontId::proportional(12.0),
            fg,
        );
    }
    response
}

fn configure_classic_visuals(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = WIN_BG;
    visuals.window_fill = WIN_BG;
    visuals.window_corner_radius = CornerRadius::ZERO;
    visuals.widgets.noninteractive.bg_fill = WIN_BG;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, WIN_TEXT);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::ZERO;
    visuals.widgets.inactive.bg_fill = WIN_WHITE;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, WIN_LOG_BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, WIN_TEXT);
    visuals.widgets.inactive.corner_radius = CornerRadius::ZERO;
    visuals.widgets.hovered.bg_fill = WIN_BTN_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, WIN_BTN_BORDER);
    visuals.widgets.hovered.corner_radius = CornerRadius::ZERO;
    visuals.widgets.active.bg_fill = WIN_BTN_HOVER;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, WIN_BTN_BORDER);
    visuals.widgets.active.corner_radius = CornerRadius::ZERO;
    ctx.set_visuals(visuals);
}

fn load_texture_from_bytes(
    ctx: &egui::Context,
    name: &str,
    bytes: &[u8],
) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    Some(ctx.load_texture(name, color_image, TextureOptions::LINEAR))
}
