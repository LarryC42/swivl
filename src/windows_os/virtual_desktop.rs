use crate::model::{RunningEntry, VirtualDesktopInfo};
use windows::core::GUID;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_BINARY,
    REG_SZ,
};
use windows::Win32::UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager};

const VD_REG_PATH: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops";

pub fn enumerate_virtual_desktops() -> Vec<VirtualDesktopInfo> {
    let ids = read_reg_guids(VD_REG_PATH, "VirtualDesktopIDs");
    let current = read_reg_guids(VD_REG_PATH, "CurrentVirtualDesktop")
        .into_iter()
        .next();

    if ids.is_empty() {
        return vec![VirtualDesktopInfo {
            index: 0,
            id: "default".to_string(),
            name: "Desktop 1".to_string(),
            is_current: true,
            window_count: 0,
        }];
    }

    ids.into_iter()
        .enumerate()
        .map(|(i, guid)| {
            let guid_str = format_guid(&guid);
            let custom_name = read_desktop_name(&guid_str);
            let name = custom_name.unwrap_or_else(|| format!("Desktop {}", i + 1));
            let is_current = current.as_ref().is_some_and(|c| c == &guid);
            VirtualDesktopInfo {
                index: i,
                id: guid_str,
                name,
                is_current,
                window_count: 0,
            }
        })
        .collect()
}

pub fn assign_window_desktops(entries: &mut [RunningEntry], desktops: &mut [VirtualDesktopInfo]) {
    if desktops.len() == 1 && desktops[0].id == "default" {
        desktops[0].window_count = entries.len();
        for entry in entries.iter_mut() {
            entry.desktop_index = Some(0);
            entry.desktop_name = Some(desktops[0].name.clone());
        }
        return;
    }

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(manager): Result<IVirtualDesktopManager, _> =
            CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_ALL)
        else {
            return;
        };

        for entry in entries.iter_mut() {
            let hwnd = HWND(entry.hwnd as *mut std::ffi::c_void);
            if let Ok(guid) = manager.GetWindowDesktopId(hwnd) {
                let guid_str = format_guid(&guid);
                if let Some(d) = desktops.iter_mut().find(|d| d.id == guid_str) {
                    entry.desktop_index = Some(d.index);
                    entry.desktop_name = Some(d.name.clone());
                    d.window_count += 1;
                }
            }
        }
    }
}

fn format_guid(g: &GUID) -> String {
    format!(
        "{{{0:08X}-{1:04X}-{2:04X}-{3:02X}{4:02X}-{5:02X}{6:02X}{7:02X}{8:02X}{9:02X}{10:02X}}}",
        g.data1,
        g.data2,
        g.data3,
        g.data4[0],
        g.data4[1],
        g.data4[2],
        g.data4[3],
        g.data4[4],
        g.data4[5],
        g.data4[6],
        g.data4[7],
    )
}

fn read_reg_guids(subkey: &str, value_name: &str) -> Vec<GUID> {
    let wide_key: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    let wide_val: Vec<u16> = value_name.encode_utf16().chain(std::iter::once(0)).collect();

    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            windows::core::PCWSTR(wide_key.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return Vec::new();
        }

        let mut data_type = REG_BINARY;
        let mut size: u32 = 0;
        let _ = RegQueryValueExW(
            hkey,
            windows::core::PCWSTR(wide_val.as_ptr()),
            None,
            Some(&mut data_type),
            None,
            Some(&mut size),
        );

        let mut result = Vec::new();
        if size >= 16 && size % 16 == 0 {
            let mut buf = vec![0u8; size as usize];
            if RegQueryValueExW(
                hkey,
                windows::core::PCWSTR(wide_val.as_ptr()),
                None,
                Some(&mut data_type),
                Some(buf.as_mut_ptr()),
                Some(&mut size),
            )
            .is_ok()
            {
                for chunk in buf.chunks_exact(16) {
                    let g = GUID::from_values(
                        u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]),
                        u16::from_le_bytes([chunk[4], chunk[5]]),
                        u16::from_le_bytes([chunk[6], chunk[7]]),
                        [
                            chunk[8], chunk[9], chunk[10], chunk[11], chunk[12], chunk[13],
                            chunk[14], chunk[15],
                        ],
                    );
                    result.push(g);
                }
            }
        }

        let _ = RegCloseKey(hkey);
        result
    }
}

fn read_desktop_name(guid_str: &str) -> Option<String> {
    let subkey = format!("{VD_REG_PATH}\\Desktops\\{guid_str}");
    let wide_key: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    let wide_val: Vec<u16> = "Name".encode_utf16().chain(std::iter::once(0)).collect();

    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            windows::core::PCWSTR(wide_key.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return None;
        }

        let mut data_type = REG_SZ;
        let mut size: u32 = 0;
        let _ = RegQueryValueExW(
            hkey,
            windows::core::PCWSTR(wide_val.as_ptr()),
            None,
            Some(&mut data_type),
            None,
            Some(&mut size),
        );

        let mut name = None;
        if size > 2 {
            let mut buf = vec![0u8; size as usize];
            if RegQueryValueExW(
                hkey,
                windows::core::PCWSTR(wide_val.as_ptr()),
                None,
                Some(&mut data_type),
                Some(buf.as_mut_ptr()),
                Some(&mut size),
            )
            .is_ok()
            {
                let u16_slice: Vec<u16> = buf
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .take_while(|&c| c != 0)
                    .collect();
                let s = String::from_utf16_lossy(&u16_slice);
                if !s.trim().is_empty() {
                    name = Some(s);
                }
            }
        }

        let _ = RegCloseKey(hkey);
        name
    }
}
