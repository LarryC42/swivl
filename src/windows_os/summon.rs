//! Observe a modifier-only tap without taking ownership of Windows shortcuts.
use std::{
    cell::RefCell,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    UI::WindowsAndMessaging::*,
};

#[derive(Default)]
struct Tap {
    held: u8,
    started: Option<Instant>,
    paired: bool,
}

impl Tap {
    fn event(&mut self, key: u32, down: bool, now: Instant) -> bool {
        let bit = match key {
            0xA2 => 1,
            0xA3 => 2,
            0x5B => 4,
            0x5C => 8,
            _ => {
                if down {
                    self.started = None;
                }
                return false;
            }
        };
        if down {
            if self.held == 0 {
                self.started = Some(now);
            }
            self.held |= bit;
            self.paired |= self.held & 3 != 0 && self.held & 12 != 0;
            false
        } else {
            self.held &= !bit;
            if self.held != 0 {
                return false;
            }
            let fire = self.paired
                && self
                    .started
                    .is_some_and(|start| now.duration_since(start) <= Duration::from_millis(650));
            *self = Self::default();
            fire
        }
    }
}

thread_local! {
    static STATE:RefCell<Option<(Tap,isize)>>=const {RefCell::new(None)};
}

unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == 0 {
        let event = &*(l.0 as *const KBDLLHOOKSTRUCT);
        let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        STATE.with_borrow_mut(|state| {
            if let Some((tap, hwnd)) = state {
                if tap.event(event.vkCode, down, Instant::now()) {
                    let _ = PostMessageW(
                        Some(windows::Win32::Foundation::HWND(*hwnd as _)),
                        super::tray::SUMMON,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
        });
    }
    CallNextHookEx(None, code, w, l)
}

pub fn listen(hwnd: isize) {
    std::thread::spawn(move || unsafe {
        STATE.set(Some((Tap::default(), hwnd)));
        let hook = match SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0) {
            Ok(h) => h,
            Err(e) => {
                log::warn!("Ctrl+Win unavailable: {e}");
                return;
            }
        };
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = DispatchMessageW(&msg);
        }
        let _ = UnhookWindowsHookEx(hook);
    });
}

#[test]
fn only_short_modifier_pairs_summon() {
    let start = Instant::now();
    for (first, second) in [(0xA2, 0x5B), (0x5C, 0xA3)] {
        for (extra, delay, expected) in
            [(false, 200, true), (true, 120, false), (false, 900, false)]
        {
            let mut tap = Tap::default();
            assert!(!tap.event(first, true, start));
            assert!(!tap.event(second, true, start));
            if extra {
                assert!(!tap.event(0x27, true, start));
            }
            assert!(!tap.event(first, false, start));
            assert_eq!(
                tap.event(second, false, start + Duration::from_millis(delay)),
                expected
            );
        }
    }
}
