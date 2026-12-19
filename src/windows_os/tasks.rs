use crate::model::RunningEntry;
use std::path::PathBuf;
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, TRUE};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindow, GetWindowLongW, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, SetForegroundWindow,
    ShowWindow, GWL_EXSTYLE, GW_OWNER, SW_RESTORE, WM_CLOSE, WS_EX_TOOLWINDOW,
};

struct EnumState {
    self_pid: u32,
    entries: Vec<RunningEntry>,
}

pub fn enumerate_running_windows() -> Vec<RunningEntry> {
    let mut state = EnumState {
        self_pid: std::process::id(),
        entries: Vec::new(),
    };

    unsafe {
        let _ = EnumWindows(
            Some(enum_window_proc),
            LPARAM(&mut state as *mut EnumState as isize),
        );
    }

    state.entries
}

unsafe extern "system" fn enum_window_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let state = &mut *(lparam.0 as *mut EnumState);

    if !IsWindowVisible(hwnd).as_bool() {
        return TRUE;
    }

    let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if (ex_style & WS_EX_TOOLWINDOW.0) != 0 {
        return TRUE;
    }

    if let Ok(owner) = GetWindow(hwnd, GW_OWNER) {
        if !owner.is_invalid() && !owner.0.is_null() {
            return TRUE;
        }
    }

    let title_len = GetWindowTextLengthW(hwnd);
    if title_len <= 0 {
        return TRUE;
    }

    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 || pid == state.self_pid {
        return TRUE;
    }

    let mut buf = vec![0u16; (title_len + 1) as usize];
    let copied = GetWindowTextW(hwnd, &mut buf);
    if copied <= 0 {
        return TRUE;
    }
    let title = String::from_utf16_lossy(&buf[..copied as usize]);
    if title.trim().is_empty() || title == "Program Manager" {
        return TRUE;
    }

    let exe_path = get_process_exe_path(pid);
    let exe_name = exe_path
        .as_ref()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("unknown.exe")
        .to_string();

    let mru_rank = state.entries.len();
    state.entries.push(RunningEntry {
        hwnd: hwnd.0 as isize,
        pid,
        title,
        custom_name: None,
        exe_path,
        exe_name,
        app_name: String::new(),
        desktop_index: None,
        desktop_name: None,
        mru_rank,
    });

    TRUE
}

fn get_process_exe_path(pid: u32) -> Option<PathBuf> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = windows::Win32::Foundation::CloseHandle(handle);
        if ok && size > 0 {
            Some(PathBuf::from(String::from_utf16_lossy(
                &buf[..size as usize],
            )))
        } else {
            None
        }
    }
}

pub fn focus_window(hwnd_val: isize) -> bool {
    unsafe {
        let hwnd = HWND(hwnd_val as *mut std::ffi::c_void);
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        SetForegroundWindow(hwnd).as_bool()
    }
}

pub fn close_window(hwnd_val: isize) {
    unsafe {
        let hwnd = HWND(hwnd_val as *mut std::ffi::c_void);
        let _ = PostMessageW(Some(hwnd), WM_CLOSE, Default::default(), Default::default());
    }
}

/// Ask the Windows shell to open the target, preserving shortcut arguments.
/// A return value above 32 indicates that the shell accepted the request.
pub fn launch(item: &crate::model::AppEntry) -> Result<(), isize> {
    use windows::{
        core::{HSTRING, PCWSTR},
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };
    let target = HSTRING::from(item.path.as_os_str());
    let args = item.args.as_deref().map(HSTRING::from);
    let directory = item
        .working_dir
        .as_ref()
        .map(|dir| HSTRING::from(dir.as_os_str()));
    let optional = |value: &Option<HSTRING>| {
        value
            .as_ref()
            .map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()))
    };
    let code = unsafe {
        ShellExecuteW(
            None,
            None,
            &target,
            optional(&args),
            optional(&directory),
            SW_SHOWNORMAL,
        )
    }
    .0 as isize;
    if code > 32 {
        Ok(())
    } else {
        Err(code)
    }
}

/// The program's own name for itself, falling back to a tidy file name.
pub fn app_display_name(exe: &std::path::Path) -> String {
    let stem = exe
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    if stem.eq_ignore_ascii_case("ApplicationFrameHost") {
        return "Windows app".into();
    }
    let info = super::version::file_info(exe).unwrap_or_default();
    [info.description, info.product]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or(stem)
}
