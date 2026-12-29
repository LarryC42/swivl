use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::cell::Cell;
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

const ICON_EVENT: u32 = WM_APP + 210;
pub(super) const SUMMON: u32 = WM_APP + 211;

/// Debug builds get their own identity so a development copy can run beside
/// the installed one.
const INSTANCE: PCWSTR = if cfg!(debug_assertions) {
    w!("Swivl.Instance.Dev")
} else {
    w!("Swivl.Instance")
};

/// Claim the single-instance slot. If another Swivl already holds it, ask
/// that one to come forward and return true so this process can exit.
pub fn summon_existing() -> bool {
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    unsafe {
        // The handle is deliberately kept for the life of the process.
        let claimed = windows::Win32::System::Threading::CreateMutexW(None, true, INSTANCE);
        if claimed.is_ok() && GetLastError() != ERROR_ALREADY_EXISTS {
            return false;
        }
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        summon();
        true
    }
}

/// Ask the running Swivl, which may be this one, to come forward.
pub fn summon() {
    unsafe {
        let message = RegisterWindowMessageW(INSTANCE);
        let _ = PostMessageW(Some(HWND_BROADCAST), message, WPARAM(0), LPARAM(0));
    }
}

thread_local! {
    static SECOND_LAUNCH:Cell<u32>=const{Cell::new(0)};
    static EXIT:Cell<bool>=const{Cell::new(false)};
    static READY:Cell<bool>=const{Cell::new(false)};
    static RESTART:Cell<u32>=const{Cell::new(0)};
    static RESTORED:Cell<bool>=const{Cell::new(false)};
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    }
}

unsafe fn install(hwnd: HWND) -> bool {
    let mut icon = data(hwnd);
    icon.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    icon.uCallbackMessage = ICON_EVENT;
    let module = GetModuleHandleW(None).ok().map(Into::into);
    icon.hIcon = LoadIconW(module, PCWSTR(std::ptr::without_provenance(1)))
        .or_else(|_| LoadIconW(None, IDI_APPLICATION))
        .unwrap_or_default();
    for (dst, ch) in icon
        .szTip
        .iter_mut()
        .zip("Swivl  |  Ctrl + Win".encode_utf16())
    {
        *dst = ch;
    }
    Shell_NotifyIconW(NIM_ADD, &icon).as_bool()
}

unsafe fn restore(hwnd: HWND) {
    RESTORED.set(true);
    let _ = ShowWindow(
        hwnd,
        if IsIconic(hwnd).as_bool() {
            SW_RESTORE
        } else {
            SW_SHOW
        },
    );
    let _ = SetForegroundWindow(hwnd);
    let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false);
}

unsafe fn menu(hwnd: HWND) {
    let Ok(menu) = CreatePopupMenu() else {
        return;
    };
    let _ = AppendMenuW(menu, MF_STRING, 1, w!("Open Swivl\tCtrl + Win"));
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
    let _ = AppendMenuW(menu, MF_STRING, 2, w!("Exit Swivl"));
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let choice = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        pt.x,
        pt.y,
        None,
        hwnd,
        None,
    )
    .0;
    let _ = DestroyMenu(menu);
    let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    match choice {
        1 => restore(hwnd),
        2 => {
            EXIT.set(true);
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        _ => {}
    }
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    match msg {
        SUMMON => {
            restore(hwnd);
            return LRESULT(0);
        }
        ICON_EVENT => {
            match l.0 as u32 {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => restore(hwnd),
                WM_RBUTTONUP => menu(hwnd),
                _ => {}
            }
            return LRESULT(0);
        }
        WM_NCDESTROY => {
            let _ = Shell_NotifyIconW(NIM_DELETE, &data(hwnd));
            let _ = RemoveWindowSubclass(hwnd, Some(procedure), 1);
        }
        _ if msg != 0 && msg == SECOND_LAUNCH.get() => {
            restore(hwnd);
            return LRESULT(0);
        }
        _ if msg != 0 && msg == RESTART.get() => {
            READY.set(install(hwnd));
            if !READY.get() {
                restore(hwnd);
            }
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, w, l)
}

pub struct Tray(isize);
impl Tray {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let Ok(handle) = cc.window_handle() else {
            return Self(0);
        };
        let RawWindowHandle::Win32(raw) = handle.as_raw() else {
            return Self(0);
        };
        let hwnd = HWND(raw.hwnd.get() as _);
        unsafe {
            if !SetWindowSubclass(hwnd, Some(procedure), 1, 0).as_bool() {
                log::warn!("Could not attach Swivl tray controls");
                return Self(0);
            }
            RESTART.set(RegisterWindowMessageW(w!("TaskbarCreated")));
            SECOND_LAUNCH.set(RegisterWindowMessageW(INSTANCE));
            READY.set(install(hwnd));
            if !READY.get() {
                log::warn!("Tray unavailable, using taskbar minimize");
            }
        }
        // Windows 11 rounds the frameless window and gives it a real shadow.
        unsafe {
            use windows::Win32::Graphics::Dwm::*;
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &round as *const _ as _,
                std::mem::size_of_val(&round) as u32,
            );
        }
        super::summon::listen(raw.hwnd.get());
        Self(raw.hwnd.get())
    }
    pub fn restored(&self) -> bool {
        RESTORED.replace(false)
    }
    pub fn intercept_close(&self) -> bool {
        READY.get() && !EXIT.get()
    }
    pub fn hide(&self) {
        if self.0 != 0 {
            unsafe {
                let _ = ShowWindow(
                    HWND(self.0 as _),
                    if READY.get() { SW_HIDE } else { SW_MINIMIZE },
                );
            }
        }
    }
}
