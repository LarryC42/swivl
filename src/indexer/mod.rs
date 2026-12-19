use crate::model::{sort_available_entries, source_priority, AppEntry, ItemKind, UserConfig};
use crate::windows_os::lnk::read_lnk;
use crate::windows_os::version::file_info;
use crate::windows_os::pe_inspect::is_console_executable;
use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub fn build_available_index(cfg: &UserConfig) -> Vec<AppEntry> {
    let mut entries = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    // 1. Taskbar Pinned
    if let Some(appdata) = dirs::data_dir() {
        let taskbar = appdata
            .join("Microsoft")
            .join("Internet Explorer")
            .join("Quick Launch")
            .join("User Pinned")
            .join("TaskBar");
        scan_folder(&taskbar, "Taskbar", 2, &mut entries, &mut seen, cfg);
    }

    // 2. Pinned Start Menu (classic/pinned shortcuts if present)
    if let Some(appdata) = dirs::data_dir() {
        let pinned_sm = appdata
            .join("Microsoft")
            .join("Internet Explorer")
            .join("Quick Launch")
            .join("User Pinned")
            .join("StartMenu");
        scan_folder(&pinned_sm, "Pinned Start Menu", 2, &mut entries, &mut seen, cfg);
    }

    // 3. Desktop (User & Public)
    if let Some(desktop) = dirs::desktop_dir() {
        scan_folder(&desktop, "Desktop", 2, &mut entries, &mut seen, cfg);
    }
    if let Ok(public) = env::var("PUBLIC") {
        scan_folder(
            &PathBuf::from(public).join("Desktop"),
            "Public Desktop",
            2,
            &mut entries,
            &mut seen,
            cfg,
        );
    }

    // 4. Start Menu (User & All Users)
    if let Some(appdata) = dirs::data_dir() {
        let user_sm = appdata
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs");
        scan_folder(&user_sm, "Start Menu", 4, &mut entries, &mut seen, cfg);
    }
    if let Ok(prog_data) = env::var("ProgramData") {
        let common_sm = PathBuf::from(prog_data)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs");
        scan_folder(&common_sm, "Start Menu", 4, &mut entries, &mut seen, cfg);
    }

    // Store / MSIX apps have no shortcut files; the shell lists them instead.
    add_store_apps(&mut entries, &mut seen, cfg);

    // 5. Control Panel & Win+X Locations
    add_winx_entries(&mut entries, &mut seen, cfg);
    add_control_panel_entries(&mut entries, &mut seen, cfg);
    add_location_entries(&mut entries, &mut seen, cfg);

    // 6. System & User PATH
    if cfg.scan_sources.path {
        if let Ok(path_var) = env::var("PATH") {
            for dir in env::split_paths(&path_var) {
                scan_folder(&dir, "PATH", 1, &mut entries, &mut seen, cfg);
            }
        }
    }

    // 7. User-dropped custom items
    for path in &cfg.custom_items {
        if let Some(entry) = entry_from_path(path, "Custom", cfg) {
            if seen.insert(entry.id.clone()) {
                entries.push(entry);
            }
        }
    }

    // Apply persisted usage stats & sort: pinned -> frequency -> MRU -> alphabetical
    for item in &mut entries {
        if let Some(u) = cfg.usage.get(&item.id) {
            item.use_count = u.count;
            item.last_used = u.last_used;
        }
    }
    sort_available_entries(&mut entries);

    entries
}

