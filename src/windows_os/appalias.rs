//! App execution aliases: the zero-byte `wt.exe`, `winget.exe`, `python.exe`…
//! stubs in `%LOCALAPPDATA%\Microsoft\WindowsApps`. Each is a reparse point
//! naming the packaged app it starts, which is where the real name, artwork
//! and version information live.

use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY};

const FSCTL_GET_REPARSE_POINT: u32 = 0x0009_00A8;
const IO_REPARSE_TAG_APPEXECLINK: u32 = 0x8000_001B;

#[derive(Debug, Clone, PartialEq)]
pub struct AppAlias {
    /// Application user model id, e.g. `Microsoft.WindowsTerminal_8wekyb3d8bbwe!App`.
    pub app_id: String,
    /// The program inside the package that the alias starts.
    pub target: PathBuf,
}

impl AppAlias {
    /// The app's entry in the shell's Applications folder, which the shell can
    /// name and draw.
    pub fn shell_path(&self) -> PathBuf {
        PathBuf::from(format!("shell:AppsFolder\\{}", self.app_id))
    }
}

fn in_alias_folder(path: &Path) -> bool {
    path.to_string_lossy()
        .to_ascii_lowercase()
        .contains("\\microsoft\\windowsapps\\")
}

/// What an alias points at; `None` for ordinary files.
pub fn resolve(path: &Path) -> Option<AppAlias> {
    if !in_alias_folder(path) {
        return None;
    }
    let file: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut buf = vec![0u8; 16 * 1024];
    let mut len = 0u32;
    unsafe {
        let handle = CreateFileW(
            PCWSTR(file.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
        .ok()?;
        let read = DeviceIoControl(
            handle,
            FSCTL_GET_REPARSE_POINT,
            None,
            0,
            Some(buf.as_mut_ptr().cast()),
            buf.len() as u32,
            Some(&mut len),
            None,
        );
        let _ = CloseHandle(handle);
        read.ok()?;
    }
    parse(&buf[..len as usize])
}

/// Reparse layout: tag, length and reserved (8 bytes), a version, then
/// NUL-terminated UTF-16 strings: package id, app id, target, app type.
fn parse(data: &[u8]) -> Option<AppAlias> {
    let tag = u32::from_le_bytes(data.get(..4)?.try_into().ok()?);
    if tag != IO_REPARSE_TAG_APPEXECLINK {
        return None;
    }
    let text: Vec<u16> = data
        .get(12..)?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_le_bytes(*b))
        .collect();
    let mut strings = text.split(|&c| c == 0).map(String::from_utf16_lossy);
    let _package = strings.next()?;
    let app_id = strings.next().filter(|s| s.contains('!'))?;
    let target = strings.next().filter(|s| !s.is_empty())?;
    Some(AppAlias {
        app_id,
        target: target.into(),
    })
}

/// The app's name as the Start Menu shows it. Needs COM on the calling thread.
#[allow(dead_code)]
pub fn display_name(alias: &AppAlias) -> Option<String> {
    let path: Vec<u16> = alias
        .shell_path()
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None).ok()?;
        let raw = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let name = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as _));
        name.filter(|n| !n.trim().is_empty())
    }
}

#[test]
fn alias_reparse_data_names_the_app_and_its_program() {
    let mut data = Vec::new();
    data.extend(IO_REPARSE_TAG_APPEXECLINK.to_le_bytes());
    data.extend([0u8; 4]);
    data.extend(3u32.to_le_bytes());
    for s in [
        "Microsoft.WindowsTerminal_8wekyb3d8bbwe",
        "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App",
        "C:\\Program Files\\WindowsApps\\Terminal\\wt.exe",
        "0",
    ] {
        data.extend(s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    }
    let alias = parse(&data).expect("alias");
    assert_eq!(alias.app_id, "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App");
    assert!(alias.target.ends_with("wt.exe"));
    assert!(alias.shell_path().starts_with("shell:AppsFolder"));
    // Anything that is not an alias is left alone.
    assert_eq!(parse(&[0u8; 32]), None);
    assert_eq!(resolve(Path::new("C:\\Windows\\System32\\cmd.exe")), None);
}

#[test]
fn installed_aliases_resolve() {
    // Only meaningful where Windows Terminal is installed; skipped elsewhere.
    let Some(local) = std::env::var_os("LOCALAPPDATA") else {
        return;
    };
    let wt = PathBuf::from(local).join("Microsoft\\WindowsApps\\wt.exe");
    if std::fs::symlink_metadata(&wt).is_err() {
        return;
    }
    let alias = resolve(&wt).expect("wt alias");
    assert!(alias.app_id.contains("Terminal"), "{alias:?}");
    assert!(alias.target.is_absolute());
}

/// Every packaged (Store / MSIX) app the Start Menu lists, as
/// `(display name, app id)`. These have no shortcut files, so the shell's
/// Applications folder is the only place they can be found.
pub fn installed_apps() -> Vec<(String, String)> {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{BHID_EnumItems, IEnumShellItems, SIGDN_PARENTRELATIVEPARSING};
    let mut apps = Vec::new();
    let folder: Vec<u16> = "shell:AppsFolder".encode_utf16().chain([0]).collect();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let root: windows::core::Result<IShellItem> =
            SHCreateItemFromParsingName(PCWSTR(folder.as_ptr()), None);
        let listing: windows::core::Result<IEnumShellItems> =
            root.and_then(|f| f.BindToHandler(None, &BHID_EnumItems));
        let items = match listing {
            Ok(items) => items,
            Err(e) => {
                log::warn!("Could not list installed apps: {e}");
                return apps;
            }
        };
        let text = |item: &IShellItem, form| {
            let raw = item.GetDisplayName(form).ok()?;
            let s = raw.to_string().ok();
            CoTaskMemFree(Some(raw.0 as _));
            s
        };
        loop {
            let mut slot = [None];
            if items.Next(&mut slot, None).is_err() {
                break;
            }
            let Some(item) = slot[0].take() else { break };
            let (Some(name), Some(id)) = (
                text(&item, SIGDN_NORMALDISPLAY),
                text(&item, SIGDN_PARENTRELATIVEPARSING),
            ) else {
                continue;
            };
            // Packaged apps are `PackageFamily!App`; everything else in the
            // folder is a classic program the Start Menu scan already found.
            if id.contains('!') && !name.trim().is_empty() {
                apps.push((name, id));
            }
        }
    }
    apps
}

#[test]
fn packaged_apps_are_listed() {
    let apps = installed_apps();
    assert!(apps.iter().all(|(n, id)| !n.is_empty() && id.contains('!')));
}
