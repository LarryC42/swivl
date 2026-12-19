use crate::cache::icons::IconCache;
use crate::cache::storage::{load_config, load_index_cache, save_config, save_index_cache};
use crate::indexer::build_available_index;
use crate::model::{
    sort_available_entries, ActiveView, AppEntry, RunningEntry, UserConfig, VirtualDesktopInfo,
};
use crate::ui::about_modal::AboutModalState;
use crate::ui::card::{paint_badge, paint_icon, show_3d_card, CARD_HEIGHT};
use crate::ui::power_modal::PowerModalState;
use crate::ui::symbols::{
    paint_3d_spinner, paint_close_icon, paint_power_icon, paint_search_icon, paint_sparkle_icon,
};
use crate::ui::theme::{
    apply_swivl_theme, paint_3d_pill, paint_ambient_3d_backdrop, ACCENT_BLUE, ACCENT_CYAN,
    ACCENT_GOLD, ACCENT_RED, ACCENT_VIOLET,
};
use crate::windows_os::power::has_pending_windows_update;
use crate::windows_os::tasks::{close_window, enumerate_running_windows, focus_window};
use crate::windows_os::virtual_desktop::{assign_window_desktops, enumerate_virtual_desktops};
use egui::{
    Align2, Color32, CornerRadius, FontId, Key, Pos2, Rect, RichText, ScrollArea, Sense, Stroke,
    TextEdit, Ui, Vec2,
};
use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;

pub struct SwivlApp {
    view: ActiveView,
    query: String,
    selected_idx: usize,
    scroll_to_selected: bool,
    config: UserConfig,
    available: Vec<AppEntry>,
    filtered_available: Vec<usize>,
    running: Vec<RunningEntry>,
    filtered_running: Vec<usize>,
    desktops: Vec<VirtualDesktopInfo>,
    icons: IconCache,
    power_modal: PowerModalState,
    about_modal: AboutModalState,
    index_rx: Option<Receiver<Vec<AppEntry>>>,
    matcher: SkimMatcherV2,
    alias_editor: Option<(String, String)>,  // (app_id, input)
    rename_editor: Option<(String, String)>, // (exe_or_hwnd_key, input)
}