pub fn entry_from_path(path: &Path, source: &str, cfg: &UserConfig) -> Option<AppEntry> {
    if !path.is_file() {
        return None;
    }
    let ext = path.extension().and_then(|e| e.to_str())?;
    let ext_lower = ext.to_ascii_lowercase();
    let (resolved_path, args, working_dir, kind) = if ext_lower == "lnk" {
        if let Some(res) = crate::windows_os::lnk::read_lnk(path) {
            let Some(target) = res.target else {
                return None;
            };
            let target_str = target.to_string_lossy();
            let is_virtual = target_str.starts_with("shell:")
                || target_str.starts_with("ms-")
                || target_str.contains("WindowsApps\\");
            if !is_virtual && !target.exists() {
                return None;
            }
            let target_ext = target
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_default();
            let k = match target_ext.as_str() {
                "exe" | "com" => ItemKind::Executable,
                "cmd" => ItemKind::ScriptCmd,
                "bat" => ItemKind::ScriptBat,
                "ps1" => ItemKind::ScriptPs1,
                _ => ItemKind::Shortcut,
            };
            (target, res.args, res.working_dir, k)
        } else {
            return None;
        }
    } else {
        let k = match ext_lower.as_str() {
            "exe" | "com" => ItemKind::Executable,
            "cmd" => ItemKind::ScriptCmd,
            "bat" => ItemKind::ScriptBat,
            "ps1" => ItemKind::ScriptPs1,
            "url" | "appref-ms" => ItemKind::Shortcut,
            _ => return None,
        };
        (
            path.to_path_buf(),
            None,
            path.parent().map(|p| p.to_path_buf()),
            k,
        )
    };

    if !resolved_path.to_string_lossy().starts_with("ms-settings:") && !resolved_path.exists() {
        return None;
    }

    let canon_path = std::fs::canonicalize(&resolved_path).unwrap_or_else(|_| resolved_path.clone());
    let canon_str = canon_path.to_string_lossy();
    let canon_clean = canon_str.strip_prefix("\\\\?\\").unwrap_or(&canon_str);
    let norm_args = args.as_deref().unwrap_or("").trim().to_ascii_lowercase();
    let id = format!("{}|{}", canon_clean.to_lowercase(), norm_args);
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown")
        .to_string();
    let is_console = match kind {
        ItemKind::Executable => is_console_executable(&resolved_path),
        ItemKind::ScriptCmd | ItemKind::ScriptBat | ItemKind::ScriptPs1 => true,
        _ => false,
    };
    let aliases = cfg.aliases.get(&id).cloned().unwrap_or_default();
    let pinned = cfg.pinned.contains(&id);

    Some(AppEntry {
        id,
        name,
        path: resolved_path,
        args,
        working_dir,
        source: source.to_string(),
        kind,
        is_console,
        aliases,
        pinned,
        description: String::new(),
        use_count: 0,
        last_used: 0,
    })
}

#[allow(dead_code)]
fn merge_or_insert(
    entries: &mut Vec<AppEntry>,
    by_id: &mut HashMap<String, usize>,
    new_entry: AppEntry,
) {
    if let Some(&idx) = by_id.get(&new_entry.id) {
        let existing = &mut entries[idx];
        // Keep the richer source (lower source_priority)
        if source_priority(&new_entry.source) < source_priority(&existing.source) {
            existing.source = new_entry.source;
        }
        // Combine description if missing
        if existing.description.is_empty() && !new_entry.description.is_empty() {
            existing.description = new_entry.description;
        }
        // Prefer a more descriptive name (e.g. from Start Menu .lnk over raw exe stem)
        if new_entry.name.len() > existing.name.len() {
            existing.name = new_entry.name;
        }
        if existing.working_dir.is_none() {
            existing.working_dir = new_entry.working_dir;
        }
    } else {
        let idx = entries.len();
        by_id.insert(new_entry.id.clone(), idx);
        entries.push(new_entry);
    }
}

#[allow(dead_code)]
fn scan_folder_merged(
    dir: &Path,
    source: &'static str,
    max_depth: usize,
    entries: &mut Vec<AppEntry>,
    by_id: &mut HashMap<String, usize>,
    cfg: &UserConfig,
) {
    if !dir.is_dir() {
        return;
    }
    for entry in WalkDir::new(dir)
        .max_depth(max_depth)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if let Some(app_entry) = entry_from_path(entry.path(), source, cfg) {
            merge_or_insert(entries, by_id, app_entry);
        }
    }
}

