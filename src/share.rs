//! "Send to…" and "Send back": the list of apps, the open windows, an app's details or its icon
//! go to another program, and a list of programs that arrives here is shown so its programs can be
//! added. Nothing that arrives is started or added by itself.
//!
//! Uses the shared `kit-handoff` contract. Files, icons and other programs are only touched on
//! worker threads.

use crate::model::{AppEntry, RunningEntry};
use crate::ui::controls;
use crate::ui::theme::*;
use egui::{pos2, vec2, Align2, Color32, Key, Modifiers, RichText, Sense, TextEdit};
use kit_handoff::registry::{app_label, is_wired, targets_for};
use kit_handoff::transport::{self, InboundPackage, InboxWatcher, OriginLink, OutboundRequest};
use kit_handoff::{lifecycle, staging_root, PayloadKind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

pub const APP: &str = "swivl";
/// How long a result stays on screen.
const NOTE_FOR: Duration = Duration::from_secs(8);

/// Something another program sent, kept so it can go on or back.
#[derive(Clone)]
pub struct Received {
    pub title: String,
    pub from: String,
    pub kind: PayloadKind,
    pub format: String,
    pub bytes: Vec<u8>,
    pub origin: Option<OriginLink>,
    /// The programs it names, whether or not they are on this computer.
    pub paths: Vec<PathBuf>,
}

impl Received {
    fn new(package: &InboundPackage) -> Self {
        let m = &package.manifest;
        let text = String::from_utf8_lossy(&package.bytes);
        Self {
            title: match m.title.trim() {
                "" => "Shared list".into(),
                title => title.into(),
            },
            from: app_label(&m.sender),
            kind: m.payload_kind,
            format: m.payload_format.clone(),
            bytes: package.bytes.clone(),
            origin: package.origin.clone(),
            paths: program_paths(&text),
        }
    }
}

#[derive(Clone)]
pub enum Source {
    Bytes(Vec<u8>),
    /// The artwork of this file, read when it is sent.
    Icon(PathBuf),
}

/// One thing the picker can send.
#[derive(Clone)]
pub struct Offer {
    pub label: String,
    pub title: String,
    pub kind: PayloadKind,
    pub format: String,
    pub source: Source,
}

impl Offer {
    fn new(label: &str, title: &str, kind: PayloadKind, format: &str, source: Source) -> Self {
        Self {
            label: label.into(),
            title: title.into(),
            kind,
            format: format.into(),
            source,
        }
    }

    fn text(label: &str, title: &str, text: String) -> Self {
        let source = Source::Bytes(text.into_bytes());
        Self::new(label, title, PayloadKind::Text, "utf-8", source)
    }

    fn table(label: &str, title: &str, text: String) -> Self {
        let source = Source::Bytes(text.into_bytes());
        Self::new(label, title, PayloadKind::Table, "csv", source)
    }

    pub fn icon(name: &str, path: PathBuf) -> Self {
        let source = Source::Icon(path);
        Self::new("Icon (PNG)", name, PayloadKind::Bitmap, "png", source)
    }

    pub fn app(app: &AppEntry) -> Self {
        Self::text("Details (text)", &app.name, app_text(app))
    }

    pub fn received(item: &Received) -> Self {
        let source = Source::Bytes(item.bytes.clone());
        let label = format!("{} from {}", item.title, item.from);
        Self::new(&label, &item.title, item.kind, &item.format, source)
    }

    pub fn apps<'a>(apps: impl Iterator<Item = &'a AppEntry> + Clone) -> [Self; 2] {
        let mut csv = String::from("name,path,arguments,description,source\n");
        for a in apps.clone() {
            let path = a.path.to_string_lossy();
            let args = a.args.as_deref().unwrap_or_default();
            csv += &csv_row(&[&a.name, &path, args, &a.description, &a.source]);
        }
        let text = apps
            .map(|a| format!("{}\t{}\n", a.name, a.path.display()))
            .collect();
        [
            Self::table("All apps (CSV)", "Swivl apps", csv),
            Self::text("All apps (text)", "Swivl apps", text),
        ]
    }

    pub fn windows<'a>(windows: impl Iterator<Item = &'a RunningEntry>) -> Self {
        let mut csv = String::from("app,title,path\n");
        for w in windows {
            let path = w
                .exe_path
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            let title = w.custom_name.as_deref().unwrap_or(&w.title);
            csv += &csv_row(&[&w.app_name, title, &path]);
        }
        Self::table("Open windows (CSV)", "Open windows", csv)
    }
}

