use crate::cache::icons::IconCache;
use crate::cache::storage::{load_config, save_config};
use crate::indexer::build_available_index;
use crate::model::{ActiveView, AppEntry, RunningEntry, UserConfig, VirtualDesktopInfo};
use crate::ui::card::{card_frame, paint_badge, paint_icon, CARD_HEIGHT};
use crate::ui::power_modal::PowerModalState;
use crate::windows_os::power::has_pending_windows_update;
use crate::windows_os::tasks::{close_window, enumerate_running_windows, focus_window};
use crate::windows_os::virtual_desktop::{assign_window_desktops, enumerate_virtual_desktops};
use egui::{Color32, Key, RichText, ScrollArea, TextEdit};
use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;

pub struct SwivlApp {
    view: ActiveView,
    query: String,
    selected_idx: usize,
    config: UserConfig,
    available: Vec<AppEntry>,
    filtered_available: Vec<usize>,
    running: Vec<RunningEntry>,
    filtered_running: Vec<usize>,
    desktops: Vec<VirtualDesktopInfo>,
    icons: IconCache,
    power_modal: PowerModalState,
    index_rx: Option<Receiver<Vec<AppEntry>>>,
    matcher: SkimMatcherV2,
    alias_editor: Option<(String, String)>,   // (app_id, input)
    rename_editor: Option<(String, String)>,  // (exe_or_hwnd_key, input)
    about_open: bool,
    about_icon: Option<egui::TextureHandle>,
}