#[allow(dead_code)]
fn scan_folder(
    dir: &Path,
    source: &'static str,
    max_depth: usize,
    entries: &mut Vec<AppEntry>,
    seen: &mut HashSet<String>,
    cfg: &UserConfig,
) {
    if !dir.is_dir() {
        return;
    }

    for entry in WalkDir::new(dir)
        .max_depth(max_depth)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        let ext_lower = ext.to_ascii_lowercase();
        let mut comment = None;
        let (resolved_path, args, working_dir, kind) = if ext_lower == "lnk" {
            let info = read_lnk(path).unwrap_or_default();
            comment = info.comment;
            if let Some(target) = info.target {
                let target_ext = target
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_ascii_lowercase())
                    .unwrap_or_default();
                let k = match target_ext.as_str() {
                    "exe" | "com" => ItemKind::Executable,
                    "cmd" => ItemKind::ScriptCmd,
                    "bat" => ItemKind::ScriptBat,
                    "ps1" => ItemKind::ScriptPs1,
                    _ => ItemKind::Shortcut,
                };
                (target, info.args, info.working_dir, k)
            } else {
                (
                    path.to_path_buf(),
                    None,
                    path.parent().map(|p| p.to_path_buf()),
                    ItemKind::Shortcut,
                )
            }
        } else {
            let k = match ext_lower.as_str() {
                "exe" | "com" => ItemKind::Executable,
                "cmd" => ItemKind::ScriptCmd,
                "bat" => ItemKind::ScriptBat,
                "ps1" => ItemKind::ScriptPs1,
                _ => continue,
            };
            (path.to_path_buf(), None, path.parent().map(|p| p.to_path_buf()), k)
        };

        let norm_args = args.as_deref().unwrap_or("").trim().to_ascii_lowercase();
        let id = format!("{}|{}", resolved_path.to_string_lossy().to_lowercase(), norm_args);
        if !seen.insert(id.clone()) {
            continue;
        }

        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown")
            .to_string();

        let is_console = match kind {
            ItemKind::Executable => is_console_executable(&resolved_path),
            ItemKind::ScriptCmd | ItemKind::ScriptBat | ItemKind::ScriptPs1 => true,
            _ => false,
        };

        let aliases = cfg.aliases.get(&id).cloned().unwrap_or_default();
        let pinned = cfg.pinned.contains(&id);

        // A Store alias is an empty stub; describe the app it starts instead.
        let alias = (kind == ItemKind::Executable)
            .then(|| crate::windows_os::appalias::resolve(&resolved_path))
            .flatten();
        let description = match &alias {
            Some(alias) => {
                let info = file_info(&alias.target).unwrap_or_default();
                [
                    info.product,
                    crate::windows_os::appalias::display_name(alias).unwrap_or_default(),
                    info.description,
                ]
                .into_iter()
                .find(|c| !same_words(c, &name))
                .unwrap_or_default()
            }
            None => describe(&name, comment, &resolved_path, kind),
        };
        entries.push(AppEntry {
            id,
            name,
            description,
            path: resolved_path,
            args,
            working_dir,
            source: source.to_string(),
            kind,
            is_console,
            aliases,
            pinned,
            use_count: 0,
            last_used: 0,
        });
    }
}

fn add_control_panel_entries(
    entries: &mut Vec<AppEntry>,
    seen: &mut HashSet<String>,
    cfg: &UserConfig,
) {
    let sys32 = PathBuf::from(env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()))
        .join("System32");

    let control_exe = sys32.join("control.exe");
    if control_exe.exists() {
        let id = "cpl:control_panel".to_string();
        if seen.insert(id.clone()) {
            entries.push(AppEntry {
                id: id.clone(),
                name: "Control Panel".to_string(),
                description: "Classic Windows settings and administrative tools".to_string(),
                path: control_exe.clone(),
                args: None,
                working_dir: None,
                source: "Control Panel".to_string(),
                kind: ItemKind::ControlPanel,
                is_console: false,
                aliases: cfg.aliases.get(&id).cloned().unwrap_or_default(),
                pinned: cfg.pinned.contains(&id),
                use_count: 0,
                last_used: 0,
            });
        }
    }

    if let Ok(read_dir) = fs::read_dir(&sys32) {
        for item in read_dir.flatten() {
            let path = item.path();
            if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("cpl"))
            {
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Applet");
                let id = format!("cpl:{}", stem.to_lowercase());
                if !seen.insert(id.clone()) {
                    continue;
                }
                let (name, description) = applet_identity(stem, &path);
                entries.push(AppEntry {
                    id: id.clone(),
                    name,
                    description,
                    path: control_exe.clone(),
                    args: Some(path.to_string_lossy().to_string()),
                    working_dir: None,
                    source: "Control Panel".to_string(),
                    kind: ItemKind::ControlPanel,
                    is_console: false,
                    aliases: cfg.aliases.get(&id).cloned().unwrap_or_default(),
                    pinned: cfg.pinned.contains(&id),
                    use_count: 0,
                    last_used: 0,
                });
            }
        }
    }
}

