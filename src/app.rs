use crate::cache::icons::IconCache;
use crate::cache::storage::{
    clear_index_cache, load_config, load_index_cache, save_config, save_index_cache,
};
use crate::indexer::build_available_index;
use crate::model::{
    looks_like_clutter, sort_available_entries, ActiveView, AppEntry, ItemKind, Layout,
    RunningEntry, UserConfig, VirtualDesktopInfo,
};
use crate::share::{Offer, Received, Sharing};
use crate::ui::about_modal::AboutModalState;
use crate::ui::card::{show_card, show_plate, CardModel, Chip};
use crate::ui::controls::{self, tip, Icon};
use crate::ui::list::{FocusList, Stage};
use crate::ui::power_modal::PowerModalState;
use crate::ui::radial::{Radial, RadialEvent, Target};
use crate::ui::settings::{Settings, SettingsInfo, TAB_LIBRARY};
use crate::ui::symbols::{paint_3d_spinner, paint_search_icon};
use crate::ui::theme::*;
use crate::windows_os::power::has_pending_windows_update;
use crate::windows_os::tasks::{
    app_display_name, close_window, enumerate_running_windows, focus_window,
};
use crate::windows_os::virtual_desktop::{assign_window_desktops, enumerate_virtual_desktops};
use egui::{pos2, vec2, Align2, Color32, Key, Rect, Sense, TextEdit, Ui};
use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use std::path::PathBuf;

use std::sync::mpsc::{self, Receiver};
use std::thread;

type Snapshot = (Vec<RunningEntry>, Vec<VirtualDesktopInfo>);

fn window_worker(ctx: egui::Context) -> (mpsc::SyncSender<()>, Receiver<Snapshot>) {
    let (request, requests) = mpsc::sync_channel(1);
    let (send, receive) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut recent = Vec::new();
        let mut names: std::collections::HashMap<PathBuf, String> = Default::default();
        loop {
            let foreground =
                unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() }.0
                    as isize;
            if foreground != 0 && recent.first() != Some(&foreground) {
                recent.retain(|&h| h != foreground);
                recent.insert(0, foreground);
                recent.truncate(256);
            }
            match requests.recv_timeout(std::time::Duration::from_millis(100)) {
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => break,
                Ok(()) => {}
            }
            let mut windows = enumerate_running_windows();
            windows.sort_by_key(|w| {
                recent
                    .iter()
                    .position(|&h| h == w.hwnd)
                    .unwrap_or(usize::MAX)
            });
            for (rank, w) in windows.iter_mut().enumerate() {
                w.mru_rank = rank;
                if let Some(exe) = &w.exe_path {
                    w.app_name = names
                        .entry(exe.clone())
                        .or_insert_with(|| app_display_name(exe))
                        .clone();
                }
            }
            let mut desktops = enumerate_virtual_desktops();
            assign_window_desktops(&mut windows, &mut desktops);
            if send.send((windows, desktops)).is_err() {
                break;
            }
            ctx.request_repaint();
        }
    });
    (request, receive)
}

pub struct SwivlApp {
    tray: crate::windows_os::tray::Tray,
    request: mpsc::SyncSender<()>,
    snapshots: Receiver<Snapshot>,
    view: ActiveView,
    query: String,
    launch_error: Option<String>,
    selected_idx: usize,
    saved_available_idx: usize,
    saved_running_idx: usize,
    scroll_to_selected: bool,
    select_all_query: bool,
    config: UserConfig,
    available: Vec<AppEntry>,
    filtered_available: Vec<usize>,
    filtered_hidden: Vec<usize>,
    filtered_suggested: Vec<usize>,
    hidden_ids: std::collections::HashSet<String>,
    /// Visible apps that look like clutter and could be hidden in one go.
    suggested: Vec<String>,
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
    item_editor: Option<(String, String, String, String)>, // (id, name, desc, args)
    edit_focus_title: bool,
    settings: Settings,
    /// The menu around a card, while one is open.
    radial: Option<Radial>,
    /// Settings changed mid-drag; saved once the pointer lets go.
    unsaved: bool,
    /// Wheel travel not yet spent on moving the selection.
    wheel: f32,
    recently_closed: Vec<(isize, std::time::Instant)>,
    last_running_refresh: std::time::Instant,
    deck_apps: FocusList,
    deck_windows: FocusList,
    /// Stage lighting, eased toward the focused item's colour.
    ambient: [f32; 3],
    /// A folder being looked through for programs to add.
    folder: Option<FolderFinds>,
    /// The folder chooser, while it is open on its own thread.
    folder_pick: Option<Receiver<Option<PathBuf>>>,
    /// What goes to other programs and comes from them.
    sharing: Sharing,
}

/// Programs in a folder that Swivl does not list yet.
struct FolderFinds {
    path: PathBuf,
    items: Vec<AppEntry>,
    /// Rows showing, as indexes into `items`.
    filtered: Vec<usize>,
    /// The scan, which hands over each find as it turns up, until it ends.
    rx: Option<Receiver<AppEntry>>,
    /// The program that sent the list, when it is not a folder.
    from: Option<Received>,
}