impl SwivlApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_swivl_theme(&cc.egui_ctx);

        let config = load_config();
        let cached_available = load_index_cache(&config);
        let cfg_clone = config.clone();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let items = build_available_index(&cfg_clone);
            save_index_cache(&items);
            let _ = tx.send(items);
        });

        let mut app = Self {
            view: ActiveView::Available,
            query: String::new(),
            selected_idx: 0,
            scroll_to_selected: false,
            config,
            available: cached_available,
            filtered_available: Vec::new(),
            running: Vec::new(),
            filtered_running: Vec::new(),
            desktops: Vec::new(),
            icons: IconCache::new(),
            power_modal: PowerModalState::new(has_pending_windows_update()),
            about_modal: AboutModalState::new(),
            index_rx: Some(rx),
            matcher: SkimMatcherV2::default(),
            alias_editor: None,
            rename_editor: None,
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
        self.scroll_to_selected = true;
    }

    fn launch_available_by_filtered_idx(&mut self, filtered_idx: usize) {
        let Some(&idx) = self.filtered_available.get(filtered_idx) else {
            return;
        };
        let Some(item) = self.available.get(idx).cloned() else {
            return;
        };
        let path_str = item.path.to_string_lossy().to_string();
        if path_str.starts_with("ms-settings:") {
            let _ = Command::new("cmd").args(["/C", "start", &path_str]).spawn();
        } else {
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

        // Record MRU / frequency usage so often-accessed items pop to the top
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let stats = self.config.usage.entry(item.id.clone()).or_default();
        stats.count = stats.count.saturating_add(1);
        stats.last_used = now;
        let new_count = stats.count;

        for entry in &mut self.available {
            if entry.id == item.id {
                entry.use_count = new_count;
                entry.last_used = now;
            }
        }
        sort_available_entries(&mut self.available);
        save_config(&self.config);
        self.refilter();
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
        sort_available_entries(&mut self.available);
        save_config(&self.config);
        self.refilter();
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(Key::F12)) {
            self.about_modal.open = false;
            self.power_modal.toggle();
        }
        if self.power_modal.open {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.power_modal.open = false;
            }
            return;
        }
        if self.about_modal.open {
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
            self.scroll_to_selected = true;
        }

        let len = match self.view {
            ActiveView::Available => self.filtered_available.len(),
            ActiveView::Running => self.filtered_running.len(),
        };

        if len > 0 {
            let prev = self.selected_idx;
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
            if self.selected_idx != prev {
                self.scroll_to_selected = true;
            }

            if ctx.input(|i| i.key_pressed(Key::Enter))
                && self.alias_editor.is_none()
                && self.rename_editor.is_none()
            {
                match self.view {
                    ActiveView::Available => self.launch_available_by_filtered_idx(self.selected_idx),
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
            if let Ok(mut items) = rx.try_recv() {
                for item in &mut items {
                    if let Some(u) = self.config.usage.get(&item.id) {
                        item.use_count = u.count;
                        item.last_used = u.last_used;
                    }
                    item.aliases = self.config.aliases.get(&item.id).cloned().unwrap_or_default();
                    item.pinned = self.config.pinned.contains(&item.id);
                }
                sort_available_entries(&mut items);
                self.available = items;
                self.index_rx = None;
                self.refilter();
            } else {
                // Animate the 3D scanning spinner smoothly while indexing
                ctx.request_repaint();
            }
        }
        self.icons.poll(ctx);
        self.handle_keys(ctx);

        let time = ctx.input(|i| i.time);
        let screen = ctx.screen_rect();
        // Paint the 3D ambient obsidian stage behind the entire UI
        paint_ambient_3d_backdrop(&ctx.layer_painter(egui::LayerId::background()), screen, time);

        let panel_frame = egui::Frame::new()
            .fill(Color32::TRANSPARENT)
            .inner_margin(egui::Margin::symmetric(16, 12));

        egui::CentralPanel::default()
            .frame(panel_frame)
            .show(ctx, |ui| {
                // Sculpted 3D Top Bar
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("SWIVL")
                            .size(20.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
                    if self.index_rx.is_some() && !self.available.is_empty() {
                        let (spin_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                        paint_3d_spinner(ui.painter(), spin_rect.center(), 7.5, time);
                    }
                    ui.add_space(10.0);

                    // 3D Segmented View Switcher
                    let avail_label = if self.index_rx.is_some() && self.available.is_empty() {
                        "Available (Scanning...) [Tab]".to_string()
                    } else {
                        format!("Available ({}) [Tab]", self.filtered_available.len())
                    };
                    if top_3d_tab(ui, &avail_label, self.view == ActiveView::Available, ACCENT_CYAN) {
                        self.view = ActiveView::Available;
                        self.selected_idx = 0;
                        self.scroll_to_selected = true;
                    }
                    ui.add_space(4.0);
                    let run_label = format!("Running ({}) [Tab]", self.filtered_running.len());
                    if top_3d_tab(ui, &run_label, self.view == ActiveView::Running, ACCENT_VIOLET) {
                        self.view = ActiveView::Running;
                        self.refresh_running();
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if top_3d_icon_btn(
                            ui,
                            "Power [F12]",
                            Color32::from_rgb(135, 36, 46),
                            ACCENT_RED,
                            |p, c| paint_power_icon(p, c, 14.0, Color32::WHITE),
                        ) {
                            self.about_modal.open = false;
                            self.power_modal.toggle();
                        }
                        ui.add_space(6.0);
                        if top_3d_icon_btn(
                            ui,
                            "About",
                            Color32::from_rgb(28, 38, 64),
                            ACCENT_BLUE,
                            |p, c| paint_sparkle_icon(p, c, 14.0, ACCENT_CYAN),
                        ) {
                            self.power_modal.open = false;
                            self.about_modal.toggle();
                        }
                    });
                });

                ui.add_space(10.0);

                // Sculpted 3D Recessed Search Bar
                let mut clear_query = false;
                egui::Frame::new()
                    .fill(Color32::from_rgb(12, 16, 28))
                    .stroke(Stroke::new(
                        1.2_f32,
                        Color32::from_rgba_unmultiplied(ACCENT_CYAN.r(), ACCENT_CYAN.g(), ACCENT_CYAN.b(), 125),
                    ))
                    .corner_radius(CornerRadius::same(11))
                    .inner_margin(egui::Margin::symmetric(12, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (icon_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                            paint_search_icon(ui.painter(), icon_rect.center(), 17.0, ACCENT_CYAN);
                            let search_w = (ui.available_width()
                                - if self.query.is_empty() { 4.0 } else { 28.0 })
                            .max(80.0);
                            let search_resp = ui.add_sized(
                                [search_w, 26.0],
                                TextEdit::singleline(&mut self.query)
                                    .frame(false)
                                    .font(FontId::proportional(14.5))
                                    .hint_text(
                                        "Search apps, aliases, scripts, Win+X, Control Panel, or running windows...",
                                    ),
                            );
                            if self.alias_editor.is_none()
                                && self.rename_editor.is_none()
                                && !self.power_modal.open
                                && !self.about_modal.open
                            {
                                search_resp.request_focus();
                            }
                            if search_resp.changed() {
                                self.refilter();
                            }
                            if !self.query.is_empty() {
                                let (x_rect, x_resp) =
                                    ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                                paint_close_icon(
                                    ui.painter(),
                                    x_rect.center(),
                                    13.0,
                                    if x_resp.hovered() {
                                        Color32::WHITE
                                    } else {
                                        Color32::from_rgb(155, 170, 200)
                                    },
                                );
                                if x_resp.clicked() {
                                    clear_query = true;
                                }
                            }
                        });
                    });

                if clear_query {
                    self.query.clear();
                    self.refilter();
                }

                ui.add_space(10.0);

                match self.view {
                    ActiveView::Available => self.show_available(ui, time),
                    ActiveView::Running => self.show_running(ui),
                }
            });

        self.show_editors(ctx);
        self.about_modal.show(
            ctx,
            self.available.len(),
            self.running.len(),
            self.desktops.len(),
        );
        self.power_modal.show(ctx);
    }
}