fn add_winx_entries(
    entries: &mut Vec<AppEntry>,
    seen: &mut HashSet<String>,
    cfg: &UserConfig,
) {
    let winx_items: &[(&str, &str, &str, &str)] = &[
        ("winx:devmgmt", "Device Manager", "mmc.exe devmgmt.msc", "Inspect hardware and update drivers"),
        ("winx:diskmgmt", "Disk Management", "mmc.exe diskmgmt.msc", "Partition, format and assign drives"),
        ("winx:eventvwr", "Event Viewer", "mmc.exe eventvwr.msc", "Browse system and application logs"),
        ("winx:taskmgr", "Task Manager", "taskmgr.exe", "Monitor processes, performance and startup apps"),
        ("winx:compmgmt", "Computer Management", "mmc.exe compmgmt.msc", "Services, scheduler, users and storage in one console"),
        ("winx:settings", "Windows Settings", "ms-settings:", "Personalise and configure Windows"),
        ("winx:terminal", "Windows Terminal", "wt.exe", "Tabbed terminal for PowerShell, Command Prompt and WSL"),
        ("winx:powershell", "PowerShell", "powershell.exe", "Windows PowerShell command line"),
        ("winx:netconn", "Network Connections", "ncpa.cpl", "Adapters, Wi-Fi, Ethernet and VPN links"),
    ];

    for (id, name, cmd, description) in winx_items {
        let id_str = (*id).to_string();
        if !seen.insert(id_str.clone()) {
            continue;
        }
        let mut parts = cmd.splitn(2, ' ');
        let exe = parts.next().unwrap_or(cmd);
        let args = parts.next().map(|s| s.to_string());
        entries.push(AppEntry {
            id: id_str.clone(),
            name: (*name).to_string(),
            description: (*description).to_string(),
            path: PathBuf::from(exe),
            args,
            working_dir: None,
            source: "Win+X".to_string(),
            kind: ItemKind::WinXLocation,
            is_console: exe.eq_ignore_ascii_case("powershell.exe"),
            aliases: cfg.aliases.get(&id_str).cloned().unwrap_or_default(),
            pinned: cfg.pinned.contains(&id_str),
            use_count: 0,
            last_used: 0,
        });
    }
}

/// True when `text` adds nothing to `name` ("Antigravity" for "Antigravity (2)").
fn add_store_apps(entries: &mut Vec<AppEntry>, seen: &mut HashSet<String>, cfg: &UserConfig) {
    for (name, app_id) in crate::windows_os::appalias::installed_apps() {
        let id = format!("app:{}", app_id.to_lowercase());
        // A classic shortcut of the same name already covers this app.
        if entries.iter().any(|e| e.name.eq_ignore_ascii_case(&name)) || !seen.insert(id.clone()) {
            continue;
        }
        entries.push(AppEntry {
            aliases: cfg.aliases.get(&id).cloned().unwrap_or_default(),
            pinned: cfg.pinned.contains(&id),
            id,
            name,
            description: String::new(),
            path: PathBuf::from(format!("shell:AppsFolder\\{app_id}")),
            args: None,
            working_dir: None,
            source: "Windows apps".to_string(),
            kind: ItemKind::Shortcut,
            is_console: false,
            use_count: 0,
            last_used: 0,
        });
    }
}