impl SwivlApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let config = load_config();
        let cfg_clone = config.clone();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let items = build_available_index(&cfg_clone);
            let _ = tx.send(items);
        });

        let mut app = Self {
            view: ActiveView::Available,
            query: String::new(),
            selected_idx: 0,
            config,
            available: Vec::new(),
            filtered_available: Vec::new(),
            running: Vec::new(),
            filtered_running: Vec::new(),
            desktops: Vec::new(),
            icons: IconCache::new(),
            power_modal: PowerModalState::new(has_pending_windows_update()),
            index_rx: Some(rx),
            matcher: SkimMatcherV2::default(),
            alias_editor: None,
            rename_editor: None,
            about_open: false,
            about_icon: None,
        };
        app.refresh_running();
        app
    }

    fn refresh_running(&mut self) {
        let mut windows = enumerate_running_windows();
        let mut desktops = enumerate_virtual_desktops();
        assign_window_desktops(&mut windows, &mut desktops);
        for w in &mut windows {
            let key = format!("hwnd:{}", w.hwnd);
            if let Some(name) = self.config.window_names.get(&key) {
                w.custom_name = Some(name.clone());
            }
        }
        self.running = windows;
        self.desktops = desktops;
        self.refilter();
    }

    fn refilter(&mut self) {
        let q = self.query.trim();
        if q.is_empty() {
            self.filtered_available = (0..self.available.len()).collect();
            self.filtered_running = (0..self.running.len()).collect();
        } else {
            self.filtered_available = self
                .available
                .iter()
                .enumerate()
                .filter(|(_, item)| {
                    self.matcher.fuzzy_match(&item.name, q).is_some()
                        || item
                            .aliases
                            .iter()
                            .any(|a| self.matcher.fuzzy_match(a, q).is_some())
                })
                .map(|(i, _)| i)
                .collect();

            self.filtered_running = self
                .running
                .iter()
                .enumerate()
                .filter(|(_, item)| {
                    let display = item.custom_name.as_deref().unwrap_or(&item.title);
                    self.matcher.fuzzy_match(display, q).is_some()
                        || self.matcher.fuzzy_match(&item.exe_name, q).is_some()
                })
                .map(|(i, _)| i)
                .collect();
        }
        self.selected_idx = 0;
    }

    fn launch_selected_available(&self) {
        let Some(&idx) = self.filtered_available.get(self.selected_idx) else {
            return;
        };
        let Some(item) = self.available.get(idx) else {
            return;
        };
        let path_str = item.path.to_string_lossy().to_string();
        if path_str.starts_with("ms-settings:") {
            let _ = Command::new("cmd").args(["/C", "start", &path_str]).spawn();
            return;
        }
        let mut cmd = Command::new("cmd");
        cmd.arg("/C").arg("start").arg("").arg(&item.path);
        if let Some(args) = &item.args {
            cmd.arg(args);
        }
        if let Some(dir) = &item.working_dir {
            cmd.current_dir(dir);
        }
        let _ = cmd.spawn();
    }

    fn toggle_pin(&mut self, id: &str) {
        if let Some(pos) = self.config.pinned.iter().position(|p| p == id) {
            self.config.pinned.remove(pos);
        } else {
            self.config.pinned.push(id.to_string());
        }
        for item in &mut self.available {
            if item.id == id {
                item.pinned = self.config.pinned.contains(&item.id);
            }
        }
        self.available.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        save_config(&self.config);
        self.refilter();
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(Key::F12)) {
            self.power_modal.toggle();
        }
        if self.power_modal.open {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.power_modal.open = false;
            }
            return;
        }

        if ctx.input(|i| i.key_pressed(Key::Tab)) {
            self.view = match self.view {
                ActiveView::Available => {
                    self.refresh_running();
                    ActiveView::Running
                }
                ActiveView::Running => ActiveView::Available,
            };
            self.selected_idx = 0;
        }

        let len = match self.view {
            ActiveView::Available => self.filtered_available.len(),
            ActiveView::Running => self.filtered_running.len(),
        };

        if len > 0 {
            if ctx.input(|i| i.key_pressed(Key::ArrowDown)) {
                self.selected_idx = (self.selected_idx + 1).min(len - 1);
            }
            if ctx.input(|i| i.key_pressed(Key::ArrowUp)) {
                self.selected_idx = self.selected_idx.saturating_sub(1);
            }
            if ctx.input(|i| i.key_pressed(Key::PageDown)) {
                self.selected_idx = (self.selected_idx + 6).min(len - 1);
            }
            if ctx.input(|i| i.key_pressed(Key::PageUp)) {
                self.selected_idx = self.selected_idx.saturating_sub(6);
            }
            if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::Home)) {
                self.selected_idx = 0;
            }
            if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::End)) {
                self.selected_idx = len - 1;
            }
            if ctx.input(|i| i.key_pressed(Key::Enter))
                && self.alias_editor.is_none()
                && self.rename_editor.is_none()
            {
                match self.view {
                    ActiveView::Available => self.launch_selected_available(),
                    ActiveView::Running => {
                        if let Some(&idx) = self.filtered_running.get(self.selected_idx) {
                            if let Some(w) = self.running.get(idx) {
                                focus_window(w.hwnd);
                            }
                        }
                    }
                }
            }
            if self.view == ActiveView::Running && ctx.input(|i| i.key_pressed(Key::Delete)) {
                if let Some(&idx) = self.filtered_running.get(self.selected_idx) {
                    if let Some(w) = self.running.get(idx) {
                        close_window(w.hwnd);
                    }
                }
            }
        }
    }
}

impl eframe::App for SwivlApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(rx) = &self.index_rx {
            if let Ok(items) = rx.try_recv() {
                self.available = items;
                self.index_rx = None;
                self.refilter();
            }
        }
        self.icons.poll(ctx);
        self.handle_keys(ctx);

        egui::CentralPanel::default().show(ctx, |ui| {
            // Top Bar
            ui.horizontal(|ui| {
                ui.heading(RichText::new("Swivl").strong().color(Color32::WHITE));
                ui.add_space(8.0);

                if ui
                    .selectable_label(self.view == ActiveView::Available, "Available (Tab)")
                    .clicked()
                {
                    self.view = ActiveView::Available;
                    self.selected_idx = 0;
                }
                if ui
                    .selectable_label(self.view == ActiveView::Running, "Running (Tab)")
                    .clicked()
                {
                    self.view = ActiveView::Running;
                    self.refresh_running();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button(RichText::new("Power [F12]").color(Color32::from_rgb(255, 130, 130)))
                        .clicked()
                    {
                        self.power_modal.toggle();
                    }
                    if ui.button("About").clicked() {
                        self.about_open = !self.about_open;
                    }
                });
            });

            ui.add_space(6.0);
            let search_resp = ui.add_sized(
                [ui.available_width(), 32.0],
                TextEdit::singleline(&mut self.query)
                    .hint_text("Search apps, aliases, scripts, Win+X, Control Panel, or running windows..."),
            );
            if self.alias_editor.is_none() && self.rename_editor.is_none() && !self.power_modal.open {
                search_resp.request_focus();
            }
            if search_resp.changed() {
                self.refilter();
            }

            ui.add_space(8.0);

            match self.view {
                ActiveView::Available => self.show_available(ui),
                ActiveView::Running => self.show_running(ui),
            }
        });

        self.show_editors(ctx);
        self.show_about(ctx);
        self.power_modal.show(ctx);
    }
}