fn app_text(a: &AppEntry) -> String {
    let mut out = format!("{}\n{}\n", a.name, a.path.display());
    if let Some(args) = a.args.as_deref().filter(|x| !x.is_empty()) {
        out += &format!("Arguments: {args}\n");
    }
    if !a.description.is_empty() {
        out += &format!("{}\n", a.description);
    }
    out
}

fn csv_row(fields: &[&str]) -> String {
    let quoted: Vec<String> = fields
        .iter()
        .map(|f| {
            if f.contains(['"', ',', '\n', '\r']) {
                format!("\"{}\"", f.replace('"', "\"\""))
            } else {
                f.to_string()
            }
        })
        .collect();
    quoted.join(",") + "\n"
}

/// Cut a line of a table into its fields at any of these separators.
fn fields(row: &str, separators: &[char]) -> Vec<String> {
    let (mut fields, mut field, mut quoted) = (Vec::new(), String::new(), false);
    let mut chars = row.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            '"' => quoted = !quoted,
            c if !quoted && separators.contains(&c) => fields.push(std::mem::take(&mut field)),
            c => field.push(c),
        }
    }
    fields.push(field);
    fields
}

/// The programs a text or table names by their full paths, each once.
fn program_paths(text: &str) -> Vec<PathBuf> {
    let program = |s: &str| {
        let s = s.trim().trim_matches('"').trim();
        let path = Path::new(s);
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        let known = ["exe", "com", "cmd", "bat", "ps1", "lnk", "url", "appref-ms"];
        // Looking at a network path would already contact, and sign in to, a computer
        // that somebody else's list chose.
        (known.contains(&ext.as_str()) && path.is_absolute() && !s.starts_with(['\\', '/']))
            .then(|| path.to_path_buf())
    };
    let mut seen = std::collections::HashSet::new();
    text.trim_start_matches('\u{feff}')
        .lines()
        .flat_map(|row| {
            // A path may hold a comma, so a line is cut up no further than it takes to find one.
            [&[][..], &['\t'], &[',', ';']]
                .iter()
                .map(|at| fields(row, at).iter().filter_map(|f| program(f)).collect())
                .find(|found: &Vec<_>| !found.is_empty())
                .unwrap_or_default()
        })
        .filter(|p| seen.insert(p.to_string_lossy().to_lowercase()))
        .collect()
}

enum News {
    Arrived(Box<Received>),
    Said(String),
    Failed(String),
}

pub struct Sharing {
    pub picker: Option<Picker>,
    /// What came last. It can go on or back until something else comes.
    pub received: Option<Received>,
    root: Option<PathBuf>,
    tx: Sender<News>,
    rx: Receiver<News>,
    note: Option<(String, bool, Instant)>,
}

impl Default for Sharing {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self {
            picker: None,
            received: None,
            root: None,
            tx,
            rx,
            note: None,
        }
    }
}

impl Sharing {
    /// Watch for what others send, and take what `--handoff` named. The watching goes on while
    /// Swivl hides in the tray; `summon` brings the window back when something comes.
    pub fn listen(&mut self, ctx: &egui::Context, summon: fn()) {
        if let Ok(root) = staging_root() {
            self.listen_in(root, transport::cli_handoff_arg(), ctx, summon);
        }
    }

