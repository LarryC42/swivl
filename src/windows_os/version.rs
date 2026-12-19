//! What a program says it is: the strings in its version resource.
use super::lnk::wide;
use std::path::Path;
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};

#[derive(Default, Debug)]
pub struct FileInfo {
    pub description: String,
    pub product: String,
    #[allow(dead_code)]
    pub company: String,
}

pub fn file_info(path: &Path) -> Option<FileInfo> {
    let file = wide(path.as_os_str());
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(file.as_ptr()), None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(PCWSTR(file.as_ptr()), None, size, data.as_mut_ptr() as _).ok()?;

        let query = |key: &str| -> Option<&[u16]> {
            let key = wide(std::ffi::OsStr::new(key));
            let mut ptr = std::ptr::null_mut();
            let mut len = 0u32;
            let ok = VerQueryValueW(data.as_ptr() as _, PCWSTR(key.as_ptr()), &mut ptr, &mut len);
            (ok.as_bool() && !ptr.is_null() && len > 0)
                .then(|| std::slice::from_raw_parts(ptr as *const u16, len as usize))
        };
        let mut tables = vec!["040904b0".to_string(), "040904e4".into(), "000004b0".into()];
        if let Some(t) = query("\\VarFileInfo\\Translation") {
            if t.len() >= 2 {
                tables.insert(0, format!("{:04x}{:04x}", t[0], t[1]));
            }
        }
        let read = |name: &str| {
            tables
                .iter()
                .find_map(|t| query(&format!("\\StringFileInfo\\{t}\\{name}")))
                .map(|s| {
                    let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
                    String::from_utf16_lossy(&s[..end]).trim().to_string()
                })
                .unwrap_or_default()
        };
        Some(FileInfo {
            description: read("FileDescription"),
            product: read("ProductName"),
            company: read("CompanyName"),
        })
    }
}

#[test]
fn system_binaries_describe_themselves() {
    let root = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into());
    let info = file_info(&Path::new(&root).join("System32").join("cmd.exe")).unwrap();
    assert!(!info.description.is_empty(), "{info:?}");
    assert!(info.company.contains("Microsoft"), "{info:?}");
}