impl SwivlApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_swivl_theme(&cc.egui_ctx);

        let config = load_config();
        let mut cached_available = load_index_cache(&config);
        // Apps the user dropped in belong to the list whether or not a scan
        // has run since: the saved list may be older than they are.
        if add_custom_items(&mut cached_available, &config) {
            sort_available_entries(&mut cached_available);
            save_index_cache(&cached_available);
        }
        let rx = if config.auto_scan {
            Some(start_index(&config))
        } else {
            None
        };

        let (request, snapshots) = window_worker(cc.egui_ctx.clone());
        let hidden_ids = config.hidden.iter().cloned().collect();
        controls::set_tips(config.look.tooltips);
        let mut app = Self {
            tray: crate::windows_os::tray::Tray::new(cc),
            request,
            snapshots,
            view: ActiveView::Available,
            query: String::new(),
            launch_error: None,
            selected_idx: 0,
            saved_available_idx: 0,
            saved_running_idx: 0,
            scroll_to_selected: false,
            select_all_query: false,
            config,
            available: cached_available,
            filtered_available: Vec::new(),
            filtered_hidden: Vec::new(),
            filtered_suggested: Vec::new(),
            hidden_ids,
            suggested: Vec::new(),
            running: Vec::new(),
            filtered_running: Vec::new(),
            desktops: Vec::new(),
            icons: IconCache::new(),
            power_modal: PowerModalState::new(has_pending_windows_update()),
            about_modal: AboutModalState::new(),
            index_rx: rx,
            matcher: SkimMatcherV2::default(),
            alias_editor: None,
            rename_editor: None,
            item_editor: None,
            edit_focus_title: false,
            settings: Settings::default(),
            radial: None,
            unsaved: false,
            wheel: 0.,
            recently_closed: Vec::new(),
            last_running_refresh: std::time::Instant::now(),
            deck_apps: FocusList::default(),
            deck_windows: FocusList::default(),
            ambient: [80., 150., 255.],
            folder: None,
            folder_pick: None,
            sharing: Sharing::default(),
        };
        app.sharing
            .listen(&cc.egui_ctx, crate::windows_os::tray::summon);
        app.refilter();
        app.refresh_running();
        app
    }

    fn reset_all(&mut self) {
        self.index_rx = None;
        self.available.clear();
        self.suggested.clear();
        self.hidden_ids.clear();
        self.query.clear();
        self.config.custom_items.clear();
        self.config.pinned.clear();
        self.config.aliases.clear();
        self.config.usage.clear();
        self.config.window_names.clear();
        self.config.hidden.clear();
        clear_index_cache();
        save_config(&self.config);
        self.refilter();
    }

    /// Scan again, first dropping what came from sources now switched off.
    fn rescan(&mut self) {
        let sources = &self.config.scan_sources;
        self.available.retain(|e| match e.source.as_str() {
            "Taskbar" => sources.taskbar,
            "Pinned Start Menu" => sources.pinned_start,
            "Desktop" | "Public Desktop" => sources.desktop,
            "Start Menu" => sources.start_menu,
            "Win+X" | "Control Panel" => sources.winx_cpl,
            "PATH" => sources.path,
            _ => true,
        });
        self.refilter();
        if self.index_rx.is_none() {
            self.index_rx = Some(start_index(&self.config));
        }
    }

    fn set_layout(&mut self, layout: Layout) {
        self.config.look.layout = layout;
        save_config(&self.config);
        self.deck_apps.deal();
        self.deck_windows.deal();
        self.scroll_to_selected = true;
    }

    fn stage(&self) -> Stage {
        let look = &self.config.look;
        let mut stage = Stage::new(look.layout, look.curvature);
        if look.layout == Layout::Honeycomb {
            // Room for the plate that spells out the focused cell.
            stage.reserve = PLATE_H;
        }
        stage
    }

    fn deck(&self) -> &FocusList {
        if self.view == ActiveView::Running {
            &self.deck_windows
        } else {
            &self.deck_apps
        }
    }

    /// Open the menu around the card in `row`, drawn at `card`.
    fn open_menu(&mut self, row: usize, card: Rect, keyboard: bool) {
        self.selected_idx = row;
        if self.view == ActiveView::Folder {
            // Nothing to do to a program that is not in the list yet but add it.
            return;
        }
        let (target, icon, actions) = if self.view == ActiveView::Running {
            let Some(w) = self.filtered_running.get(row).map(|&i| &self.running[i]) else {
                return;
            };
            (
                Target::Window(w.hwnd),
                w.exe_path.clone(),
                vec![Icon::Switch, Icon::Edit, Icon::Send, Icon::Dismiss],
            )
        } else {
            let Some(item) = self.selected_app() else {
                return;
            };
            let actions = match self.view {
                ActiveView::Hidden => vec![Icon::Unhide, Icon::Alias, Icon::Send],
                ActiveView::Suggested => vec![Icon::Hide, Icon::Keep],
                _ => vec![
                    Icon::Open,
                    if item.pinned { Icon::Unpin } else { Icon::Pin },
                    Icon::EditItem,
                    Icon::Alias,
                    Icon::Send,
                    Icon::Hide,
                    Icon::Remove,
                ],
            };
            (
                Target::App(item.id.clone()),
                Some(icon_source(item)),
                actions,
            )
        };
        // The dome stands over the card with its open side toward the
        // card's icon and name; a small tile it simply covers.
        let at = if card.width() > 460. {
            pos2(card.left() + 400., card.center().y)
        } else {
            card.center()
        };
        self.radial = Some(Radial::new(target, icon, at, actions, keyboard));
    }

    fn remove_app(&mut self, id: &str, row: usize, reveal: bool) {
        self.available.retain(|e| e.id != id);
        self.config
            .custom_items
            .retain(|p| p.to_string_lossy().to_lowercase() != id.split('|').next().unwrap_or(""));
        save_config(&self.config);
        save_index_cache(&self.available);
        self.refilter_keep_row(row, reveal);
    }

    fn close_running(&mut self, hwnd: isize, row: usize, reveal: bool) {
        close_window(hwnd);
        self.recently_closed.push((hwnd, std::time::Instant::now()));
        self.running.retain(|r| r.hwnd != hwnd);
        self.refilter_keep_row(row, reveal);
    }

    /// Carry out a menu choice on an app, wherever it now sits in the list.
    fn act_on_app(&mut self, id: &str, action: Icon) {
        let list = match self.view {
            ActiveView::Available => &self.filtered_available,
            ActiveView::Hidden => &self.filtered_hidden,
            ActiveView::Suggested => &self.filtered_suggested,
            ActiveView::Running | ActiveView::Folder => return,
        };
        let Some(row) = list.iter().position(|&i| self.available[i].id == id) else {
            return;
        };
        self.selected_idx = row;
        match action {
            Icon::Open => self.launch_available_by_filtered_idx(row),
            Icon::Pin | Icon::Unpin => self.toggle_pin(id),
            Icon::EditItem => {
                if let Some(item) = self.available.iter().find(|e| e.id == id) {
                    self.item_editor = Some((
                        item.id.clone(),
                        item.name.clone(),
                        item.description.clone(),
                        item.args.clone().unwrap_or_default(),
                    ));
                    self.edit_focus_title = true;
                }
            }
            Icon::Alias => {
                let existing = self
                    .config
                    .aliases
                    .get(id)
                    .map(|v| v.join(", "))
                    .unwrap_or_default();
                self.alias_editor = Some((id.to_string(), existing));
            }
            Icon::Hide => self.set_hidden(id, true),
            Icon::Unhide => self.set_hidden(id, false),
            Icon::Keep => self.keep_suggested(id),
            Icon::Send => self.open_share(),
            Icon::Remove => self.remove_app(id, row, false),
            _ => {}
        }
    }

    /// Carry out a menu choice on a window, if it is still open.
    fn act_on_window(&mut self, hwnd: isize, action: Icon) {
        let Some(row) = self
            .filtered_running
            .iter()
            .position(|&i| self.running[i].hwnd == hwnd)
        else {
            return;
        };
        self.selected_idx = row;
        match action {
            Icon::Switch => {
                if focus_window(hwnd) {
                    self.tray.hide();
                }
            }
            Icon::Edit => {
                let w = &self.running[self.filtered_running[row]];
                let title = w
                    .custom_name
                    .clone()
                    .unwrap_or_else(|| tidy_title(&w.title).into_owned());
                self.rename_editor = Some((format!("hwnd:{hwnd}"), title));
            }
            Icon::Dismiss => self.close_running(hwnd, row, false),
            Icon::Send => self.open_share(),
            _ => {}
        }
    }

    fn refresh_running(&mut self) {
        self.last_running_refresh = std::time::Instant::now();
        let _ = self.request.try_send(());
    }

    fn accept_snapshot(&mut self, (mut windows, desktops): Snapshot) {
        let previous = self.selected_idx;
        let scroll = self.scroll_to_selected;
        let selected_hwnd = (self.view == ActiveView::Running)
            .then(|| {
                self.filtered_running
                    .get(self.selected_idx)
                    .and_then(|&i| self.running.get(i))
                    .map(|w| w.hwnd)
            })
            .flatten();

        self.recently_closed
            .retain(|(_, t)| t.elapsed() < std::time::Duration::from_millis(1500));
        windows.retain(|w| !self.recently_closed.iter().any(|(h, _)| *h == w.hwnd));

        for w in &mut windows {
            let key = format!("hwnd:{}", w.hwnd);
            if let Some(name) = self.config.window_names.get(&key) {
                w.custom_name = Some(name.clone());
            }
        }
        self.running = windows;
        self.desktops = desktops;
        self.refilter();
        let count = self.rows();
        if self.view == ActiveView::Running {
            if let Some(pos) = selected_hwnd.and_then(|hwnd| {
                self.filtered_running
                    .iter()
                    .position(|&i| self.running[i].hwnd == hwnd)
            }) {
                self.selected_idx = pos;
            } else {
                self.selected_idx = previous.min(count.saturating_sub(1));
            }
        } else {
            self.selected_idx = previous.min(count.saturating_sub(1));
        }
        self.scroll_to_selected = scroll;
    }

    fn refilter_keep_row(&mut self, row: usize, reveal: bool) {
        self.refilter();
        let count = self.rows();
        self.selected_idx = if count == 0 { 0 } else { row.min(count - 1) };
        self.scroll_to_selected = reveal;
    }

    fn refilter(&mut self) {
        let q = self.query.trim();
        if q.is_empty() {
            self.filtered_available = (0..self.available.len()).collect();
            self.filtered_running = (0..self.running.len()).collect();
        } else {
            // Descriptions are prose, so they match on plain substrings only.
            let needle = (q.chars().count() >= 3).then(|| q.to_lowercase());
            self.filtered_available = self
                .available
                .iter()
                .enumerate()
                .filter(|(_, item)| {
                    self.matcher.fuzzy_match(&item.name, q).is_some()
                        || needle
                            .as_ref()
                            .is_some_and(|n| item.description.to_lowercase().contains(n))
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
                    let tidy = tidy_title(&item.title);
                    let display = item.custom_name.as_deref().unwrap_or(&tidy);
                    self.matcher.fuzzy_match(display, q).is_some()
                        || self.matcher.fuzzy_match(&item.exe_name, q).is_some()
                        || self.matcher.fuzzy_match(&item.app_name, q).is_some()
                })
                .map(|(i, _)| i)
                .collect();
            // An exact title or alias match always leads, whatever the usage order.
            let wanted = q.to_lowercase();
            let exact = |text: &str| text.trim().to_lowercase() == wanted;
            let (available, running) = (&self.available, &self.running);
            self.filtered_available.sort_by_key(|&i| {
                let item = &available[i];
                !(exact(&item.name) || item.aliases.iter().any(|a| exact(a)))
            });
            self.filtered_running.sort_by_key(|&i| {
                let w = &running[i];
                !(w.custom_name.as_deref().is_some_and(exact)
                    || exact(&w.title)
                    || exact(&tidy_title(&w.title)))
            });
        }
        self.suggested = self
            .available
            .iter()
            .filter(|a| {
                looks_like_clutter(a)
                    && !self.hidden_ids.contains(&a.id)
                    && !self.config.keep.contains(&a.id)
            })
            .map(|a| a.id.clone())
            .collect();
        // Hidden apps live in their own list; order within each is preserved.
        let (hidden, available) = (&self.hidden_ids, &self.available);
        (self.filtered_hidden, self.filtered_available) =
            std::mem::take(&mut self.filtered_available)
                .into_iter()
                .partition(|&i| hidden.contains(&available[i].id));
        self.filtered_suggested = self
            .filtered_available
            .iter()
            .copied()
            .filter(|&i| self.suggested.contains(&available[i].id))
            .collect();
        if let Some(folder) = &mut self.folder {
            let matcher = &self.matcher;
            folder.filtered = (0..folder.items.len())
                .filter(|&i| {
                    q.is_empty() || matcher.fuzzy_match(&folder.items[i].name, q).is_some()
                })
                .collect();
        }
        if self.view == ActiveView::Suggested && self.suggested.is_empty() {
            // Review finished: fall back to the hidden list.
            self.view = ActiveView::Hidden;
        }
        self.selected_idx = 0;
        self.scroll_to_selected = true;
    }

    /// Rows in whichever list is showing.
    fn rows(&self) -> usize {
        match self.view {
            ActiveView::Available => self.filtered_available.len(),
            ActiveView::Hidden => self.filtered_hidden.len(),
            ActiveView::Suggested => self.filtered_suggested.len(),
            ActiveView::Running => self.filtered_running.len(),
            ActiveView::Folder => self.folder.as_ref().map_or(0, |f| f.filtered.len()),
        }
    }

    /// The selected app in the Apps or Hidden list, or the selected find
    /// in a folder.
    fn selected_app(&self) -> Option<&AppEntry> {
        if self.view == ActiveView::Folder {
            let folder = self.folder.as_ref()?;
            return folder
                .filtered
                .get(self.selected_idx)
                .map(|&i| &folder.items[i]);
        }
        let list = match self.view {
            ActiveView::Available => &self.filtered_available,
            ActiveView::Hidden => &self.filtered_hidden,
            ActiveView::Suggested => &self.filtered_suggested,
            ActiveView::Running | ActiveView::Folder => return None,
        };
        list.get(self.selected_idx).map(|&i| &self.available[i])
    }

    /// Hide or restore an app, keeping the selection where it was so several
    /// can be dealt with in a row.
    fn set_hidden(&mut self, id: &str, hide: bool) {
        if hide {
            if self.hidden_ids.insert(id.to_string()) {
                self.config.hidden.push(id.to_string());
            }
        } else {
            self.hidden_ids.remove(id);
            self.config.hidden.retain(|h| h != id);
            // A restored app is one the user wants; never suggest it again.
            if !self.config.keep.iter().any(|k| k == id) {
                self.config.keep.push(id.to_string());
            }
        }
        save_config(&self.config);
        let row = self.selected_idx;
        self.refilter_keep_row(row, false);
    }

    fn toggle_hidden_view(&mut self) {
        self.switch_view(if self.view == ActiveView::Available {
            ActiveView::Hidden
        } else {
            ActiveView::Available
        });
    }

    /// Keep one suggested app visible and stop suggesting it.
    fn keep_suggested(&mut self, id: &str) {
        self.config.keep.push(id.to_string());
        save_config(&self.config);
        let row = self.selected_idx;
        self.refilter_keep_row(row, false);
    }

    /// Act on the clutter suggestion: hide every suggested app, or keep them all.
    fn resolve_suggestions(&mut self, hide: bool) {
        for id in std::mem::take(&mut self.suggested) {
            if hide {
                if self.hidden_ids.insert(id.clone()) {
                    self.config.hidden.push(id);
                }
            } else {
                self.config.keep.push(id);
            }
        }
        save_config(&self.config);
        self.refilter();
    }

    fn launch_available_by_filtered_idx(&mut self, filtered_idx: usize) {
        let Some(&idx) = self.filtered_available.get(filtered_idx) else {
            return;
        };
        let Some(item) = self.available.get(idx).cloned() else {
            return;
        };
        if let Err(code) = crate::windows_os::tasks::launch(&item) {
            log::warn!("Launch failed for {}: {code}", item.name);
            self.launch_error = Some(format!(
                "Could not open {} (Windows error {code})",
                item.name
            ));
            return;
        }
        self.launch_error = None;
        self.tray.hide();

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
        let row = self.selected_idx;
        sort_available_entries(&mut self.available);
        save_config(&self.config);
        self.refilter_keep_row(row, false);
    }

    fn switch_view(&mut self, view: ActiveView) {
        self.launch_error = None;
        self.radial = None;
        if self.view != view {
            match self.view {
                ActiveView::Available => self.saved_available_idx = self.selected_idx,
                ActiveView::Running => self.saved_running_idx = self.selected_idx,
                _ => {}
            }
            self.deck_apps.deal();
            self.deck_windows.deal();
        }
        self.view = view;
        if view == ActiveView::Running {
            self.refresh_running();
        }
        let len = match view {
            ActiveView::Available => self.filtered_available.len(),
            ActiveView::Running => self.filtered_running.len(),
            _ => 0,
        };
        let saved = match view {
            ActiveView::Available => self.saved_available_idx,
            ActiveView::Running => self.saved_running_idx,
            _ => 0,
        };
        self.selected_idx = if len == 0 { 0 } else { saved.min(len - 1) };
        self.scroll_to_selected = true;
        self.select_all_query = true;
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        let consume = |ctx: &egui::Context, mods: egui::Modifiers, key: Key| {
            ctx.input_mut(|i| i.consume_key(mods, key))
        };
        if consume(ctx, egui::Modifiers::CTRL | egui::Modifiers::SHIFT, Key::R) {
            self.reset_all();
        } else if self.view != ActiveView::Hidden && consume(ctx, egui::Modifiers::CTRL, Key::R) {
            if self.index_rx.is_none() {
                self.index_rx = Some(start_index(&self.config));
            }
        }
        if consume(ctx, egui::Modifiers::CTRL | egui::Modifiers::SHIFT, Key::S) {
            self.config.auto_scan = !self.config.auto_scan;
            save_config(&self.config);
            if self.config.auto_scan && self.index_rx.is_none() {
                self.index_rx = Some(start_index(&self.config));
            }
        }
        if consume(ctx, egui::Modifiers::NONE, Key::F5) {
            if self.view == ActiveView::Running {
                self.refresh_running();
            } else {
                self.settings.toggle_tab(TAB_LIBRARY);
            }
        }
        if consume(ctx, egui::Modifiers::CTRL, Key::O) {
            self.pick_folder(ctx);
        }
        if consume(ctx, egui::Modifiers::CTRL, Key::Comma) {
            self.settings.toggle();
        }
        // In the About box Ctrl+L rolls the credits instead.
        if !self.about_modal.open && consume(ctx, egui::Modifiers::CTRL, Key::L) {
            self.set_layout(self.config.look.layout.next());
        }
        if consume(ctx, egui::Modifiers::NONE, Key::F11) {
            controls::maximize(ctx);
        }
        if consume(ctx, egui::Modifiers::CTRL, Key::M) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        if self.alias_editor.is_some()
            || self.rename_editor.is_some()
            || self.item_editor.is_some()
            // The menu around a card reads its own keys, and so does the picker.
            || self.radial.is_some()
            || self.sharing.picker.is_some()
        {
            return;
        }
        if self.settings.open {
            if consume(ctx, egui::Modifiers::NONE, Key::Escape) {
                self.settings.open = false;
            }
            if consume(
                ctx,
                egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
                Key::Tab,
            ) {
                self.settings.turn(false);
            } else if consume(ctx, egui::Modifiers::CTRL, Key::Tab) {
                self.settings.turn(true);
            }
        }
        if consume(ctx, egui::Modifiers::NONE, Key::F1) {
            self.power_modal.open = false;
            self.about_modal.toggle();
            return;
        }
        if consume(ctx, egui::Modifiers::NONE, Key::F12) {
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

        if consume(ctx, egui::Modifiers::CTRL, Key::S) {
            self.open_share();
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.launch_error = None;
            // First Escape clears the search; with nothing to clear, Swivl steps
            // aside, or back to Apps from the hidden list.
            if !self.query.is_empty() {
                self.query.clear();
                self.refilter();
            } else if self.view == ActiveView::Folder {
                self.close_folder();
            } else if self.view == ActiveView::Suggested {
                self.switch_view(ActiveView::Hidden);
            } else if self.view == ActiveView::Hidden {
                self.switch_view(ActiveView::Available);
            } else {
                self.tray.hide();
            }
        }
        if ctx.input(|i| i.key_pressed(Key::Tab)) {
            self.switch_view(if self.view == ActiveView::Running {
                ActiveView::Available
            } else {
                ActiveView::Running
            });
        }
        if consume(ctx, egui::Modifiers::CTRL, Key::Num1) {
            self.switch_view(ActiveView::Available);
        }
        if consume(ctx, egui::Modifiers::CTRL, Key::Num2) {
            self.switch_view(ActiveView::Running);
        }
        if consume(ctx, egui::Modifiers::NONE, Key::F2) {
            match self.view {
                ActiveView::Available | ActiveView::Hidden | ActiveView::Suggested => {
                    if let Some(item) = self.selected_app() {
                        self.alias_editor = Some((item.id.clone(), item.aliases.join(", ")));
                    }
                }
                ActiveView::Folder => {}
                ActiveView::Running => {
                    if let Some(&idx) = self.filtered_running.get(self.selected_idx) {
                        let w = &self.running[idx];
                        self.rename_editor = Some((
                            format!("hwnd:{}", w.hwnd),
                            w.custom_name.clone().unwrap_or_else(|| w.title.clone()),
                        ));
                    }
                }
            }
            return;
        }
        if consume(ctx, egui::Modifiers::NONE, Key::F4) {
            if let Some(card) = self.deck().selected_rect().filter(|_| self.rows() > 0) {
                self.open_menu(self.selected_idx, card, true);
            }
            return;
        }
        if self.view == ActiveView::Available && consume(ctx, egui::Modifiers::CTRL, Key::P) {
            if let Some(&idx) = self.filtered_available.get(self.selected_idx) {
                self.toggle_pin(&self.available[idx].id.clone());
            }
        }

        // Ctrl+H would otherwise reach the search box as a backspace.
        let chord = |ctx: &egui::Context, mods| ctx.input_mut(|i| i.consume_key(mods, Key::H));
        if chord(ctx, egui::Modifiers::CTRL | egui::Modifiers::SHIFT) {
            self.toggle_hidden_view();
        } else if matches!(self.view, ActiveView::Available | ActiveView::Suggested)
            && chord(ctx, egui::Modifiers::CTRL)
        {
            if let Some(id) = self.selected_app().map(|a| a.id.clone()) {
                self.set_hidden(&id, true);
            }
        }
        let ctrl =
            |ctx: &egui::Context, key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, key));
        if self.view == ActiveView::Hidden && !self.suggested.is_empty() && ctrl(ctx, Key::R) {
            self.switch_view(ActiveView::Suggested);
        }
        if self.view == ActiveView::Suggested && ctrl(ctx, Key::K) {
            if let Some(id) = self.selected_app().map(|a| a.id.clone()) {
                self.keep_suggested(&id);
            }
        }

        let len = self.rows();

        if len > 0 {
            let (page, cols) = (self.deck().page(), self.deck().cols());
            let prev = self.selected_idx;
            // On an endless drum the ends of the list meet.
            let wraps = self.config.look.layout.wraps();
            // The wheel moves the selection, a notch at a time, and the
            // stage turns to follow: the selection never rolls out of view.
            if !self.settings.open {
                let rolled = ctx.input_mut(|i| {
                    i.raw_scroll_delta = egui::Vec2::ZERO;
                    std::mem::take(&mut i.smooth_scroll_delta).y
                });
                self.wheel += rolled;
                const NOTCH: f32 = 36.;
                while self.wheel.abs() >= NOTCH {
                    let down = self.wheel < 0.;
                    self.wheel -= NOTCH.copysign(self.wheel);
                    self.selected_idx = if down {
                        if self.selected_idx + cols < len {
                            self.selected_idx + cols
                        } else if wraps {
                            self.selected_idx % cols
                        } else {
                            self.selected_idx
                        }
                    } else if self.selected_idx >= cols {
                        self.selected_idx - cols
                    } else if wraps {
                        ((len - 1) / cols * cols + self.selected_idx).min(len - 1)
                    } else {
                        self.selected_idx
                    };
                }
                if rolled == 0. && self.wheel.abs() < NOTCH * 0.5 {
                    self.wheel = 0.;
                }
            }
            if consume(ctx, egui::Modifiers::NONE, Key::ArrowDown) {
                self.selected_idx = if self.selected_idx + cols < len {
                    self.selected_idx + cols
                } else if wraps {
                    self.selected_idx % cols
                } else {
                    len - 1
                };
            }
            if consume(ctx, egui::Modifiers::NONE, Key::ArrowUp) {
                if self.selected_idx >= cols {
                    self.selected_idx -= cols;
                } else if wraps {
                    let last_row = (len - 1) / cols * cols;
                    self.selected_idx = (last_row + self.selected_idx).min(len - 1);
                }
            }
            // Where items sit side by side, left and right step through them.
            if cols > 1
                || self.config.look.layout.streams()
                || matches!(self.config.look.layout, Layout::Lattice | Layout::Honeycomb)
            {
                if consume(ctx, egui::Modifiers::NONE, Key::ArrowRight) {
                    self.selected_idx = if self.selected_idx + 1 < len {
                        self.selected_idx + 1
                    } else if wraps {
                        0
                    } else {
                        len - 1
                    };
                }
                if consume(ctx, egui::Modifiers::NONE, Key::ArrowLeft) {
                    self.selected_idx = match self.selected_idx.checked_sub(1) {
                        Some(row) => row,
                        None if wraps => len - 1,
                        None => 0,
                    };
                }
            }
            if consume(ctx, egui::Modifiers::NONE, Key::PageDown) {
                self.selected_idx = (self.selected_idx + page).min(len - 1);
            }
            if consume(ctx, egui::Modifiers::NONE, Key::PageUp) {
                self.selected_idx = self.selected_idx.saturating_sub(page);
            }
            if consume(ctx, egui::Modifiers::CTRL, Key::Home) {
                self.selected_idx = 0;
            }
            if consume(ctx, egui::Modifiers::CTRL, Key::End) {
                self.selected_idx = len - 1;
            }
            if self.selected_idx != prev {
                self.scroll_to_selected = true;
            }

            if matches!(self.view, ActiveView::Hidden | ActiveView::Suggested)
                && !self.suggested.is_empty()
                && consume(ctx, egui::Modifiers::CTRL, Key::Enter)
            {
                self.resolve_suggestions(true);
                return;
            }
            if self.view == ActiveView::Folder && consume(ctx, egui::Modifiers::CTRL, Key::Enter) {
                self.add_from_folder(None);
                return;
            }
            if self.view == ActiveView::Available && consume(ctx, egui::Modifiers::CTRL, Key::E) {
                if let Some(&idx) = self.filtered_available.get(self.selected_idx) {
                    if let Some(item) = self.available.get(idx) {
                        self.item_editor = Some((
                            item.id.clone(),
                            item.name.clone(),
                            item.description.clone(),
                            item.args.clone().unwrap_or_default(),
                        ));
                        self.edit_focus_title = true;
                    }
                }
            }
            if consume(ctx, egui::Modifiers::NONE, Key::Enter)
                && self.alias_editor.is_none()
                && self.rename_editor.is_none()
            {
                match self.view {
                    ActiveView::Available => {
                        self.launch_available_by_filtered_idx(self.selected_idx)
                    }
                    ActiveView::Hidden | ActiveView::Suggested => {
                        let hide = self.view == ActiveView::Suggested;
                        if let Some(id) = self.selected_app().map(|a| a.id.clone()) {
                            self.set_hidden(&id, hide);
                        }
                    }
                    ActiveView::Folder => self.add_from_folder(Some(self.selected_idx)),
                    ActiveView::Running => {
                        if let Some(&idx) = self.filtered_running.get(self.selected_idx) {
                            if let Some(w) = self.running.get(idx) {
                                if focus_window(w.hwnd) {
                                    self.tray.hide();
                                }
                            }
                        }
                    }
                }
            }
            // Consume Ctrl+Delete BEFORE TextEdit sees it, otherwise TextEdit mutates `self.query`,
            // firing `search.changed() -> self.refilter()` and resetting `selected_idx` to 0!
            if consume(ctx, egui::Modifiers::CTRL, Key::Delete) {
                match self.view {
                    ActiveView::Available => {
                        if let Some(id) = self.selected_app().map(|a| a.id.clone()) {
                            self.remove_app(&id, self.selected_idx, true);
                        }
                    }
                    ActiveView::Running => {
                        if let Some(&idx) = self.filtered_running.get(self.selected_idx) {
                            self.close_running(self.running[idx].hwnd, self.selected_idx, true);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

/// A window titled with nothing but a program's path reads better as the
/// program's name: `C:\\WINDOWS\\System32\\cmd.exe` becomes `Cmd`.
fn tidy_title(title: &str) -> std::borrow::Cow<'_, str> {
    let (prefix, rest) = match title.strip_prefix("Administrator: ") {
        Some(rest) => ("Administrator: ", rest),
        None => ("", title),
    };
    let path = std::path::Path::new(rest.trim());
    let program = path.extension().is_some_and(|e| {
        ["exe", "com", "cmd", "bat"]
            .iter()
            .any(|x| e.eq_ignore_ascii_case(x))
    });
    match path.file_stem().and_then(|s| s.to_str()) {
        Some(stem) if program && rest.contains(['\\', '/']) => {
            let mut chars = stem.chars();
            let first = chars.next().map(|c| c.to_uppercase().to_string());
            format!("{prefix}{}{}", first.unwrap_or_default(), chars.as_str()).into()
        }
        _ => title.into(),
    }
}

/// The file whose artwork best represents an entry.
/// Scan for apps on a worker thread; the list arrives on the returned channel.
/// Add the user's dropped apps that `entries` lacks. True if any were added.
fn add_custom_items(entries: &mut Vec<AppEntry>, config: &UserConfig) -> bool {
    let mut added = false;
    for path in &config.custom_items {
        let Some(mut entry) = crate::indexer::entry_from_path(path, "Custom", config) else {
            continue;
        };
        if entries.iter().any(|e| e.id == entry.id) {
            continue;
        }
        if let Some(usage) = config.usage.get(&entry.id) {
            entry.use_count = usage.count;
            entry.last_used = usage.last_used;
        }
        entries.push(entry);
        added = true;
    }
    added
}

fn start_index(config: &UserConfig) -> Receiver<Vec<AppEntry>> {
    let config = config.clone();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let items = build_available_index(&config);
        save_index_cache(&items);
        let _ = tx.send(items);
    });
    rx
}

fn icon_source(item: &AppEntry) -> PathBuf {
    let arg = || {
        item.args
            .as_deref()
            .map(|a| PathBuf::from(a.trim_matches('"')))
    };
    match item.kind {
        ItemKind::Location => item.working_dir.clone(),
        ItemKind::ControlPanel => arg(),
        ItemKind::WinXLocation if item.path.to_string_lossy().starts_with("ms-settings:") => {
            std::env::var_os("SystemRoot").map(|root| {
                PathBuf::from(root)
                    .join("ImmersiveControlPanel")
                    .join("SystemSettings.exe")
            })
        }
        ItemKind::WinXLocation => arg().filter(|a| a.extension().is_some_and(|e| e == "msc")),
        _ => None,
    }
    .unwrap_or_else(|| item.path.clone())
}

/// Height kept under the honeycomb for the plate naming the focused cell.
const PLATE_H: f32 = 68.;

fn plate_rect(row: Rect) -> Rect {
    Rect::from_min_max(row.min + vec2(12., 4.), row.max - vec2(18., 8.))
}

fn app_chips(item: &AppEntry) -> Vec<Chip> {
    let mut chips = Vec::new();
    if item.is_console && item.kind == ItemKind::Executable {
        chips.push(Chip::new("CONSOLE", ACCENT_GREEN));
    }
    if let Some(label) = item.kind.badge_label() {
        chips.push(Chip::new(label, accent_blue()));
    }
    chips
}

/// Everything a card says about a running window.
struct WindowWords {
    title: String,
    subtitle: String,
    detail: String,
    chips: Vec<Chip>,
}

fn window_words(w: &RunningEntry, many_desktops: bool) -> WindowWords {
    let tidy = tidy_title(&w.title);
    // Say which program owns the window, unless the title already does.
    let subtitle = if w.custom_name.is_some() {
        format!("{}   ·   {tidy}", w.app_name)
    } else if tidy.to_lowercase().contains(&w.app_name.to_lowercase()) {
        String::new()
    } else {
        w.app_name.clone()
    };
    let mut chips = Vec::new();
    if let Some(name) = w.desktop_name.as_ref().filter(|_| many_desktops) {
        chips.push(Chip::new(name.to_uppercase(), accent_violet()));
    }
    WindowWords {
        title: w.custom_name.clone().unwrap_or_else(|| tidy.into_owned()),
        subtitle,
        detail: match &w.desktop_name {
            Some(desktop) => format!("{}   ·   {desktop}", w.exe_name),
            None => w.exe_name.clone(),
        },
        chips,
    }
}

fn subtitle_for(item: &AppEntry) -> &str {
    if !item.description.is_empty() {
        return &item.description;
    }
    match item.source.as_str() {
        "Taskbar" => "Pinned to your taskbar",
        "Pinned Start Menu" => "Pinned to Start",
        "Desktop" | "Public Desktop" => "On your desktop",
        "Start Menu" => "Start Menu shortcut",
        "Windows apps" => "Windows app",
        "PATH" => "Command on your PATH",
        _ => "",
    }
}

fn detail_for(item: &AppEntry) -> String {
    let mut parts = Vec::new();
    if !item.aliases.is_empty() {
        parts.push(format!("Aliases: {}", item.aliases.join(", ")));
    }
    if item.use_count > 0 {
        parts.push(format!("Opened {}×", item.use_count));
    }
    parts.push(item.source.clone());
    parts.push(match item.kind {
        ItemKind::Location => item
            .working_dir
            .as_ref()
            .map(|d| d.display().to_string())
            .unwrap_or_default(),
        _ => item.path.display().to_string(),
    });
    parts.join("   ·   ")
}

impl eframe::App for SwivlApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        bg_deep().to_normalized_gamma_f32()
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        save_config(&self.config);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && self.tray.intercept_close() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.about_modal.open = false;
            self.power_modal.open = false;
            self.tray.hide();
        }
        if self.tray.restored() {
            self.launch_error = None;
            self.deck_apps.deal();
            self.deck_windows.deal();
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            self.power_modal.open = false;
            self.about_modal.open = false;
            self.settings.open = false;
            self.radial = None;
            self.select_all_query = true;
            self.refresh_running();
        }
        // Track window position and size when not minimized so restarts & restores keep geometry
        let (minimized, outer_rect, inner_rect) = ctx.input(|i| {
            let vp = i.viewport();
            (vp.minimized.unwrap_or(false), vp.outer_rect, vp.inner_rect)
        });
        if !minimized {
            if let (Some(outer), Some(inner)) = (outer_rect, inner_rect) {
                let geom = crate::model::WindowGeometry {
                    x: outer.min.x,
                    y: outer.min.y,
                    width: inner.width(),
                    height: inner.height(),
                };
                let changed = self.config.window.as_ref().is_none_or(|prev| {
                    (prev.x - geom.x).abs() > 1.0
                        || (prev.y - geom.y).abs() > 1.0
                        || (prev.width - geom.width).abs() > 1.0
                        || (prev.height - geom.height).abs() > 1.0
                });
                if changed {
                    self.config.window = Some(geom);
                }
            }
        }
        if ctx.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::WindowFocused(true)))
        }) {
            self.refresh_running();
        }
        if self.view == ActiveView::Running && !minimized {
            if self.last_running_refresh.elapsed() >= std::time::Duration::from_secs(2) {
                self.refresh_running();
            }
            ctx.request_repaint_after(std::time::Duration::from_secs(2));
        }
        if let Ok(snapshot) = self.snapshots.try_recv() {
            self.accept_snapshot(snapshot);
        }
        if let Some(rx) = &self.index_rx {
            if let Ok(scanned) = rx.try_recv() {
                // Prune existing entries whose target no longer exists on disk
                self.available.retain(|e| {
                    e.id.starts_with("winx:")
                        || e.id.starts_with("cpl:")
                        || e.path.to_string_lossy().starts_with("ms-settings:")
                        || e.path.exists()
                });
                let mut existing_ids: std::collections::HashSet<String> =
                    self.available.iter().map(|e| e.id.clone()).collect();
                for mut item in scanned {
                    if existing_ids.insert(item.id.clone()) {
                        if let Some(u) = self.config.usage.get(&item.id) {
                            item.use_count = u.count;
                            item.last_used = u.last_used;
                        }
                        if let Some(ov) = self.config.item_overrides.get(&item.id) {
                            if let Some(n) = &ov.name {
                                item.name = n.clone();
                            }
                            if let Some(d) = &ov.description {
                                item.description = d.clone();
                            }
                            if let Some(a) = &ov.args {
                                item.args = if a.is_empty() { None } else { Some(a.clone()) };
                            }
                        }
                        item.aliases = self
                            .config
                            .aliases
                            .get(&item.id)
                            .cloned()
                            .unwrap_or_default();
                        item.pinned = self.config.pinned.contains(&item.id);
                        self.available.push(item);
                    }
                }
                sort_available_entries(&mut self.available);
                save_index_cache(&self.available);
                // Keep the user's place when the fresh index replaces the cached one.
                let keep = (self.view == ActiveView::Available)
                    .then(|| self.filtered_available.get(self.selected_idx))
                    .flatten()
                    .map(|&i| self.available[i].id.clone());
                self.index_rx = None;
                let (row, scroll) = (self.selected_idx, self.scroll_to_selected);
                self.refilter();
                if self.view == ActiveView::Running {
                    self.selected_idx = row;
                    self.scroll_to_selected = scroll;
                } else if let Some(row) = keep.and_then(|id| {
                    self.filtered_available
                        .iter()
                        .position(|&i| self.available[i].id == id)
                }) {
                    self.selected_idx = row;
                }
            } else {
                ctx.request_repaint();
            }
        }
        self.icons.poll(ctx);
        if let Some(choice) = self.folder_pick.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.folder_pick = None;
            if let Some(path) = choice {
                self.open_folder(path, ctx);
            }
        }
        if let Some(folder) = &mut self.folder {
            let mut grew = false;
            let mut done = false;
            if let Some(rx) = &folder.rx {
                loop {
                    match rx.try_recv() {
                        Ok(entry) => {
                            if !folder.items.iter().any(|e| e.id == entry.id) {
                                folder.items.push(entry);
                                grew = true;
                            }
                        }
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(mpsc::TryRecvError::Disconnected) => {
                            done = true;
                            break;
                        }
                    }
                }
            }
            if done {
                folder.rx = None;
            }
            if grew {
                // The list fills in by name while the selection stays put.
                let chosen = folder
                    .filtered
                    .get(self.selected_idx)
                    .map(|&i| folder.items[i].id.clone());
                folder.items.sort_by_cached_key(|e| e.name.to_lowercase());
                let reveal = self.scroll_to_selected;
                self.refilter();
                if self.view == ActiveView::Folder {
                    let row = self.folder.as_ref().and_then(|folder| {
                        let id = chosen?;
                        folder
                            .filtered
                            .iter()
                            .position(|&i| folder.items[i].id == id)
                    });
                    self.selected_idx = row.unwrap_or(0);
                    self.scroll_to_selected = reveal || row.is_some();
                }
            }
        }
        if let Some(item) = self.sharing.poll() {
            self.open_received(item, ctx);
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if !dropped.is_empty() {
            let mut added = false;
            for file in dropped {
                if let Some(path) = file.path {
                    if path.is_dir() {
                        // A folder is looked through rather than added.
                        self.open_folder(path, ctx);
                        continue;
                    }
                    if let Some(entry) =
                        crate::indexer::entry_from_path(&path, "Custom", &self.config)
                    {
                        if !self.config.custom_items.contains(&path) {
                            self.config.custom_items.push(path);
                        }
                        if !self.available.iter().any(|e| e.id == entry.id) {
                            self.available.push(entry);
                            added = true;
                        }
                    }
                }
            }
            if added {
                sort_available_entries(&mut self.available);
                save_config(&self.config);
                // Without a scan at start-up the saved list is all there is.
                save_index_cache(&self.available);
                self.refilter();
                self.switch_view(ActiveView::Available);
            }
        }
        self.handle_keys(ctx);

        if set_scheme(self.config.look.scheme_now()) {
            apply_swivl_theme(ctx);
        }
        let time = ctx.input(|i| i.time);
        if self.config.look.backdrop != crate::model::Backdrop::None && ctx.input(|i| i.focused) {
            // Keeps the backdrop moving; everything else repaints on demand.
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
        let [r, g, b] = self.ambient;
        crate::ui::backdrop::paint(
            &ctx.layer_painter(egui::LayerId::background()),
            ctx.screen_rect(),
            time,
            Color32::from_rgb(r as u8, g as u8, b as u8),
            self.config.look.backdrop,
        );

        if self.config.look.hints {
            egui::TopBottomPanel::bottom("hints")
                .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(20, 0)))
                .exact_height(34.)
                .show_separator_line(false)
                .show(ctx, |ui| self.show_hints(ui));
        }

        let mut focus_tint = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                left: 8,
                right: 8,
                top: 10,
                bottom: if self.config.look.hints { 0 } else { 8 },
            }))
            .show(ctx, |ui| {
                controls::resize(ui);
                ui.spacing_mut().item_spacing = vec2(8., 0.);
                self.show_header(ui, time);
                ui.add_space(8.);
                self.show_search(ui);
                ui.add_space(6.);

                let note = self.launch_error.as_deref().map(|m| (m, true));
                if let Some((message, failed)) = note.or_else(|| self.sharing.note(ctx)) {
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 24.), Sense::hover());
                    ui.painter().text(
                        rect.left_center() + vec2(18., 0.),
                        Align2::LEFT_CENTER,
                        message,
                        font(13.),
                        if failed { ACCENT_RED } else { ACCENT_GREEN },
                    );
                }
                let empty = match self.view {
                    ActiveView::Available => {
                        self.filtered_available.is_empty() && self.index_rx.is_none()
                    }
                    ActiveView::Hidden => {
                        self.filtered_hidden.is_empty() && self.suggested.is_empty()
                    }
                    ActiveView::Suggested => false,
                    ActiveView::Running => self.filtered_running.is_empty(),
                    ActiveView::Folder => self.rows() == 0,
                };
                if empty {
                    self.show_empty(ui, time);
                    return;
                }
                focus_tint = match self.view {
                    ActiveView::Available
                    | ActiveView::Hidden
                    | ActiveView::Suggested
                    | ActiveView::Folder => self.show_available(ui, time),
                    ActiveView::Running => self.show_running(ui),
                };
            });

        // Ease the stage lighting toward whatever is in focus.
        let goal = focus_tint.unwrap_or(match self.view {
            ActiveView::Available => accent_blue(),
            ActiveView::Hidden | ActiveView::Suggested => ACCENT_GOLD,
            ActiveView::Running => accent_violet(),
            ActiveView::Folder => ACCENT_GREEN,
        });
        let k = 1. - (-ctx.input(|i| i.stable_dt).min(0.05) * 4.).exp();
        let mut moving = false;
        for (c, g) in self.ambient.iter_mut().zip([goal.r(), goal.g(), goal.b()]) {
            let step = (g as f32 - *c) * k;
            moving |= step.abs() > 0.05;
            *c += step;
        }
        if moving {
            ctx.request_repaint();
        }

        if let Some(menu) = &mut self.radial {
            let hub = menu.icon.as_deref().and_then(|p| self.icons.get(p));
            match menu.show(ctx, hub) {
                RadialEvent::Open => {}
                RadialEvent::Gone => self.radial = None,
                RadialEvent::Chose(action) => match menu.target.clone() {
                    Target::App(id) => self.act_on_app(&id, action),
                    Target::Window(hwnd) => self.act_on_window(hwnd, action),
                },
            }
        }

        let info = SettingsInfo {
            apps: self.available.len(),
            hidden: self.hidden_ids.len(),
            suggested: self.suggested.len(),
            scanning: self.index_rx.is_some(),
        };
        let asked = self.settings.show(ctx, &mut self.config, &info);
        self.unsaved |= asked.save;
        if self.unsaved && !ctx.input(|i| i.pointer.any_down()) {
            self.unsaved = false;
            controls::set_tips(self.config.look.tooltips);
            save_config(&self.config);
        }
        if asked.deal {
            self.deck_apps.deal();
            self.deck_windows.deal();
            self.scroll_to_selected = true;
        }
        if asked.add_folder {
            self.pick_folder(ctx);
        }
        if asked.share {
            self.open_share();
        }
        if asked.rescan {
            self.rescan();
        }
        if asked.reset {
            self.reset_all();
        }
        if asked.hidden {
            self.switch_view(ActiveView::Hidden);
        }
        if asked.power {
            self.power_modal.toggle();
        }
        if asked.about {
            self.about_modal.toggle();
        }

        self.show_editors(ctx);
        self.sharing.show(ctx);
        self.about_modal.show(
            ctx,
            self.available.len(),
            self.running.len(),
            self.desktops.len(),
        );
        self.power_modal.show(ctx);
        if self.power_modal.take_started() {
            self.tray.hide();
        }
    }
}