impl SwivlApp {
    fn show_available(&mut self, ui: &mut egui::Ui) {
        let total = self.filtered_available.len();
        let mut pin_toggle: Option<String> = None;
        let mut open_alias: Option<String> = None;

        ScrollArea::vertical().show_rows(ui, CARD_HEIGHT + 6.0, total, |ui, range| {
            for row in range {
                let idx = self.filtered_available[row];
                let item = &self.available[idx];
                let selected = row == self.selected_idx;

                card_frame(selected).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let tex = self.icons.get_or_request(&item.path);
                        paint_icon(ui, tex, "APP");
                        ui.add_space(8.0);

                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&item.name).size(14.5).strong().color(Color32::WHITE));
                                if item.pinned {
                                    paint_badge(ui, "PINNED", Color32::from_rgb(70, 55, 25), Color32::GOLD);
                                }
                                if item.is_console {
                                    paint_badge(ui, ">_ CONSOLE", Color32::from_rgb(35, 65, 50), Color32::LIGHT_GREEN);
                                }
                                if let Some(b) = item.kind.badge_label() {
                                    paint_badge(ui, b, Color32::from_rgb(45, 55, 80), Color32::LIGHT_BLUE);
                                }
                            });
                            let sub = if item.aliases.is_empty() {
                                format!("{} • {}", item.source, item.path.display())
                            } else {
                                format!("{} • Aliases: {} • {}", item.source, item.aliases.join(", "), item.path.display())
                            };
                            ui.label(RichText::new(sub).size(11.5).color(Color32::GRAY));
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button(if item.pinned { "Unpin" } else { "Pin" }).clicked() {
                                pin_toggle = Some(item.id.clone());
                            }
                            if ui.small_button("Alias").clicked() {
                                open_alias = Some(item.id.clone());
                            }
                        });
                    });
                });
                ui.add_space(4.0);
            }
        });

        if let Some(id) = pin_toggle {
            self.toggle_pin(&id);
        }
        if let Some(id) = open_alias {
            let existing = self.config.aliases.get(&id).map(|v| v.join(", ")).unwrap_or_default();
            self.alias_editor = Some((id, existing));
        }
    }

    fn show_running(&mut self, ui: &mut egui::Ui) {
        // Virtual Desktop Strip
        if !self.desktops.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for d in &self.desktops {
                    let fill = if d.is_current {
                        Color32::from_rgb(45, 85, 145)
                    } else {
                        Color32::from_rgb(32, 36, 48)
                    };
                    egui::Frame::new()
                        .fill(fill)
                        .corner_radius(8.0)
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.label(RichText::new(format!("{} ({})", d.name, d.window_count)).size(12.0).color(Color32::WHITE));
                        });
                }
            });
            ui.add_space(6.0);
        }

        let total = self.filtered_running.len();
        let mut to_focus: Option<isize> = None;
        let mut to_close: Option<isize> = None;
        let mut to_rename: Option<(String, String)> = None;

        ScrollArea::vertical().show_rows(ui, CARD_HEIGHT + 6.0, total, |ui, range| {
            for row in range {
                let idx = self.filtered_running[row];
                let w = &self.running[idx];
                let selected = row == self.selected_idx;

                card_frame(selected).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let tex = w.exe_path.as_deref().and_then(|p| self.icons.get_or_request(p));
                        paint_icon(ui, tex, "WIN");
                        ui.add_space(8.0);

                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                let title = w.custom_name.as_deref().unwrap_or(&w.title);
                                ui.label(RichText::new(title).size(14.5).strong().color(Color32::WHITE));
                                let exe_lower = w.exe_name.to_ascii_lowercase();
                                if exe_lower == "powershell.exe" || exe_lower == "pwsh.exe" {
                                    paint_badge(ui, "POWERSHELL", Color32::from_rgb(30, 55, 95), Color32::LIGHT_BLUE);
                                } else if exe_lower == "cmd.exe"
                                    || exe_lower == "windowsterminal.exe"
                                    || exe_lower == "conhost.exe"
                                {
                                    paint_badge(ui, ">_ CONSOLE", Color32::from_rgb(35, 65, 50), Color32::LIGHT_GREEN);
                                }
                                if let Some(dname) = &w.desktop_name {
                                    paint_badge(ui, dname, Color32::from_rgb(50, 50, 80), Color32::LIGHT_BLUE);
                                }
                            });
                            ui.label(RichText::new(format!("MRU #{} • {} • {}", w.mru_rank + 1, w.exe_name, w.title)).size(11.5).color(Color32::GRAY));
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("×").clicked() {
                                to_close = Some(w.hwnd);
                            }
                            if ui.small_button("Name").clicked() {
                                to_rename = Some((format!("hwnd:{}", w.hwnd), w.custom_name.clone().unwrap_or_else(|| w.title.clone())));
                            }
                            if ui.small_button("Focus").clicked() {
                                to_focus = Some(w.hwnd);
                            }
                        });
                    });
                });
                ui.add_space(4.0);
            }
        });

        if let Some(hwnd) = to_focus {
            focus_window(hwnd);
        }
        if let Some(hwnd) = to_close {
            close_window(hwnd);
            self.refresh_running();
        }
        if let Some(pair) = to_rename {
            self.rename_editor = Some(pair);
        }
    }

    fn show_editors(&mut self, ctx: &egui::Context) {
        if let Some((id, mut text)) = self.alias_editor.take() {
            let mut keep = true;
            egui::Window::new("Edit Aliases (comma-separated)").collapsible(false).show(ctx, |ui| {
                ui.text_edit_singleline(&mut text);
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        let aliases: Vec<String> = text.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                        self.config.aliases.insert(id.clone(), aliases.clone());
                        for item in &mut self.available {
                            if item.id == id {
                                item.aliases = aliases.clone();
                            }
                        }
                        save_config(&self.config);
                        keep = false;
                    }
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                });
            });
            if keep {
                self.alias_editor = Some((id, text));
            }
        }

        if let Some((key, mut text)) = self.rename_editor.take() {
            let mut keep = true;
            egui::Window::new("Name Running Window").collapsible(false).show(ctx, |ui| {
                ui.text_edit_singleline(&mut text);
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        if text.trim().is_empty() {
                            self.config.window_names.remove(&key);
                        } else {
                            self.config.window_names.insert(key.clone(), text.trim().to_string());
                        }
                        save_config(&self.config);
                        self.refresh_running();
                        keep = false;
                    }
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                });
            });
            if keep {
                self.rename_editor = Some((key, text));
            }
        }
    }

    fn show_about(&mut self, ctx: &egui::Context) {
        if !self.about_open {
            return;
        }
        if self.about_icon.is_none() {
            let bytes = include_bytes!("../sivel.ico");
            if let Ok(img) = image::load_from_memory(bytes) {
                let rgba = img.into_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                self.about_icon = Some(ctx.load_texture("about_sivel_icon", color_img, egui::TextureOptions::LINEAR));
            }
        }

        let mut close = false;
        egui::Window::new("About Swivl")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.about_icon {
                        ui.add(egui::Image::new(tex).fit_to_exact_size(egui::Vec2::splat(48.0)));
                    }
                    ui.vertical(|ui| {
                        ui.heading(RichText::new("Swivl v0.1.0").strong());
                        ui.label("Start Menu, Run, MRU Task Switcher, Virtual Desktop Manager & Power Menu");
                    });
                });
                ui.add_space(8.0);
                if ui.button("Close").clicked() {
                    close = true;
                }
            });
        if close {
            self.about_open = false;
        }
    }
}