    fn listen_in(&mut self, root: PathBuf, id: Option<String>, ctx: &egui::Context, summon: fn()) {
        self.root = Some(root.clone());
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let mut inbox = InboxWatcher::with_root(APP, root.clone());
            let mut first = Vec::new();
            if let Some(id) = id {
                match inbox.load_launch(&id) {
                    Ok(package) => first.extend(package),
                    Err(e) => drop(tx.send(News::Failed(e))),
                }
            }
            loop {
                let arrived: Vec<_> = first.drain(..).chain(inbox.poll()).collect();
                let kept = inbox.take_kept();
                let any = !arrived.is_empty() || !kept.is_empty();
                for item in kept {
                    let _ = tx.send(News::Said(item.status_line()));
                }
                for package in arrived {
                    if tx
                        .send(News::Arrived(Box::new(Received::new(&package))))
                        .is_err()
                    {
                        return;
                    }
                    let id = &package.manifest.transfer_id;
                    let _ = lifecycle::mark_applied(&root, APP, id, "opened");
                }
                if any {
                    summon();
                    ctx.request_repaint();
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        });
    }

    /// Take in the news. Gives what has arrived, to be shown.
    pub fn poll(&mut self) -> Option<Received> {
        let mut arrived = None;
        while let Ok(news) = self.rx.try_recv() {
            match news {
                News::Arrived(item) => {
                    let n = item.paths.len();
                    let what = format!("{} sent “{}”", item.from, item.title);
                    self.say(match n {
                        0 => {
                            format!("{what}, but it names no programs. Ctrl+S sends it on or back")
                        }
                        1 => format!("{what} with 1 program"),
                        n => format!("{what} with {n} programs"),
                    });
                    self.received = Some((*item).clone());
                    arrived = Some(*item);
                }
                News::Said(text) => self.say(text),
                News::Failed(text) => self.note = Some((text, true, Instant::now())),
            }
        }
        arrived
    }

    fn say(&mut self, text: String) {
        self.note = Some((text, false, Instant::now()));
    }

    /// The last result while it is news, and whether it went wrong.
    pub fn note(&self, ctx: &egui::Context) -> Option<(&str, bool)> {
        let (text, failed, at) = self.note.as_ref()?;
        let left = NOTE_FOR.checked_sub(at.elapsed())?;
        ctx.request_repaint_after(left);
        Some((text, *failed))
    }

    pub fn open(&mut self, offers: Vec<Offer>) {
        if offers.is_empty() {
            self.say("There is nothing to send here".into());
            return;
        }
        let origin = self.received.as_ref().and_then(|r| r.origin.clone());
        self.picker = Some(Picker {
            offers,
            origin,
            offer: 0,
            target: 0,
            filter: String::new(),
        });
    }

    /// Draw the picker while it is open, and start what was chosen.
    pub fn show(&mut self, ctx: &egui::Context) {
        let Some(picker) = &mut self.picker else {
            return;
        };
        let Some(choice) = picker.show(ctx) else {
            return;
        };
        let picker = self.picker.take();
        match choice {
            Choice::Cancel => {}
            Choice::Back => self.send_back(ctx),
            Choice::Send(offer, receiver) => {
                if let Some(offer) = picker.and_then(|p| p.offers.into_iter().nth(offer)) {
                    self.send(ctx, offer, receiver);
                }
            }
        }
    }

    fn send(&mut self, ctx: &egui::Context, offer: Offer, receiver: String) {
        self.work(ctx, move |root| {
            let bytes = match offer.source {
                Source::Bytes(bytes) => bytes,
                Source::Icon(path) => crate::cache::icons::picture_png(&path)
                    .ok_or_else(|| format!("{} has no icon to send", offer.title))?,
            };
            let request = OutboundRequest {
                sender: APP.into(),
                receiver,
                payload_kind: offer.kind,
                asset_name: transport::default_asset_name(offer.kind, &offer.format),
                payload_format: offer.format,
                bytes,
                title: offer.title.clone(),
                return_context: None,
            };
            transport::stage_and_deliver_in(root, &request, !cfg!(test))
                .map(|sent| sent.status_line(&offer.title))
        });
    }