impl SwivlApp {
    fn show_header(&mut self, ui: &mut Ui, time: f64) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.style_mut().interaction.selectable_labels = false;
            let hit = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 46.));
            let drag = ui.interact(hit, ui.id().with("title"), Sense::click_and_drag());
            if drag.double_clicked() {
                controls::maximize(&ctx);
            }
            if drag.drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            ui.add_space(6.);
            let (logo, _) = ui.allocate_exact_size(vec2(44., 46.), Sense::hover());
            paint_3d_spinner(ui.painter(), logo.center(), 18., time);
            let (word, _) = ui.allocate_exact_size(vec2(66., 46.), Sense::hover());
            ui.painter().text(
                word.left_center() - vec2(0., 1.),
                Align2::LEFT_CENTER,
                "Swivl",
                font_bold(22.),
                Color32::WHITE,
            );
            ui.add_space(6.);
            if matches!(self.view, ActiveView::Hidden | ActiveView::Suggested) {
                if controls::hidden_badge(
                    ui,
                    Icon::Hidden,
                    "Hidden apps",
                    self.filtered_hidden.len(),
                    ACCENT_GOLD,
                ) {
                    self.switch_view(ActiveView::Available);
                }
            } else if self.view == ActiveView::Folder {
                let name = self
                    .folder
                    .as_ref()
                    .and_then(|f| f.path.file_name())
                    .map_or("Folder".into(), |n| n.to_string_lossy().into_owned());
                if controls::hidden_badge(ui, Icon::Scan, &name, self.rows(), ACCENT_GREEN) {
                    self.close_folder();
                }
            } else {
                let active = (self.view == ActiveView::Running) as usize;
                let counts = [self.filtered_available.len(), self.filtered_running.len()];
                if let Some(i) = controls::view_switch(ui, active, counts) {
                    self.switch_view([ActiveView::Available, ActiveView::Running][i]);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.;
                ui.add_space(4.);
                controls::window_buttons(ui);
                ui.add_space(10.);
                // One key for everything else: it opens the settings panel
                // and stays lit while the panel is out.
                let (key, _) = ui.allocate_exact_size(vec2(36., 36.), Sense::hover());
                let lit = ui.ctx().animate_bool_with_time(
                    ui.id().with("menu_lit"),
                    self.settings.open,
                    0.18,
                );
                if controls::icon_button_lit(ui, key, Icon::Menu, 1., lit) {
                    self.settings.toggle();
                }
                if !self.suggested.is_empty()
                    && matches!(self.view, ActiveView::Available | ActiveView::Running)
                {
                    // A quiet nudge: there is clutter Swivl could put away.
                    let dot = key.right_top() + vec2(-5., 4.);
                    ui.painter().circle_filled(dot, 4.5, bg_deep());
                    ui.painter().circle_filled(dot, 3.2, ACCENT_GOLD);
                }
            });
        });
    }

    /// A well cut into the stage: dark at the top lip, lit along the bottom.
    fn show_search(&mut self, ui: &mut Ui) {
        let (outer, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.), Sense::hover());
        let rect = outer.shrink2(vec2(10., 1.));
        let [r, g, b] = self.ambient;
        let ambient = Color32::from_rgb(r as u8, g as u8, b as u8);
        let typing = !self.query.is_empty();
        let mut well = Slab::new(rect, 15., rgb(7, 10, 18));
        well.top = rgb(3, 5, 10);
        well.bottom = mix(rgb(12, 16, 28), ambient, 0.1);
        well.wash = Some((rect.left_bottom(), 380., fade(ambient, 0.3)));
        well.rim_top = Color32::from_black_alpha(190);
        well.rim_bottom = fade(
            mix(ambient, Color32::WHITE, 0.4),
            if typing { 0.85 } else { 0.5 },
        );
        well.thickness = 0.;
        well.shadow = (0., 0., 0.);
        well.glow = Some(fade(ambient, if typing { 0.22 } else { 0.1 }));
        paint_slab(ui.painter(), &well);

        paint_search_icon(
            ui.painter(),
            rect.left_center() + vec2(25., 0.),
            18.,
            mix(ambient, Color32::WHITE, 0.55),
        );

        // Right side: a way out while typing, otherwise how to summon.
        let mut clear = false;
        let reserved = if typing {
            let x_rect =
                Rect::from_center_size(rect.right_center() - vec2(24., 0.), vec2(26., 26.));
            let resp = ui.interact(x_rect, ui.id().with("clear_search"), Sense::click());
            crate::ui::symbols::paint_close_icon(
                ui.painter(),
                x_rect.center(),
                12.,
                if resp.hovered() {
                    Color32::WHITE
                } else {
                    INK_DIM
                },
            );
            tip(&resp, "Clear search", "Esc");
            clear = resp.clicked();
            let total = self.rows();
            let label = line(
                ui,
                &format!("{total} {}", if total == 1 { "match" } else { "matches" }),
                font(12.),
                INK_FAINT,
                140.,
            );
            let w = label.size().x;
            ui.painter().galley(
                pos2(
                    x_rect.left() - 10. - w,
                    rect.center().y - label.size().y * 0.5,
                ),
                label,
                INK_FAINT,
            );
            60. + w
        } else {
            let label = line(ui, "summon", font(12.), INK_FAINT, 80.);
            let mut x = rect.right() - 16. - label.size().x;
            ui.painter().galley(
                pos2(x, rect.center().y - label.size().y * 0.5 - 0.5),
                label,
                INK_FAINT,
            );
            x -= 2.;
            for key in ["Win", "Ctrl"] {
                let w = (line(ui, key, font_bold(11.), INK, 60.).size().x + 12.).max(22.);
                x -= w + 5.;
                paint_keycap(ui, pos2(x, rect.center().y), key, 0.9);
            }
            rect.right() - x + 10.
        };

        let field = Rect::from_min_max(
            pos2(rect.left() + 48., rect.top() + 4.),
            pos2(rect.right() - reserved, rect.bottom() - 4.),
        );
        let hint = match self.view {
            ActiveView::Available => "Search apps, tools and places",
            ActiveView::Hidden => "Search hidden apps",
            ActiveView::Folder => "Search this folder",
            ActiveView::Suggested => "Search suggestions",
            ActiveView::Running => "Search open windows",
        };
        let mut search_output = ui
            .allocate_new_ui(egui::UiBuilder::new().max_rect(field), |ui| {
                TextEdit::singleline(&mut self.query)
                    .frame(false)
                    .font(font(17.))
                    .text_color(INK)
                    .vertical_align(egui::Align::Center)
                    .hint_text(egui::RichText::new(hint).color(INK_FAINT))
                    .show(ui)
            })
            .inner;
        let search = search_output.response;
        if self.select_all_query {
            self.select_all_query = false;
            if !self.query.is_empty() {
                let len = self.query.chars().count();
                search_output
                    .state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        egui::text::CCursor::new(len),
                    )));
                search_output.state.store(ui.ctx(), search.id);
            }
        }
        if self.alias_editor.is_none()
            && self.rename_editor.is_none()
            && self.item_editor.is_none()
            && self.radial.is_none()
            && !self.power_modal.open
            && !self.about_modal.open
        {
            search.request_focus();
        } else {
            // Keys typed into a dialog must not leak into the query.
            search.surrender_focus();
        }
        if search.changed() {
            self.launch_error = None;
            self.refilter();
        }
        if clear {
            self.query.clear();
            self.refilter();
        }
    }

    fn show_hints(&self, ui: &mut Ui) {
        let rect = ui.max_rect();
        let cy = rect.center().y - 2.;
        let hints: &[(&[&str], &str)] = match self.view {
            ActiveView::Available => &[
                (&["↑", "↓"], "Navigate"),
                (&["Enter"], "Open"),
                (&["F4"], "Menu"),
                (&["Tab"], "Windows"),
                (&["Ctrl", "P"], "Pin"),
                (&["Ctrl", "E"], "Edit"),
                (&["Ctrl", "H"], "Hide"),
                (&["Ctrl", "S"], "Send"),
                (&["Ctrl", "Del"], "Delete"),
                (&["F5"], "Scan"),
                (&["F12"], "Power"),
            ],
            ActiveView::Hidden => &[
                (&["↑", "↓"], "Navigate"),
                (&["Enter"], "Restore"),
                (&["Esc"], "Back to apps"),
            ],
            ActiveView::Folder => &[
                (&["↑", "↓"], "Navigate"),
                (&["Enter"], "Add"),
                (&["Ctrl", "Enter"], "Add all"),
                (&["Ctrl", "S"], "Send"),
                (&["Esc"], "Back to apps"),
            ],
            ActiveView::Suggested => &[
                (&["Enter"], "Hide"),
                (&["Ctrl", "K"], "Keep"),
                (&["Ctrl", "Enter"], "Hide all"),
                (&["Esc"], "Back"),
            ],
            ActiveView::Running => &[
                (&["↑", "↓"], "Navigate"),
                (&["Enter"], "Switch"),
                (&["F4"], "Menu"),
                (&["Tab"], "Apps"),
                (&["Ctrl", "Del"], "Close"),
                (&["F2"], "Rename"),
                (&["Ctrl", "S"], "Send"),
                (&["F5"], "Refresh"),
                (&["F12"], "Power"),
            ],
        };
        let (total, noun) = match self.view {
            ActiveView::Available => (self.filtered_available.len(), "apps"),
            ActiveView::Hidden => (self.filtered_hidden.len(), "hidden"),
            ActiveView::Suggested => (self.filtered_suggested.len(), "suggested"),
            ActiveView::Running => (self.filtered_running.len(), "windows"),
            ActiveView::Folder => (self.rows(), "to add"),
        };
        let place = if self.index_rx.is_some() && !self.available.is_empty() {
            "Refreshing apps…".to_string()
        } else if total == 0 {
            String::new()
        } else {
            format!("{} of {total} {noun}", self.selected_idx + 1)
        };
        let place = line(ui, &place, font(11.5), INK_FAINT, 200.);
        let limit = rect.right() - place.size().x - 24.;
        ui.painter().galley(
            pos2(rect.right() - place.size().x, cy - place.size().y * 0.5),
            place,
            INK_FAINT,
        );
        let mut x = rect.left();
        for (keys, label) in hints {
            let label = line(ui, label, font(11.5), INK_DIM, 120.);
            let need: f32 = keys.len() as f32 * 30. + label.size().x + 20.;
            if x + need > limit {
                break;
            }
            for key in *keys {
                x += paint_keycap(ui, pos2(x, cy), key, 0.85) + 3.;
            }
            x += 3.;
            let w = label.size().x;
            ui.painter()
                .galley(pos2(x, cy - label.size().y * 0.5 - 0.5), label, INK_DIM);
            x += w + 18.;
        }
    }

    fn show_empty(&self, ui: &mut Ui, time: f64) {
        let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let center = rect.center() - vec2(0., 40.);
        paint_radial_glow(ui.painter(), center, 120., fade(neutral_tint(), 0.12));
        paint_3d_spinner(ui.painter(), center, 30., time * 0.35);
        let looking = self.folder.as_ref().is_some_and(|f| f.rx.is_some());
        let (title, hint) = if self.view == ActiveView::Folder && looking {
            ("Looking for programs…".to_string(), "")
        } else if self.query.is_empty() && self.view == ActiveView::Folder {
            // A list from elsewhere may name programs this computer does not have.
            let sent = self.folder.as_ref().is_some_and(|f| f.from.is_some());
            let title = if sent {
                "Every program sent is already in Swivl, or not on this computer"
            } else {
                "Everything here is already in Swivl"
            };
            (title.to_string(), "returns to your apps")
        } else if self.query.is_empty() && self.view == ActiveView::Hidden {
            ("Nothing is hidden".to_string(), "returns to your apps")
        } else if self.query.is_empty() {
            ("Nothing here yet".to_string(), "")
        } else {
            (
                format!("No matches for “{}”", self.query.trim()),
                "clears the search",
            )
        };
        let title = line(ui, &title, font_bold(18.), INK, rect.width() - 80.);
        ui.painter().galley(
            pos2(center.x - title.size().x * 0.5, center.y + 54.),
            title,
            INK,
        );
        if !hint.is_empty() {
            let label = line(ui, hint, font(12.5), INK_DIM, 200.);
            let x = center.x - (label.size().x + 40.) * 0.5;
            let w = paint_keycap(ui, pos2(x, center.y + 98.), "Esc", 1.);
            ui.painter().galley(
                pos2(x + w + 7., center.y + 98. - label.size().y * 0.5),
                label,
                INK_DIM,
            );
        }
    }

    fn show_available(&mut self, ui: &mut Ui, time: f64) -> Option<Color32> {
        if self.available.is_empty() && self.index_rx.is_some() {
            let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
            let center = rect.center() - vec2(0., 34.);
            paint_radial_glow(ui.painter(), center, 150., fade(accent_cyan(), 0.14));
            paint_3d_spinner(ui.painter(), center, 38., time);
            ui.painter().text(
                center + vec2(0., 68.),
                Align2::CENTER_CENTER,
                "Finding your apps, tools and places",
                font_bold(16.),
                INK,
            );
            ui.painter().text(
                center + vec2(0., 92.),
                Align2::CENTER_CENTER,
                "Only this once. Next launch is instant.",
                font(12.5),
                INK_DIM,
            );
            return None;
        }

        let hidden_view = self.view == ActiveView::Hidden;
        let review = self.view == ActiveView::Suggested;
        if (hidden_view || review) && !self.suggested.is_empty() && self.show_suggestion(ui) {
            // The lists changed under us; the next frame lays them out afresh.
            ui.ctx().request_repaint();
            return None;
        }
        let folder_view = self.view == ActiveView::Folder;
        if folder_view && self.show_folder_banner(ui) {
            ui.ctx().request_repaint();
            return None;
        }
        let total = self.rows();
        let selected = self.selected_idx;
        let reveal = std::mem::take(&mut self.scroll_to_selected);
        let scale = ui.ctx().pixels_per_point();
        let stage = self.stage();
        let mut clicked_row: Option<usize> = None;
        let mut launch_row: Option<usize> = None;
        let mut menu_row: Option<(usize, Rect)> = None;
        let mut focus_tint = None;
        // In a folder every program says which kind it is.
        let chips_for = |item: &AppEntry| {
            let mut chips = app_chips(item);
            if folder_view && item.kind == ItemKind::Executable && !item.is_console {
                chips.insert(0, Chip::new("GUI", accent_blue()));
            }
            chips
        };
        let enter_hint = if folder_view {
            "Add"
        } else if hidden_view {
            "Restore"
        } else if review {
            "Hide"
        } else {
            "Open"
        };

        let (available, filtered) = match &self.folder {
            Some(folder) if folder_view => (&folder.items, &folder.filtered),
            _ => (
                &self.available,
                if hidden_view {
                    &self.filtered_hidden
                } else if review {
                    &self.filtered_suggested
                } else {
                    &self.filtered_available
                },
            ),
        };
        let icons = &mut self.icons;
        self.deck_apps
            .show(ui, stage, total, selected, reveal, |ui, slot| {
                let Some(item) = filtered.get(slot.row).map(|&i| &available[i]) else {
                    return;
                };
                let source = icon_source(item);
                icons.request(&source, scale);
                let chips = chips_for(item);
                let detail = if slot.hero > 0.05 {
                    detail_for(item)
                } else {
                    String::new()
                };
                let out = show_card(
                    ui,
                    slot,
                    &CardModel {
                        icon: icons.get(&source),
                        title: &item.name,
                        subtitle: subtitle_for(item),
                        detail: &detail,
                        chips: &chips,
                        pinned: item.pinned,
                        enter_hint,
                    },
                );
                if slot.selected {
                    focus_tint = Some(out.tint);
                }
                // A click selects; a click on the selection opens it.
                if out.response.secondary_clicked() {
                    menu_row = Some((slot.row, slot.hit));
                } else if out.response.clicked() {
                    if slot.selected {
                        launch_row = Some(slot.row);
                    } else {
                        clicked_row = Some(slot.row);
                    }
                }
            });
        if stage.reserve > 0. {
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), stage.reserve), Sense::hover());
            if let Some(item) = filtered.get(selected).map(|&i| &available[i]) {
                show_plate(
                    ui,
                    plate_rect(rect),
                    &CardModel {
                        icon: icons.get(&icon_source(item)),
                        title: &item.name,
                        subtitle: subtitle_for(item),
                        detail: &detail_for(item),
                        chips: &chips_for(item),
                        pinned: item.pinned,
                        enter_hint,
                    },
                );
            }
        }

        if let Some(row) = clicked_row {
            self.selected_idx = row;
            self.scroll_to_selected = true;
        }
        if let Some(row) = launch_row {
            self.selected_idx = row;
            if folder_view {
                self.add_from_folder(Some(row));
            } else if hidden_view || review {
                if let Some(id) = self.selected_app().map(|a| a.id.clone()) {
                    self.set_hidden(&id, review);
                }
            } else {
                self.launch_available_by_filtered_idx(row);
            }
        }
        if let Some((row, card)) = menu_row {
            self.open_menu(row, card, false);
        }
        focus_tint
    }

    /// What the folder holds and the way to take all of it. Returns true
    /// when the click changed the list, so this frame must not lay it out.
    fn show_folder_banner(&mut self, ui: &mut Ui) -> bool {
        let Some(folder) = &self.folder else {
            return false;
        };
        let (outer, _) = ui.allocate_exact_size(vec2(ui.available_width(), 64.), Sense::hover());
        let rect = outer.shrink2(vec2(12., 3.));
        let mut slab = Slab::new(rect, 14., mix(rgb(24, 28, 40), ACCENT_GREEN, 0.1));
        slab.wash = Some((rect.left_center(), 420., fade(ACCENT_GREEN, 0.3)));
        slab.rim_top = mix(Color32::from_white_alpha(60), ACCENT_GREEN, 0.5);
        slab.rim_bottom = fade(ACCENT_GREEN, 0.35);
        slab.thickness = 3.;
        paint_slab(ui.painter(), &slab);

        let shown = folder.filtered.iter().map(|&i| &folder.items[i]);
        let n = shown.clone().count();
        let programs = shown.clone().filter(|e| e.kind == ItemKind::Executable);
        let console = programs.clone().filter(|e| e.is_console).count();
        let gui = programs.count() - console;
        let scripts = n - gui - console;
        let mut kinds = vec![format!("{gui} GUI"), format!("{console} console")];
        if scripts > 0 {
            kinds.push(format!(
                "{scripts} script{}",
                if scripts == 1 { "" } else { "s" }
            ));
        }
        let title = format!(
            "{n} program{} here {} not in Swivl",
            if n == 1 { "" } else { "s" },
            if n == 1 { "is" } else { "are" },
        );
        let sub = format!(
            "{}  ·  {}{}",
            match &folder.from {
                Some(item) => format!("Sent by {}", item.from),
                None => folder.path.display().to_string(),
            },
            kinds.join(", "),
            if folder.rx.is_some() {
                "  ·  still looking…"
            } else {
                ""
            },
        );
        let back = folder.from.as_ref().and_then(|item| item.origin.as_ref());
        let back = back.map(|origin| origin.sender_name());
        let buttons = if back.is_some() { 250. } else { 130. };
        let title = line(
            ui,
            &title,
            font_bold(15.),
            Color32::WHITE,
            rect.width() - buttons - 40.,
        );
        let sub = line(ui, &sub, font(12.), INK_DIM, rect.width() - buttons - 40.);
        ui.painter()
            .galley(rect.left_top() + vec2(18., 9.), title, INK);
        ui.painter()
            .galley(rect.left_top() + vec2(18., 31.), sub, INK_DIM);

        let area = Rect::from_min_max(
            pos2(rect.right() - buttons, rect.top()),
            pos2(rect.right() - 12., rect.bottom()),
        );
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(area)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        let all = controls::glass_button(&mut row, "Add all", 104., ACCENT_GREEN);
        tip(&all, "Add every program listed here", "Ctrl+Enter");
        if all.clicked() {
            self.add_from_folder(None);
            return true;
        }
        if let Some(sender) = back {
            let back = controls::glass_button(&mut row, "Send back", 104., accent_cyan());
            tip(&back, &format!("Return the list to {sender}"), "Ctrl+S");
            if back.clicked() {
                self.sharing.send_back(ui.ctx());
            }
        }
        false
    }

    /// Ask for a folder, on a thread of its own: the chooser blocks.
    fn pick_folder(&mut self, ctx: &egui::Context) {
        if self.folder_pick.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(crate::windows_os::pick::pick_folder());
            ctx.request_repaint();
        });
        self.folder_pick = Some(rx);
    }

    /// Show the programs in `path` that are not in the list. The folder is
    /// read on a worker; the view fills in when it reports.
    fn open_folder(&mut self, path: PathBuf, ctx: &egui::Context) {
        let known: std::collections::HashSet<String> =
            self.available.iter().map(|e| e.id.clone()).collect();
        let (tx, rx) = mpsc::channel();
        let (config, dir, ctx) = (self.config.clone(), path.clone(), ctx.clone());
        thread::spawn(move || {
            crate::indexer::programs_in_folder(&dir, &config, &known, |entry| {
                let _ = tx.send(entry);
                ctx.request_repaint();
            });
            // Dropping the sender tells the view the folder is done.
            drop(tx);
            ctx.request_repaint();
        });
        self.folder = Some(FolderFinds {
            path,
            items: Vec::new(),
            filtered: Vec::new(),
            rx: Some(rx),
            from: None,
        });
        self.query.clear();
        self.settings.open = false;
        self.switch_view(ActiveView::Folder);
    }

    /// Show the programs of a list another program sent. Those Swivl has already are left out,
    /// and nothing is added until it is chosen.
    fn open_received(&mut self, item: Received, ctx: &egui::Context) {
        if item.paths.is_empty() {
            return;
        }
        let mut known: std::collections::HashSet<String> =
            self.available.iter().map(|e| e.id.clone()).collect();
        let (tx, rx) = mpsc::channel();
        let (config, paths, ctx) = (self.config.clone(), item.paths.clone(), ctx.clone());
        thread::spawn(move || {
            for path in paths {
                let found = crate::indexer::entry_from_path(&path, "Custom", &config);
                if let Some(entry) = found.filter(|e| known.insert(e.id.clone())) {
                    let _ = tx.send(entry);
                    ctx.request_repaint();
                }
            }
            drop(tx);
            ctx.request_repaint();
        });
        self.folder = Some(FolderFinds {
            path: PathBuf::from(&item.title),
            items: Vec::new(),
            filtered: Vec::new(),
            rx: Some(rx),
            from: Some(item),
        });
        self.query.clear();
        self.settings.open = false;
        self.about_modal.open = false;
        self.power_modal.open = false;
        self.switch_view(ActiveView::Folder);
    }

    /// Send to…: what the view shows, the selected card first.
    fn open_share(&mut self) {
        let mut offers = Vec::new();
        let received = self.sharing.received.as_ref().map(Offer::received);
        let apps = self
            .available
            .iter()
            .filter(|a| !self.hidden_ids.contains(&a.id));
        match self.view {
            ActiveView::Running => {
                if let Some(&i) = self.filtered_running.get(self.selected_idx) {
                    let w = &self.running[i];
                    if let Some(exe) = &w.exe_path {
                        offers.push(Offer::icon(&w.app_name, exe.clone()));
                    }
                }
                if !self.running.is_empty() {
                    offers.push(Offer::windows(self.running.iter()));
                }
                offers.extend(received);
            }
            ActiveView::Folder => {
                offers.extend(received);
                offers.extend(Offer::apps(apps));
            }
            _ => {
                if let Some(app) = self.selected_app() {
                    offers.push(Offer::icon(&app.name, icon_source(app)));
                    offers.push(Offer::app(app));
                }
                if !self.available.is_empty() {
                    offers.extend(Offer::apps(apps));
                }
                offers.extend(received);
            }
        }
        self.settings.open = false;
        self.sharing.open(offers);
    }

    fn close_folder(&mut self) {
        self.folder = None;
        self.switch_view(ActiveView::Available);
    }

    /// Add the find in `row` to the apps, or with `None` every find showing.
    /// What is added leaves the folder's list.
    fn add_from_folder(&mut self, row: Option<usize>) {
        let Some(folder) = &mut self.folder else {
            return;
        };
        let mut picked: Vec<usize> = match row {
            Some(row) => folder.filtered.get(row).copied().into_iter().collect(),
            None => folder.filtered.clone(),
        };
        if picked.is_empty() {
            return;
        }
        // Highest first, so taking one out does not move the others.
        picked.sort_unstable_by(|a, b| b.cmp(a));
        for i in picked {
            let entry = folder.items.remove(i);
            if !self.config.custom_items.contains(&entry.path) {
                self.config.custom_items.push(entry.path.clone());
            }
            if !self.available.iter().any(|e| e.id == entry.id) {
                self.available.push(entry);
            }
        }
        sort_available_entries(&mut self.available);
        save_config(&self.config);
        save_index_cache(&self.available);
        let keep = self.selected_idx;
        self.refilter_keep_row(keep, true);
    }

    /// Offer to put away Start Menu filler. Nothing is hidden until accepted.
    /// Returns true when the click changed which list is showing or what it
    /// holds, so the caller must not lay out this frame's list.
    fn show_suggestion(&mut self, ui: &mut Ui) -> bool {
        let (outer, _) = ui.allocate_exact_size(vec2(ui.available_width(), 64.), Sense::hover());
        let rect = outer.shrink2(vec2(12., 3.));
        let mut slab = Slab::new(rect, 14., mix(rgb(24, 28, 40), ACCENT_GOLD, 0.1));
        slab.wash = Some((rect.left_center(), 420., fade(ACCENT_GOLD, 0.3)));
        slab.rim_top = mix(Color32::from_white_alpha(60), ACCENT_GOLD, 0.5);
        slab.rim_bottom = fade(ACCENT_GOLD, 0.35);
        slab.thickness = 3.;
        paint_slab(ui.painter(), &slab);

        let n = self.suggested.len();
        let review = self.view == ActiveView::Suggested;
        let buttons = if review { 220. } else { 320. };
        let noun = if n == 1 { "app" } else { "apps" };
        let (title, sub) =
            if review {
                (
                    format!("Reviewing {n} suggested {noun}"),
                    "Enter hides one, Ctrl+K keeps one, Ctrl+Enter hides all that remain.",
                )
            } else {
                (
                format!("{n} {noun} look{} like clutter", if n == 1 { "s" } else { "" }),
                "Uninstallers, readmes, licenses and help links. Hidden apps can be restored here.",
            )
            };
        let title = line(
            ui,
            &title,
            font_bold(15.),
            Color32::WHITE,
            rect.width() - buttons - 40.,
        );
        let sub = line(ui, sub, font(12.), INK_DIM, rect.width() - buttons - 40.);
        ui.painter()
            .galley(rect.left_top() + vec2(18., 9.), title, INK);
        ui.painter()
            .galley(rect.left_top() + vec2(18., 31.), sub, INK_DIM);

        let area = Rect::from_min_max(
            pos2(rect.right() - buttons, rect.top()),
            pos2(rect.right() - 12., rect.bottom()),
        );
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(area)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        row.spacing_mut().item_spacing.x = 8.;
        if !review {
            let look = controls::glass_button(&mut row, "Review", 92., ACCENT_GOLD);
            tip(&look, "Go through the suggestions one by one", "Ctrl+R");
            if look.clicked() {
                self.switch_view(ActiveView::Suggested);
                return true;
            }
        }
        let accent = if review { ACCENT_GOLD } else { INK_FAINT };
        let hide = controls::glass_button(&mut row, "Hide all", 92., accent);
        tip(&hide, "Hide every suggested app", "Ctrl+Enter");
        let keep = controls::glass_button(&mut row, "Keep all", 92., INK_FAINT);
        tip(&keep, "Keep them and stop suggesting", "Click");
        if hide.clicked() {
            self.resolve_suggestions(true);
            return true;
        } else if keep.clicked() {
            self.resolve_suggestions(false);
            return true;
        }
        false
    }

    fn show_running(&mut self, ui: &mut Ui) -> Option<Color32> {
        if self.desktops.len() > 1 {
            ui.horizontal(|ui| {
                ui.add_space(12.);
                for d in &self.desktops {
                    paint_desktop_tile(ui, d);
                }
            });
            ui.add_space(4.);
        }

        let total = self.filtered_running.len();
        let selected = self.selected_idx;
        let reveal = std::mem::take(&mut self.scroll_to_selected);
        let scale = ui.ctx().pixels_per_point();
        let many_desktops = self.desktops.len() > 1;
        let stage = self.stage();
        let mut to_focus: Option<isize> = None;
        let mut clicked_row: Option<usize> = None;
        let mut menu_row: Option<(usize, Rect)> = None;
        let mut focus_tint = None;

        let (running, filtered, icons) = (&self.running, &self.filtered_running, &mut self.icons);
        self.deck_windows
            .show(ui, stage, total, selected, reveal, |ui, slot| {
                let w = &running[filtered[slot.row]];
                if let Some(exe) = &w.exe_path {
                    icons.request(exe, scale);
                }
                let words = window_words(w, many_desktops);
                let out = show_card(
                    ui,
                    slot,
                    &CardModel {
                        icon: w.exe_path.as_deref().and_then(|p| icons.get(p)),
                        title: &words.title,
                        subtitle: &words.subtitle,
                        detail: if slot.hero > 0.05 { &words.detail } else { "" },
                        chips: &words.chips,
                        pinned: false,
                        enter_hint: "Switch",
                    },
                );
                if slot.selected {
                    focus_tint = Some(out.tint);
                }
                if out.response.secondary_clicked() {
                    menu_row = Some((slot.row, slot.hit));
                } else if out.response.clicked() {
                    if slot.selected {
                        to_focus = Some(w.hwnd);
                    } else {
                        clicked_row = Some(slot.row);
                    }
                }
            });
        if stage.reserve > 0. {
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), stage.reserve), Sense::hover());
            if let Some(w) = filtered.get(selected).map(|&i| &running[i]) {
                let words = window_words(w, many_desktops);
                show_plate(
                    ui,
                    plate_rect(rect),
                    &CardModel {
                        icon: w.exe_path.as_deref().and_then(|p| icons.get(p)),
                        title: &words.title,
                        subtitle: &words.subtitle,
                        detail: &words.detail,
                        chips: &words.chips,
                        pinned: false,
                        enter_hint: "Switch",
                    },
                );
            }
        }

        if let Some(row) = clicked_row {
            self.selected_idx = row;
            self.scroll_to_selected = true;
        }
        if let Some(hwnd) = to_focus {
            if focus_window(hwnd) {
                self.tray.hide();
            }
        }
        if let Some((row, card)) = menu_row {
            self.open_menu(row, card, false);
        }
        focus_tint
    }

    fn show_editors(&mut self, ctx: &egui::Context) {
        if let Some((id, mut name, mut desc, mut args)) = self.item_editor.take() {
            let mut keep = true;
            let screen = ctx.screen_rect();
            egui::Area::new(egui::Id::new("swivl_edit_scrim"))
                .order(egui::Order::Middle)
                .fixed_pos(screen.min)
                .show(ctx, |ui| {
                    let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                    ui.painter().rect_filled(
                        rect,
                        0.0,
                        Color32::from_rgba_unmultiplied(4, 7, 14, 185),
                    );
                    if resp.clicked() {
                        keep = false;
                    }
                });

            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                keep = false;
            }
            let enter_save = ctx.input(|i| i.key_pressed(Key::Enter));

            egui::Area::new(egui::Id::new("swivl_edit_card"))
                .order(egui::Order::Foreground)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(rgb(16, 20, 34))
                        .stroke(egui::Stroke::new(
                            1.2_f32,
                            Color32::from_rgba_unmultiplied(
                                accent_cyan().r(),
                                accent_cyan().g(),
                                accent_cyan().b(),
                                120,
                            ),
                        ))
                        .corner_radius(egui::CornerRadius::same(16))
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 14],
                            blur: 36,
                            spread: 4,
                            color: Color32::from_rgba_unmultiplied(0, 0, 0, 205),
                        })
                        .inner_margin(egui::Margin::symmetric(24, 20))
                        .show(ui, |ui| {
                            ui.set_width(420.0);
                            ui.label(
                                egui::RichText::new("EDIT ITEM")
                                    .size(16.0)
                                    .strong()
                                    .color(Color32::WHITE),
                            );
                            ui.label(
                                egui::RichText::new(
                                    "Customize title, description, and launch parameters",
                                )
                                .size(11.5)
                                .color(INK_FAINT),
                            );
                            ui.add_space(12.0);

                            for (idx, (label, val)) in [
                                ("TITLE", &mut name),
                                ("DESCRIPTION", &mut desc),
                                ("PARAMETERS (ARGS)", &mut args),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                ui.label(
                                    egui::RichText::new(label)
                                        .size(10.5)
                                        .strong()
                                        .color(accent_cyan()),
                                );
                                ui.add_space(3.0);
                                egui::Frame::new()
                                    .fill(rgb(10, 13, 23))
                                    .stroke(egui::Stroke::new(
                                        1.0_f32,
                                        Color32::from_rgba_unmultiplied(110, 150, 220, 80),
                                    ))
                                    .corner_radius(egui::CornerRadius::same(8))
                                    .inner_margin(egui::Margin::symmetric(10, 6))
                                    .show(ui, |ui| {
                                        let mut out = TextEdit::singleline(val)
                                            .frame(false)
                                            .font(font(13.5))
                                            .text_color(INK)
                                            .desired_width(ui.available_width())
                                            .show(ui);
                                        let focus_now = idx == 0 && self.edit_focus_title;
                                        if focus_now {
                                            out.response.request_focus();
                                            self.edit_focus_title = false;
                                        }
                                        if (focus_now || out.response.gained_focus())
                                            && !val.is_empty()
                                        {
                                            let len = val.chars().count();
                                            out.state.cursor.set_char_range(Some(
                                                egui::text::CCursorRange::two(
                                                    egui::text::CCursor::new(0),
                                                    egui::text::CCursor::new(len),
                                                ),
                                            ));
                                            out.state.store(ui.ctx(), out.response.id);
                                        }
                                    });
                                ui.add_space(8.0);
                            }

                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                let (save_rect, _) =
                                    ui.allocate_exact_size(vec2(36., 36.), Sense::hover());
                                let save_clicked =
                                    controls::icon_button_at(ui, save_rect, Icon::Keep, 1.);

                                ui.add_space(8.0);
                                let (cancel_rect, _) =
                                    ui.allocate_exact_size(vec2(36., 36.), Sense::hover());
                                let cancel_clicked =
                                    controls::icon_button_at(ui, cancel_rect, Icon::Dismiss, 1.);

                                if save_clicked || enter_save {
                                    let ov = crate::model::ItemOverride {
                                        name: (!name.trim().is_empty())
                                            .then(|| name.trim().to_string()),
                                        description: Some(desc.trim().to_string()),
                                        args: Some(args.trim().to_string()),
                                    };
                                    self.config.item_overrides.insert(id.clone(), ov);
                                    for item in &mut self.available {
                                        if item.id == id {
                                            if !name.trim().is_empty() {
                                                item.name = name.trim().to_string();
                                            }
                                            item.description = desc.trim().to_string();
                                            item.args = (!args.trim().is_empty())
                                                .then(|| args.trim().to_string());
                                        }
                                    }
                                    save_config(&self.config);
                                    save_index_cache(&self.available);
                                    self.refilter();
                                    if let Some(pos) = self
                                        .filtered_available
                                        .iter()
                                        .position(|&i| self.available[i].id == id)
                                    {
                                        self.selected_idx = pos;
                                        self.scroll_to_selected = true;
                                    }
                                    keep = false;
                                }
                                if cancel_clicked {
                                    keep = false;
                                }
                            });
                        });
                });
            if keep {
                self.item_editor = Some((id, name, desc, args));
            }
        }
        if let Some((id, mut text)) = self.alias_editor.take() {
            let name = self
                .available
                .iter()
                .find(|a| a.id == id)
                .map_or("this app", |a| a.name.as_str());
            match edit_modal(
                ctx,
                "Launch aliases",
                &format!("Extra names that find {name}. Separate with commas."),
                accent_cyan(),
                &mut text,
            ) {
                Some(true) => {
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
                }
                Some(false) => {}
                None => self.alias_editor = Some((id, text)),
            }
        }

        if let Some((key, mut text)) = self.rename_editor.take() {
            match edit_modal(
                ctx,
                "Name this window",
                "A label of your own. Leave it empty to restore the real title.",
                accent_violet(),
                &mut text,
            ) {
                Some(true) => {
                    if text.trim().is_empty() {
                        self.config.window_names.remove(&key);
                    } else {
                        self.config
                            .window_names
                            .insert(key.clone(), text.trim().to_string());
                    }
                    save_config(&self.config);
                    self.refresh_running();
                }
                Some(false) => {}
                None => self.rename_editor = Some((key, text)),
            }
        }
    }
}