fn same_words(text: &str, name: &str) -> bool {
    let norm = |s: &str| {
        s.trim_end_matches(".exe")
            .chars()
            .filter(|c| c.is_alphabetic())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    let (text, name) = (norm(text), norm(name));
    text.is_empty() || name.starts_with(&text)
}

/// One line saying what an item is, without repeating its name.
fn describe(name: &str, comment: Option<String>, target: &Path, kind: ItemKind) -> String {
    let folder = || {
        target
            .parent()
            .and_then(|p| p.file_name())
            .map(|f| f.to_string_lossy().to_string())
            .unwrap_or_default()
    };
    // A `<name>.description` file beside a program is its author's own summary.
    let sidecar = fs::read_to_string(target.with_extension("description"))
        .ok()
        .and_then(|s| s.lines().next().map(|l| l.trim().to_string()));
    let mut candidates: Vec<String> = sidecar.into_iter().chain(comment).collect();
    match kind {
        ItemKind::Executable => {
            if let Some(info) = file_info(target) {
                candidates.extend([info.description, info.product, info.company]);
            }
        }
        ItemKind::ScriptPs1 => candidates.push(format!("PowerShell script in {}", folder())),
        ItemKind::ScriptCmd => candidates.push(format!("Command script in {}", folder())),
        ItemKind::ScriptBat => candidates.push(format!("Batch script in {}", folder())),
        _ => {}
    }
    candidates
        .into_iter()
        .find(|c| !same_words(c, name))
        .unwrap_or_default()
}

/// Control Panel applets have cryptic file names; give them their real ones.
fn applet_identity(stem: &str, path: &Path) -> (String, String) {
    let known = match stem.to_ascii_lowercase().as_str() {
        "appwiz" => Some(("Programs and Features", "Uninstall or change installed programs")),
        "bthprops" => Some(("Bluetooth Devices", "Pair and manage Bluetooth devices")),
        "desk" => Some(("Display Settings", "Resolution, scaling and monitor layout")),
        "firewall" => Some(("Windows Defender Firewall", "Network protection and allowed apps")),
        "hdwwiz" => Some(("Add Hardware", "Install legacy hardware and drivers")),
        "inetcpl" => Some(("Internet Options", "Proxy, security zones and browsing defaults")),
        "intl" => Some(("Region", "Date, time and number formats")),
        "irprops" => Some(("Infrared", "Infrared file transfer options")),
        "joy" => Some(("Game Controllers", "Calibrate and test joysticks and gamepads")),
        "main" => Some(("Mouse Properties", "Pointer speed, buttons and cursors")),
        "mmsys" => Some(("Sound", "Playback and recording devices")),
        "ncpa" => Some(("Network Adapters", "Adapters, Wi-Fi, Ethernet and VPN links")),
        "powercfg" => Some(("Power Options", "Power plans, sleep and lid behaviour")),
        "sysdm" => Some(("System Properties", "Computer name, environment variables and restore")),
        "tabletpc" => Some(("Pen and Touch", "Pen actions and touch gestures")),
        "telephon" => Some(("Phone and Modem", "Dialling rules and modems")),
        "timedate" => Some(("Date and Time", "Clock, time zone and internet time")),
        "wscui" => Some(("Security and Maintenance", "Security status and maintenance alerts")),
        _ => None,
    };
    if let Some((name, description)) = known {
        return (name.to_string(), description.to_string());
    }
    let info = file_info(path).unwrap_or_default();
    let name = [info.description, info.product]
        .into_iter()
        .find(|s| !s.is_empty())
        .map(|s| s.trim_end_matches(" Control Panel Applet").to_string())
        .unwrap_or_else(|| stem.to_string());
    (name, "Control Panel applet".to_string())
}

/// Find the dirtle file manager on PATH or in the user's local bin.
fn find_dirtle() -> Option<PathBuf> {
    let on_path = env::var_os("PATH")
        .into_iter()
        .flat_map(|p| env::split_paths(&p).collect::<Vec<_>>());
    let local = dirs::home_dir().map(|h| h.join(".local").join("bin"));
    on_path
        .chain(local)
        .map(|dir| dir.join("dirtle.exe"))
        .find(|p| p.is_file())
}

/// Well-known Windows folders, opened in dirtle (or Explorer without it).
fn add_location_entries(
    entries: &mut Vec<AppEntry>,
    seen: &mut HashSet<String>,
    cfg: &UserConfig,
) {
    let var = |name: &str| env::var_os(name).map(PathBuf::from);
    let roaming = dirs::data_dir();
    let start_menu = roaming
        .as_ref()
        .map(|d| d.join("Microsoft").join("Windows").join("Start Menu").join("Programs"));
    let mut places: Vec<(&str, String, Option<PathBuf>, &str)> = vec![
        ("home", "Home".into(), dirs::home_dir(), "Your user profile folder"),
        ("desktop", "Desktop".into(), dirs::desktop_dir(), "Files and shortcuts on your desktop"),
        ("documents", "Documents".into(), dirs::document_dir(), "Your documents library"),
        ("downloads", "Downloads".into(), dirs::download_dir(), "Files saved from the web"),
        ("pictures", "Pictures".into(), dirs::picture_dir(), "Photos and screenshots"),
        ("music", "Music".into(), dirs::audio_dir(), "Your music library"),
        ("videos", "Videos".into(), dirs::video_dir(), "Your video library"),
        ("appdata", "AppData Roaming".into(), roaming, "Per-user application settings"),
        ("localappdata", "AppData Local".into(), dirs::data_local_dir(), "Per-user application data and caches"),
        ("temp", "Temp".into(), Some(env::temp_dir()), "Temporary files"),
        ("startup", "Startup".into(), start_menu.as_ref().map(|d| d.join("Startup")), "Programs that run when you sign in"),
        ("startmenu", "Start Menu Programs".into(), start_menu, "Your Start Menu shortcuts"),
        ("public", "Public".into(), var("PUBLIC"), "Files shared with everyone on this PC"),
        ("programfiles", "Program Files".into(), var("ProgramFiles"), "Installed 64-bit applications"),
        ("programfilesx86", "Program Files (x86)".into(), var("ProgramFiles(x86)"), "Installed 32-bit applications"),
        ("programdata", "ProgramData".into(), var("ProgramData"), "Application data shared by all users"),
        ("windows", "Windows".into(), var("SystemRoot"), "The Windows system folder"),
    ];
    for letter in b'A'..=b'Z' {
        let root = PathBuf::from(format!("{}:\\", letter as char));
        if root.is_dir() {
            places.push(("drive", format!("Drive {}:", letter as char), Some(root), "Browse this drive"));
        }
    }

    let dirtle = find_dirtle();
    for (key, name, folder, about) in places {
        let Some(folder) = folder.filter(|f| f.is_dir()) else {
            continue;
        };
        let id = if key == "drive" {
            format!("location:{}", name.to_lowercase())
        } else {
            format!("location:{key}")
        };
        if !seen.insert(id.clone()) {
            continue;
        }
        // A trailing backslash would escape the closing quote of the argument.
        let arg = folder.to_string_lossy().trim_end_matches('\\').to_string();
        let arg = if arg.ends_with(':') { format!("{arg}\\.") } else { arg };
        let (path, args, description) = match &dirtle {
            Some(exe) => (exe.clone(), Some(format!("\"{arg}\"")), format!("{about}  ·  opens in dirtle")),
            None => (folder.clone(), None, about.to_string()),
        };
        entries.push(AppEntry {
            id: id.clone(),
            name,
            description,
            path,
            args,
            working_dir: Some(folder),
            source: "Locations".to_string(),
            kind: ItemKind::Location,
            is_console: false,
            aliases: cfg.aliases.get(&id).cloned().unwrap_or_default(),
            pinned: cfg.pinned.contains(&id),
            use_count: 0,
            last_used: 0,
        });
    }
}

#[test]
fn descriptions_never_echo_the_name() {
    let root = PathBuf::from(env::var("SystemRoot").unwrap_or("C:\\Windows".into()));
    let cmd = root.join("System32").join("cmd.exe");
    let text = describe("cmd", None, &cmd, ItemKind::Executable);
    assert!(!text.is_empty() && !same_words(&text, "cmd"), "{text}");
    let shown = describe("Thing", Some("Does things".into()), &cmd, ItemKind::Executable);
    assert_eq!(shown, "Does things");
    assert!(same_words("Google Chrome", "google chrome.exe"));
}

#[test]
fn common_locations_are_indexed_once() {
    let (mut entries, mut seen) = (Vec::new(), HashSet::new());
    let cfg = UserConfig::default();
    add_location_entries(&mut entries, &mut seen, &cfg);
    add_location_entries(&mut entries, &mut seen, &cfg);
    let downloads: Vec<_> = entries.iter().filter(|e| e.id == "location:downloads").collect();
    assert_eq!(downloads.len(), 1);
    assert!(downloads[0].working_dir.as_ref().unwrap().is_dir());
    assert!(entries.iter().all(|e| e.kind == ItemKind::Location));
    assert!(entries.iter().any(|e| e.name == "Drive C:"));
}
