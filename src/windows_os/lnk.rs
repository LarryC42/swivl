use std::path::{Path, PathBuf};
use windows::core::Interface;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink, SLGP_RAWPATH};

pub struct ResolvedShortcut {
    pub target: PathBuf,
    pub args: Option<String>,
    pub working_dir: Option<PathBuf>,
}

pub fn resolve_lnk(lnk_path: &Path) -> Option<ResolvedShortcut> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let shell_link: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let persist: IPersistFile = shell_link.cast().ok()?;

        let wide_path: Vec<u16> = lnk_path
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        persist
            .Load(windows::core::PCWSTR(wide_path.as_ptr()), STGM_READ)
            .ok()?;

        let mut target_buf = vec![0u16; 1024];
        if shell_link
            .GetPath(&mut target_buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .is_err()
        {
            return None;
        }
        let target_str = utf16_to_string(&target_buf);
        if target_str.is_empty() {
            return None;
        }

        let mut args_buf = vec![0u16; 1024];
        let args = if shell_link.GetArguments(&mut args_buf).is_ok() {
            let s = utf16_to_string(&args_buf);
            if s.is_empty() { None } else { Some(s) }
        } else {
            None
        };

        let mut dir_buf = vec![0u16; 1024];
        let working_dir = if shell_link.GetWorkingDirectory(&mut dir_buf).is_ok() {
            let s = utf16_to_string(&dir_buf);
            if s.is_empty() { None } else { Some(PathBuf::from(s)) }
        } else {
            None
        };

        Some(ResolvedShortcut {
            target: PathBuf::from(target_str),
            args,
            working_dir,
        })
    }
}

fn utf16_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len]).trim().to_string()
}