/// A small glass dialog with one text field. `Some(true)` saves,
/// `Some(false)` cancels, `None` keeps editing.
fn edit_modal(
    ctx: &egui::Context,
    title: &str,
    blurb: &str,
    accent: Color32,
    text: &mut String,
) -> Option<bool> {
    let mut result = None;
    if ctx.input(|i| i.key_pressed(Key::Enter)) {
        result = Some(true);
    }
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        result = Some(false);
    }
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("swivl_edit_scrim"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, 0., Color32::from_rgba_unmultiplied(3, 5, 10, 190));
            if resp.clicked() {
                result = Some(false);
            }
        });
    egui::Area::new(egui::Id::new("swivl_edit_card"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0., -40.))
        .show(ctx, |ui| {
            panel_frame(accent)
                .inner_margin(egui::Margin::symmetric(24, 20))
                .show(ui, |ui| {
                    ui.set_width(400.);
                    ui.label(
                        egui::RichText::new(title)
                            .font(font_bold(20.))
                            .color(Color32::WHITE),
                    );
                    ui.add_space(2.);
                    ui.label(egui::RichText::new(blurb).font(font(12.5)).color(INK_DIM));
                    ui.add_space(14.);
                    egui::Frame::new()
                        .fill(rgb(5, 7, 13))
                        .stroke(egui::Stroke::new(1.0_f32, fade(accent, 0.55)))
                        .corner_radius(11)
                        .inner_margin(egui::Margin::symmetric(12, 9))
                        .show(ui, |ui| {
                            ui.add(
                                TextEdit::singleline(text)
                                    .frame(false)
                                    .font(font(16.))
                                    .text_color(INK)
                                    .desired_width(f32::INFINITY),
                            )
                            .request_focus();
                        });
                    ui.add_space(16.);
                    let (row, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 22.), Sense::hover());
                    let mut x = row.left();
                    for (key, label) in [("Enter", "Save"), ("Esc", "Cancel")] {
                        x += paint_keycap(ui, pos2(x, row.center().y), key, 1.) + 6.;
                        let label = line(ui, label, font(12.), INK_DIM, 80.);
                        let w = label.size().x;
                        ui.painter().galley(
                            pos2(x, row.center().y - label.size().y * 0.5 - 0.5),
                            label,
                            INK_DIM,
                        );
                        x += w + 18.;
                    }
                });
        });
    result
}