impl SwivlApp {
    fn show_available(&mut self, ui: &mut Ui, time: f64) {
        if self.available.is_empty() && self.index_rx.is_some() {
            let avail = ui.available_size();
            let (rect, _) = ui.allocate_exact_size(avail, Sense::hover());
            let center = rect.center() - Vec2::new(0.0, 24.0);
            paint_3d_spinner(ui.painter(), center, 38.0, time);
            ui.painter().text(
                center + Vec2::new(0.0, 62.0),
                Align2::CENTER_CENTER,
                "Scanning applications, scripts & applets...",
                FontId::proportional(14.0),
                Color32::from_rgb(185, 205, 235),
            );
            ui.painter().text(
                center + Vec2::new(0.0, 84.0),
                Align2::CENTER_CENTER,
                "Results will be cached for instant startup next time",
                FontId::proportional(11.5),
                Color32::from_rgb(125, 145, 180),
            );
            return;
        }

        let total = self.filtered_available.len();
        let mut pin_toggle: Option<String> = None;
        let mut open_alias: Option<String> = None;
        let mut clicked_row: Option<usize> = None;
        let mut launch_row: Option<usize> = None;

        let row_h = CARD_HEIGHT + 4.0;
        let mut scroll = ScrollArea::vertical().auto_shrink([false, false]);
        if self.scroll_to_selected {
            let target_y = (self.selected_idx as f32 * row_h - row_h * 1.5).max(0.0);
            scroll = scroll.vertical_scroll_offset(target_y);
            self.scroll_to_selected = false;
        }

        scroll.show_rows(ui, row_h, total, |ui, range| {
            for row in range {
                let idx = self.filtered_available[row];
                let item = &self.available[idx];
                let selected = row == self.selected_idx;
                let accent = if item.pinned { ACCENT_GOLD } else { ACCENT_CYAN };

                let (card_resp, _) = show_3d_card(ui, selected, accent, |ui| {
                    let tex = self.icons.get_or_request(&item.path);
                    paint_icon(ui, tex, "APP", selected);
                    ui.add_space(10.0);

                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&item.name)
                                    .size(14.5)
                                    .strong()
                                    .color(Color32::WHITE),
                            );
                            if item.pinned {
                                paint_badge(
                                    ui,
                                    "PINNED",
                                    Color32::from_rgb(65, 50, 20),
                                    ACCENT_GOLD,
                                );
                            }
                            if item.use_count > 0 {
                                paint_badge(
                                    ui,
                                    &format!("{}x", item.use_count),
                                    Color32::from_rgb(30, 48, 72),
                                    ACCENT_CYAN,
                                );
                            }
                            if item.is_console {
                                paint_badge(
                                    ui,
                                    ">_ CONSOLE",
                                    Color32::from_rgb(24, 62, 48),
                                    Color32::from_rgb(110, 245, 175),
                                );
                            }
                            if let Some(b) = item.kind.badge_label() {
                                paint_badge(
                                    ui,
                                    b,
                                    Color32::from_rgb(34, 48, 82),
                                    Color32::from_rgb(140, 200, 255),
                                );
                            }
                        });
                        let sub = if item.aliases.is_empty() {
                            format!("{}  •  {}", item.source, item.path.display())
                        } else {
                            format!(
                                "{}  •  Aliases: {}  •  {}",
                                item.source,
                                item.aliases.join(", "),
                                item.path.display()
                            )
                        };
                        ui.label(
                            RichText::new(sub)
                                .size(11.5)
                                .color(Color32::from_rgb(145, 160, 190)),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button(if item.pinned { "Unpin" } else { "Pin" })
                            .clicked()
                        {
                            pin_toggle = Some(item.id.clone());
                        }
                        if ui.small_button("Alias").clicked() {
                            open_alias = Some(item.id.clone());
                        }
                    });
                });

                if card_resp.clicked() {
                    clicked_row = Some(row);
                }
                if card_resp.double_clicked() {
                    launch_row = Some(row);
                }
                ui.add_space(4.0);
            }
        });

        if let Some(row) = clicked_row {
            self.selected_idx = row;
        }
        if let Some(row) = launch_row {
            self.selected_idx = row;
            self.launch_available_by_filtered_idx(row);
        }
        if let Some(id) = pin_toggle {
            self.toggle_pin(&id);
        }
        if let Some(id) = open_alias {
            let existing = self
                .config
                .aliases
                .get(&id)
                .map(|v| v.join(", "))
                .unwrap_or_default();
            self.alias_editor = Some((id, existing));
        }
    }

    fn show_running(&mut self, ui: &mut Ui) {
        // 3D Virtual Desktop Strip (miniature 3D monitor tiles)
        if !self.desktops.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for d in &self.desktops {
                    paint_3d_desktop_tile(ui, d);
                    ui.add_space(4.0);
                }
            });
            ui.add_space(8.0);
        }

        let total = self.filtered_running.len();
        let mut to_focus: Option<isize> = None;
        let mut to_close: Option<isize> = None;
        let mut to_rename: Option<(String, String)> = None;
        let mut clicked_row: Option<usize> = None;

        let row_h = CARD_HEIGHT + 4.0;
        let mut scroll = ScrollArea::vertical().auto_shrink([false, false]);
        if self.scroll_to_selected {
            let target_y = (self.selected_idx as f32 * row_h - row_h * 1.5).max(0.0);
            scroll = scroll.vertical_scroll_offset(target_y);
            self.scroll_to_selected = false;
        }

        scroll.show_rows(ui, row_h, total, |ui, range| {
            for row in range {
                let idx = self.filtered_running[row];
                let w = &self.running[idx];
                let selected = row == self.selected_idx;

                let (card_resp, _) = show_3d_card(ui, selected, ACCENT_VIOLET, |ui| {
                    let tex = w
                        .exe_path
                        .as_deref()
                        .and_then(|p| self.icons.get_or_request(p));
                    paint_icon(ui, tex, "WIN", selected);
                    ui.add_space(10.0);

                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            let title = w.custom_name.as_deref().unwrap_or(&w.title);
                            ui.label(
                                RichText::new(title)
                                    .size(14.5)
                                    .strong()
                                    .color(Color32::WHITE),
                            );
                            let exe_lower = w.exe_name.to_ascii_lowercase();
                            if exe_lower == "powershell.exe" || exe_lower == "pwsh.exe" {
                                paint_badge(
                                    ui,
                                    "POWERSHELL",
                                    Color32::from_rgb(26, 52, 96),
                                    ACCENT_CYAN,
                                );
                            } else if exe_lower == "cmd.exe"
                                || exe_lower == "windowsterminal.exe"
                                || exe_lower == "conhost.exe"
                            {
                                paint_badge(
                                    ui,
                                    ">_ CONSOLE",
                                    Color32::from_rgb(24, 62, 48),
                                    Color32::from_rgb(110, 245, 175),
                                );
                            }
                            if let Some(dname) = &w.desktop_name {
                                paint_badge(
                                    ui,
                                    dname,
                                    Color32::from_rgb(46, 40, 82),
                                    Color32::from_rgb(195, 170, 255),
                                );
                            }
                        });
                        ui.label(
                            RichText::new(format!(
                                "MRU #{}  •  {}  •  {}",
                                w.mru_rank + 1,
                                w.exe_name,
                                w.title
                            ))
                            .size(11.5)
                            .color(Color32::from_rgb(145, 160, 190)),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").clicked() {
                            to_close = Some(w.hwnd);
                        }
                        if ui.small_button("Name").clicked() {
                            to_rename = Some((
                                format!("hwnd:{}", w.hwnd),
                                w.custom_name.clone().unwrap_or_else(|| w.title.clone()),
                            ));
                        }
                        if ui.small_button("Focus").clicked() {
                            to_focus = Some(w.hwnd);
                        }
                    });
                });

                if card_resp.clicked() {
                    clicked_row = Some(row);
                }
                if card_resp.double_clicked() {
                    to_focus = Some(w.hwnd);
                }
                ui.add_space(4.0);
            }
        });

        if let Some(row) = clicked_row {
            self.selected_idx = row;
        }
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
            egui::Window::new("Edit Aliases (comma-separated)")
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.text_edit_singleline(&mut text);
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            let aliases: Vec<String> = text
                                .split(',')
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty())
                                .collect();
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
            egui::Window::new("Name Running Window")
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.text_edit_singleline(&mut text);
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            if text.trim().is_empty() {
                                self.config.window_names.remove(&key);
                            } else {
                                self.config
                                    .window_names
                                    .insert(key.clone(), text.trim().to_string());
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
}