    /// Return what came last to the program that sent it.
    pub fn send_back(&mut self, ctx: &egui::Context) {
        let Some((item, origin)) = self
            .received
            .clone()
            .and_then(|r| r.origin.clone().map(|o| (r, o)))
        else {
            self.say("Nothing here came from another program".into());
            return;
        };
        self.work(ctx, move |root| {
            transport::stage_return_in(root, APP, &origin, &item.bytes, !cfg!(test))
                .map(|sent| sent.status_line(&origin.title))
        });
    }

    fn work(
        &mut self,
        ctx: &egui::Context,
        job: impl FnOnce(&Path) -> Result<String, String> + Send + 'static,
    ) {
        let Some(root) = self.root.clone() else {
            self.say("Sending is not available: there is no folder for it".into());
            return;
        };
        self.say("Sending…".into());
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(match job(&root) {
                Ok(text) => News::Said(text),
                Err(text) => News::Failed(format!("Not sent: {text}")),
            });
            ctx.request_repaint();
        });
    }
}

/// Hand an item to the Swivl that is already running, when a second one was started with it.
pub fn pass_on() {
    if let (Ok(root), Some(id)) = (staging_root(), transport::cli_handoff_arg()) {
        if let Err(e) = transport::post_to_inbox(&root, APP, &id) {
            log::warn!("Could not hand over {id}: {e}");
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Choice {
    Cancel,
    Back,
    Send(usize, String),
}

/// The dialog that asks what goes to which program.
pub struct Picker {
    offers: Vec<Offer>,
    origin: Option<OriginLink>,
    offer: usize,
    target: usize,
    filter: String,
}

impl Picker {
    /// Programs that take the chosen thing, narrowed by what was typed: id and name.
    fn targets(&self) -> Vec<(String, String)> {
        let offer = &self.offers[self.offer];
        let typed = self.filter.trim().to_lowercase();
        targets_for(APP, offer.kind, &offer.format, None)
            .into_iter()
            .filter(|t| is_wired(&t.app, offer.kind, &offer.format))
            .filter(|t| t.name.to_lowercase().contains(&typed))
            .map(|t| (t.app, t.name))
            .collect()
    }

    fn show(&mut self, ctx: &egui::Context) -> Option<Choice> {
        let mut choice = None;
        let accent = accent_cyan();
        let key = |mods, key| ctx.input_mut(|i| i.consume_key(mods, key));
        if key(Modifiers::NONE, Key::Escape) {
            choice = Some(Choice::Cancel);
        }
        if self.origin.is_some() && key(Modifiers::CTRL, Key::Enter) {
            choice = Some(Choice::Back);
        }
        if key(Modifiers::NONE, Key::Tab) {
            self.offer = (self.offer + 1) % self.offers.len();
            self.target = 0;
        }
        let mut reveal = false;
        if key(Modifiers::NONE, Key::ArrowDown) {
            self.target += 1;
            reveal = true;
        }
        if key(Modifiers::NONE, Key::ArrowUp) {
            self.target = self.target.saturating_sub(1);
            reveal = true;
        }
        let targets = self.targets();
        self.target = self.target.min(targets.len().saturating_sub(1));
        if key(Modifiers::NONE, Key::Enter) {
            if let Some((app, _)) = targets.get(self.target) {
                choice = Some(Choice::Send(self.offer, app.clone()));
            }
        }

        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("swivl_share_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, 0., Color32::from_rgba_unmultiplied(3, 5, 10, 190));
                if resp.clicked() {
                    choice = Some(Choice::Cancel);
                }
            });
        egui::Area::new(egui::Id::new("swivl_share_card"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, vec2(0., 0.))
            .show(ctx, |ui| {
                panel_frame(accent)
                    .inner_margin(egui::Margin::symmetric(24, 20))
                    .show(ui, |ui| {
                        ui.set_width(430.);
                        ui.spacing_mut().item_spacing = vec2(8., 6.);
                        let title = format!("Send “{}” to…", self.offers[self.offer].title);
                        let title = line(ui, &title, font_bold(20.), Color32::WHITE, 430.);
                        ui.label(title);
                        ui.horizontal_wrapped(|ui| {
                            for (i, offer) in self.offers.iter().enumerate() {
                                let words = RichText::new(&offer.label).font(font(12.5));
                                if ui.selectable_label(self.offer == i, words).clicked() {
                                    self.offer = i;
                                    self.target = 0;
                                }
                            }
                        });
                        let typed = ui.add(
                            TextEdit::singleline(&mut self.filter)
                                .font(font(14.))
                                .text_color(INK)
                                .hint_text("Type to find a program")
                                .desired_width(f32::INFINITY),
                        );
                        typed.request_focus();
                        if typed.changed() {
                            self.target = 0;
                        }
                        egui::ScrollArea::vertical()
                            .max_height((screen.height() - 330.).clamp(110., 300.))
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                if targets.is_empty() {
                                    ui.label(
                                        RichText::new("No program takes this")
                                            .font(font(13.))
                                            .color(INK_DIM),
                                    );
                                }
                                for (i, (app, name)) in targets.iter().enumerate() {
                                    let lit = if i == self.target { accent } else { INK_FAINT };
                                    let label = format!("Send to {name}");
                                    let w = ui.available_width() - 14.;
                                    let row = controls::glass_button(ui, &label, w, lit);
                                    if reveal && i == self.target {
                                        row.scroll_to_me(None);
                                    }
                                    if row.clicked() {
                                        choice = Some(Choice::Send(self.offer, app.clone()));
                                    }
                                }
                            });
                        if let Some(origin) = &self.origin {
                            let label =
                                format!("Send “{}” back to {}", origin.title, origin.sender_name());
                            let w = ui.available_width();
                            let back = controls::glass_button(ui, &label, w, ACCENT_GREEN);
                            controls::tip(&back, "Return what came last, as it is", "Ctrl+Enter");
                            if back.clicked() {
                                choice = Some(Choice::Back);
                            }
                        }
                        ui.add_space(6.);
                        let (row, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 22.), Sense::hover());
                        let mut x = row.left();
                        for (key, label) in [
                            ("↓", "Choose"),
                            ("Tab", "What to send"),
                            ("Enter", "Send"),
                            ("Esc", "Cancel"),
                        ] {
                            x += paint_keycap(ui, pos2(x, row.center().y), key, 0.9) + 5.;
                            let label = line(ui, label, font(12.), INK_DIM, 100.);
                            let w = label.size().x;
                            let y = row.center().y - label.size().y * 0.5 - 0.5;
                            ui.painter().galley(pos2(x, y), label, INK_DIM);
                            x += w + 14.;
                        }
                    });
            });
        choice
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, path: &str) -> AppEntry {
        AppEntry {
            id: path.to_lowercase(),
            name: name.into(),
            path: path.into(),
            args: None,
            working_dir: None,
            source: "Custom".into(),
            kind: crate::model::ItemKind::Executable,
            is_console: false,
            aliases: Vec::new(),
            pinned: false,
            description: "Edits, and \"more\"".into(),
            use_count: 0,
            last_used: 0,
        }
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("swivl-share-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn until(sharing: &mut Sharing, what: &str) -> Option<Received> {
        for _ in 0..500 {
            let arrived = sharing.poll();
            let said = sharing
                .note
                .as_ref()
                .map(|n| n.0.clone())
                .unwrap_or_default();
            if said.contains(what) {
                return arrived;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("never said {what}: {:?}", sharing.note);
    }

    #[test]
    fn a_list_that_is_sent_names_the_same_programs_when_it_comes_back() {
        let apps = [
            entry("One", r"C:\Tools\one.exe"),
            entry("Two, too", r"C:\My, tools\two.cmd"),
        ];
        for offer in Offer::apps(apps.iter()) {
            let Source::Bytes(bytes) = offer.source else {
                panic!("a list is text");
            };
            let text = String::from_utf8(bytes).unwrap();
            let paths = program_paths(&text);
            assert_eq!(paths, apps.each_ref().map(|a| a.path.clone()), "{text}");
        }
    }

    #[test]
    fn only_full_paths_of_programs_on_this_computer_count() {
        let text = "\u{feff}\"C:\\A, b\\x.exe\"\nC:\\a, B\\X.EXE\nx.exe\nC:\\notes.txt\n\\\\server\\share\\y.exe\n//server/share/z.exe\n";
        assert_eq!(program_paths(text), [PathBuf::from(r"C:\A, b\x.exe")]);
    }

    #[test]
    fn a_list_arrives_and_goes_back_unchanged() {
        let root = folder("back");
        let bytes = b"name,path\nOne,C:\\Tools\\one.exe\n".to_vec();
        let request = OutboundRequest {
            sender: "cellar".into(),
            receiver: APP.into(),
            payload_kind: PayloadKind::Table,
            payload_format: "csv".into(),
            asset_name: "asset.csv".into(),
            bytes: bytes.clone(),
            title: "Tools".into(),
            return_context: None,
        };
        transport::stage_and_deliver_in(&root, &request, false).unwrap();
        let ctx = egui::Context::default();
        let mut sharing = Sharing::default();
        sharing.listen_in(root.clone(), None, &ctx, || {});
        let item = until(&mut sharing, "Cellar sent “Tools” with 1 program").unwrap();
        assert_eq!(item.paths, [PathBuf::from(r"C:\Tools\one.exe")]);

        sharing.send_back(&ctx);
        until(&mut sharing, "Tools\"");
        let mut inbox =
            InboxWatcher::with_root("cellar", root.clone()).keep_returns_in(root.join("kept"));
        let back = inbox.poll();
        let kept = inbox.take_kept();
        let returned = match (back.first(), kept.first()) {
            (Some(package), _) => package.bytes.clone(),
            (None, Some(file)) => std::fs::read(&file.path).unwrap(),
            _ => panic!("nothing came back"),
        };
        assert_eq!(returned, bytes);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_picker_is_worked_by_keyboard() {
        let ctx = egui::Context::default();
        apply_swivl_theme(&ctx);
        let apps = [entry("One", r"C:\Tools\one.exe")];
        let mut sharing = Sharing::default();
        let mut offers = vec![Offer::icon("One", apps[0].path.clone())];
        offers.extend(Offer::apps(apps.iter()));
        sharing.open(offers);
        let mut picker = sharing.picker.take().unwrap();
        let mut press = |key: Option<Key>| {
            let events = key.map(|key| egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            });
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(pos2(0., 0.), vec2(720., 520.))),
                events: events.into_iter().collect(),
                ..Default::default()
            };
            let mut choice = None;
            let _ = ctx.run(input, |ctx| choice = picker.show(ctx));
            let targets = picker.targets();
            (choice, picker.offer, targets)
        };
        assert_eq!(press(None).0, None);
        let (_, offer, targets) = press(Some(Key::Tab));
        assert_eq!(offer, 1);
        assert!(targets.len() > 1 && targets.iter().all(|t| t.0 != APP));
        assert!(targets.iter().any(|t| t.1 == "Cellar"), "{targets:?}");
        press(Some(Key::ArrowDown));
        let second = targets[1].0.clone();
        assert_eq!(press(Some(Key::Enter)).0, Some(Choice::Send(1, second)));
        assert_eq!(press(Some(Key::Escape)).0, Some(Choice::Cancel));
    }

    #[test]
    fn an_icon_is_sent_as_png() {
        let system = std::env::var("SystemRoot").unwrap();
        let png = crate::cache::icons::picture_png(&Path::new(&system).join("explorer.exe"));
        let picture = image::load_from_memory(&png.unwrap()).unwrap();
        assert!(picture.width() >= 48);
    }
}
