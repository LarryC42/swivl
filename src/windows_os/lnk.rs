use std::path::{Path, PathBuf};
use windows::core::{Interface, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, SHLoadIndirectString, ShellLink, SLGP_RAWPATH};

/// Everything a shortcut says about itself, whether or not it has a file target.
#[derive(Default)]
pub struct LnkInfo {
    pub target: Option<PathBuf>,
    pub args: Option<String>,
    pub working_dir: Option<PathBuf>,
    #[allow(dead_code)]
    pub comment: Option<String>,
    pub icon: Option<(PathBuf, i32)>,
}

pub fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// Replace `%NAME%` with the environment variable of that name.
pub fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let tail = &rest[start + 1..];
        match tail.find('%') {
            Some(end) => {
                match std::env::var(&tail[..end]) {
                    Ok(v) => out.push_str(&v),
                    Err(_) => {
                        out.push('%');
                        out.push_str(&tail[..=end]);
                    }
                }
                rest = &tail[end + 1..];
            }
            None => {
                out.push('%');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Resolve `@file.dll,-123` style resource strings into readable text.
pub fn indirect_string(s: &str) -> Option<String> {
    if !s.starts_with('@') {
        return Some(s.to_string());
    }
    let src = wide(std::ffi::OsStr::new(s));
    let mut buf = vec![0u16; 512];
    unsafe { SHLoadIndirectString(PCWSTR(src.as_ptr()), &mut buf, None).ok()? };
    Some(utf16_to_string(&buf)).filter(|s| !s.is_empty() && !s.starts_with('@'))
}

pub fn read_lnk(lnk_path: &Path) -> Option<LnkInfo> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let shell_link: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let persist: IPersistFile = shell_link.cast().ok()?;
        let wide_path = wide(lnk_path.as_os_str());
        persist.Load(PCWSTR(wide_path.as_ptr()), STGM_READ).ok()?;

        let text = |ok: bool, buf: &[u16]| {
            Some(utf16_to_string(buf)).filter(|s| ok && !s.is_empty())
        };
        let mut buf = vec![0u16; 1024];
        let ok = shell_link
            .GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .is_ok();
        let target = text(ok, &buf).map(|s| PathBuf::from(expand_env(&s)));

        let mut buf = vec![0u16; 1024];
        let ok = shell_link.GetArguments(&mut buf).is_ok();
        let args = text(ok, &buf);

        let mut buf = vec![0u16; 1024];
        let ok = shell_link.GetWorkingDirectory(&mut buf).is_ok();
        let working_dir = text(ok, &buf).map(|s| PathBuf::from(expand_env(&s)));

        let mut buf = vec![0u16; 1024];
        let ok = shell_link.GetDescription(&mut buf).is_ok();
        let comment = text(ok, &buf).and_then(|s| indirect_string(&s));

        let mut buf = vec![0u16; 1024];
        let mut index = 0i32;
        let ok = shell_link.GetIconLocation(&mut buf, &mut index).is_ok();
        let icon = text(ok, &buf).map(|s| (PathBuf::from(expand_env(&s)), index));

        Some(LnkInfo {
            target,
            args,
            working_dir,
            comment,
            icon,
        })
    }
}

fn utf16_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len]).trim().to_string()
}

#[test]
fn environment_references_expand() {
    std::env::set_var("SWIVL_TEST_DIR", "C:\\Apps");
    assert_eq!(expand_env("%SWIVL_TEST_DIR%\\a.exe"), "C:\\Apps\\a.exe");
    assert_eq!(expand_env("100% %NO_SUCH_SWIVL_VAR% done"), "100% %NO_SUCH_SWIVL_VAR% done");
}