fn top_3d_tab(ui: &mut Ui, label: &str, active: bool, accent: Color32) -> bool {
    let text_w = (label.len() as f32 * 7.2 + 24.0).max(116.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(text_w, 30.0), Sense::click());
    let hovered = resp.hovered();
    let draw_rect = rect.translate(Vec2::new(0.0, if active || hovered { -1.0 } else { 0.0 }));
    let base = if active {
        Color32::from_rgb(32, 54, 96)
    } else if hovered {
        Color32::from_rgb(26, 34, 54)
    } else {
        Color32::from_rgb(18, 23, 37)
    };
    let border = if active {
        accent
    } else {
        Color32::from_rgba_unmultiplied(110, 135, 185, 65)
    };
    paint_3d_pill(ui.painter(), draw_rect, base, border, active || hovered, 9.0);
    ui.painter().text(
        draw_rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.5),
        if active {
            Color32::WHITE
        } else {
            Color32::from_rgb(175, 190, 220)
        },
    );
    resp.clicked()
}

fn top_3d_icon_btn(
    ui: &mut Ui,
    label: &str,
    base: Color32,
    border: Color32,
    paint_icon_fn: impl FnOnce(&egui::Painter, Pos2),
) -> bool {
    let text_w = (label.len() as f32 * 7.2 + 38.0).max(88.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(text_w, 30.0), Sense::click());
    let hovered = resp.hovered();
    let draw_rect = rect.translate(Vec2::new(0.0, if hovered { -1.0 } else { 0.0 }));
    paint_3d_pill(ui.painter(), draw_rect, base, border, hovered, 9.0);
    let icon_c = Pos2::new(draw_rect.left() + 16.0, draw_rect.center().y);
    paint_icon_fn(ui.painter(), icon_c);
    ui.painter().text(
        Pos2::new(draw_rect.left() + 28.0, draw_rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        Color32::WHITE,
    );
    resp.clicked()
}

fn paint_3d_desktop_tile(ui: &mut Ui, d: &VirtualDesktopInfo) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(136.0, 52.0), Sense::hover());
    let painter = ui.painter();
    let base = if d.is_current {
        Color32::from_rgb(34, 58, 108)
    } else {
        Color32::from_rgb(20, 25, 40)
    };
    let border = if d.is_current {
        ACCENT_CYAN
    } else {
        Color32::from_rgba_unmultiplied(110, 135, 185, 65)
    };
    paint_3d_pill(painter, rect, base, border, d.is_current, 10.0);

    // Mini glowing monitor glyph on left
    let mon = Rect::from_min_size(rect.min + Vec2::new(10.0, 12.0), Vec2::new(26.0, 18.0));
    painter.rect_filled(
        mon,
        3.0,
        if d.is_current {
            Color32::from_rgba_unmultiplied(80, 195, 255, 70)
        } else {
            Color32::from_rgb(12, 16, 28)
        },
    );
    painter.rect_stroke(mon, 3.0, Stroke::new(1.2_f32, border), egui::StrokeKind::Inside);
    // Mini stand
    painter.line_segment(
        [
            Pos2::new(mon.center().x - 5.0, mon.bottom() + 4.0),
            Pos2::new(mon.center().x + 5.0, mon.bottom() + 4.0),
        ],
        Stroke::new(1.5_f32, border),
    );

    painter.text(
        Pos2::new(mon.right() + 8.0, rect.top() + 17.0),
        Align2::LEFT_CENTER,
        &d.name,
        FontId::proportional(12.5),
        Color32::WHITE,
    );
    painter.text(
        Pos2::new(mon.right() + 8.0, rect.top() + 34.0),
        Align2::LEFT_CENTER,
        format!("{} windows", d.window_count),
        FontId::proportional(10.5),
        Color32::from_rgb(165, 185, 220),
    );
}