/// A virtual desktop as a miniature screen; the current one is lit.
fn paint_desktop_tile(ui: &mut Ui, d: &VirtualDesktopInfo) {
    let name = line(ui, &d.name, font_bold(12.5), INK, 150.);
    let count = line(ui, &d.window_count.to_string(), font(11.5), INK_DIM, 40.);
    let width = 44. + name.size().x + 8. + count.size().x + 12.;
    let (rect, _) = ui.allocate_exact_size(vec2(width, 34.), Sense::hover());
    let rect = rect.shrink2(vec2(0., 2.));
    let accent = if d.is_current {
        accent_cyan()
    } else {
        INK_FAINT
    };
    let on = if d.is_current { 1. } else { 0. };
    let mut slab = Slab::new(rect, 10., mix(rgb(20, 26, 41), accent, 0.03 + 0.19 * on));
    slab.rim_top = mix(Color32::from_white_alpha(46), accent, 0.1 + 0.6 * on);
    slab.rim_bottom = fade(accent, 0.12 + 0.38 * on);
    slab.glow = d.is_current.then(|| fade(accent, 0.2));
    paint_slab(ui.painter(), &slab);

    let p = ui.painter();
    let screen = Rect::from_center_size(rect.left_center() + vec2(22., -1.5), vec2(20., 13.));
    p.rect_filled(screen, 2.5, fade(accent, 0.16 + 0.34 * on));
    p.rect_stroke(
        screen,
        2.5,
        egui::Stroke::new(1.2_f32, accent),
        egui::StrokeKind::Inside,
    );
    p.line_segment(
        [
            screen.center_bottom() + vec2(-4., 3.5),
            screen.center_bottom() + vec2(4., 3.5),
        ],
        egui::Stroke::new(1.4_f32, accent),
    );
    let name_w = name.size().x;
    p.galley(
        pos2(
            rect.left() + 40.,
            rect.center().y - name.size().y * 0.5 - 0.5,
        ),
        name,
        INK,
    );
    p.galley(
        pos2(
            rect.left() + 40. + name_w + 8.,
            rect.center().y - count.size().y * 0.5,
        ),
        count,
        INK_DIM,
    );
}

