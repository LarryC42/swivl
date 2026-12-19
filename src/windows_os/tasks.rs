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
        if !owner.is_invalid() && owner.0 != std::ptr::null_mut() {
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

pub fn focus_window(hwnd_val: isize) {
    unsafe {
        let hwnd = HWND(hwnd_val as *mut std::ffi::c_void);
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
    }
}

pub fn close_window(hwnd_val: isize) {
    unsafe {
        let hwnd = HWND(hwnd_val as *mut std::ffi::c_void);
        let _ = PostMessageW(Some(hwnd), WM_CLOSE, Default::default(), Default::default());
    }
}