#[test]
fn artwork_comes_from_what_an_entry_opens() {
    let entry = |kind, path: &str, args: Option<&str>, dir: Option<&str>| AppEntry {
        id: String::new(),
        name: String::new(),
        description: String::new(),
        path: path.into(),
        args: args.map(str::to_string),
        working_dir: dir.map(PathBuf::from),
        source: String::new(),
        kind,
        is_console: false,
        aliases: Vec::new(),
        pinned: false,
        use_count: 0,
        last_used: 0,
    };
    let place = entry(
        ItemKind::Location,
        "dirtle.exe",
        Some("\"C:\\Users\""),
        Some("C:\\Users"),
    );
    assert_eq!(icon_source(&place), PathBuf::from("C:\\Users"));
    let msc = entry(ItemKind::WinXLocation, "mmc.exe", Some("devmgmt.msc"), None);
    assert_eq!(icon_source(&msc), PathBuf::from("devmgmt.msc"));
    let app = entry(ItemKind::Executable, "C:\\a.exe", Some("--flag"), None);
    assert_eq!(icon_source(&app), PathBuf::from("C:\\a.exe"));
}

#[test]
fn bare_program_paths_become_names() {
    assert_eq!(tidy_title("C:\\WINDOWS\\System32\\cmd.exe"), "Cmd");
    assert_eq!(
        tidy_title("Administrator: C:\\Windows\\system32\\cmd.exe"),
        "Administrator: Cmd"
    );
    assert_eq!(
        tidy_title("C:\\prj\\start - File Explorer"),
        "C:\\prj\\start - File Explorer"
    );
    assert_eq!(tidy_title("notes.exe"), "notes.exe");
    assert_eq!(tidy_title("Swivl — Claude"), "Swivl — Claude");
}

#[test]
fn dropped_apps_are_added_to_a_list_that_lacks_them() {
    let exe = std::env::current_exe().expect("the test's own program");
    let config = UserConfig {
        custom_items: vec![exe],
        ..Default::default()
    };
    let mut entries = Vec::new();
    assert!(add_custom_items(&mut entries, &config));
    assert_eq!(entries.len(), 1);
    // Already there: nothing is added twice.
    assert!(!add_custom_items(&mut entries, &config));
    assert_eq!(entries.len(), 1);
}
