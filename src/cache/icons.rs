use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS,
};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
use windows::Win32::UI::Shell::{
    ExtractIconExW, SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

pub struct IconCache {
    textures: HashMap<String, TextureHandle>,
    fallbacks: Vec<TextureHandle>,
    pending: HashSet<String>,
    no_custom_icon: HashSet<String>,
    req_tx: Sender<(String, PathBuf)>,
    res_rx: Receiver<(String, Option<ColorImage>)>,
}

impl IconCache {
    pub fn new() -> Self {
        let (req_tx, req_rx) = mpsc::channel::<(String, PathBuf)>();
        let (res_tx, res_rx) = mpsc::channel::<(String, Option<ColorImage>)>();

        thread::spawn(move || {
            while let Ok((key, path)) = req_rx.recv() {
                let img = extract_icon_rgba(&path);
                let _ = res_tx.send((key, img));
            }
        });

        Self {
            textures: HashMap::new(),
            fallbacks: Vec::new(),
            pending: HashSet::new(),
            no_custom_icon: HashSet::new(),
            req_tx,
            res_rx,
        }
    }

    pub fn poll(&mut self, ctx: &Context) {
        if self.fallbacks.is_empty() {
            let raw_icons: [&[u8]; 9] = [
                include_bytes!("../../app1.ico"),
                include_bytes!("../../app2.ico"),
                include_bytes!("../../app3.ico"),
                include_bytes!("../../app4.ico"),
                include_bytes!("../../app5.ico"),
                include_bytes!("../../app6.ico"),
                include_bytes!("../../app7.ico"),
                include_bytes!("../../app8.ico"),
                include_bytes!("../../app9.ico"),
            ];
            for (i, bytes) in raw_icons.iter().enumerate() {
                if let Ok(img) = image::load_from_memory(bytes) {
                    let rgba = img.into_rgba8();
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    let color_img = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                    self.fallbacks.push(ctx.load_texture(
                        format!("fallback_app_{}", i + 1),
                        color_img,
                        TextureOptions::LINEAR,
                    ));
                }
            }
        }

        while let Ok((key, maybe_img)) = self.res_rx.try_recv() {
            self.pending.remove(&key);
            if let Some(img) = maybe_img {
                let tex = ctx.load_texture(&key, img, TextureOptions::LINEAR);
                self.textures.insert(key, tex);
            } else {
                self.no_custom_icon.insert(key);
            }
        }
    }

    pub fn get_or_request(&mut self, path: &Path) -> Option<&TextureHandle> {
        let key = path.to_string_lossy().to_lowercase();
        if let Some(tex) = self.textures.get(&key) {
            return Some(tex);
        }
        if !self.no_custom_icon.contains(&key) && !self.pending.contains(&key) {
            self.pending.insert(key.clone());
            let _ = self.req_tx.send((key, path.to_path_buf()));
        }
        self.fallback_for(path)
    }

    fn fallback_for(&self, path: &Path) -> Option<&TextureHandle> {
        if self.fallbacks.is_empty() {
            return None;
        }
        let hash = path
            .to_string_lossy()
            .to_lowercase()
            .bytes()
            .fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
        Some(&self.fallbacks[hash % self.fallbacks.len()])
    }
}

fn extract_icon_rgba(path: &Path) -> Option<ColorImage> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    // Scripts don't have embedded icons; use our app1-9.ico fallback set directly
    if matches!(ext.as_str(), "cmd" | "bat" | "ps1") {
        return None;
    }

    let wide: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let hicon = if matches!(ext.as_str(), "exe" | "com" | "cpl" | "dll" | "ico") {
            // Check whether the binary actually contains an embedded icon resource.
            // If count == 0, Windows would otherwise return the generic white/blue window icon.
            let count = ExtractIconExW(windows::core::PCWSTR(wide.as_ptr()), -1, None, None, 0);
            if count == 0 {
                return None;
            }
            let mut large = HICON::default();
            let extracted = ExtractIconExW(
                windows::core::PCWSTR(wide.as_ptr()),
                0,
                Some(&mut large),
                None,
                1,
            );
            if extracted == 0 || large.is_invalid() {
                return None;
            }
            large
        } else {
            let mut shfi = SHFILEINFOW::default();
            let res = SHGetFileInfoW(
                windows::core::PCWSTR(wide.as_ptr()),
                FILE_ATTRIBUTE_NORMAL,
                Some(&mut shfi),
                std::mem::size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            );
            if res == 0 || shfi.hIcon.is_invalid() {
                return None;
            }
            shfi.hIcon
        };

        let mut icon_info = ICONINFO::default();
        if GetIconInfo(hicon, &mut icon_info).is_err() {
            let _ = DestroyIcon(hicon);
            return None;
        }

        let size = 32usize;
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size as i32,
                biHeight: -(size as i32), // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut pixels = vec![0u8; size * size * 4];
        let hdc = CreateCompatibleDC(None);
        let ok = if !icon_info.hbmColor.is_invalid() {
            GetDIBits(
                hdc,
                icon_info.hbmColor,
                0,
                size as u32,
                Some(pixels.as_mut_ptr() as *mut std::ffi::c_void),
                &mut bmi,
                DIB_RGB_COLORS,
            ) != 0
        } else {
            false
        };

        let _ = DeleteDC(hdc);
        if !icon_info.hbmColor.is_invalid() {
            let _ = DeleteObject(icon_info.hbmColor.into());
        }
        if !icon_info.hbmMask.is_invalid() {
            let _ = DeleteObject(icon_info.hbmMask.into());
        }
        let _ = DestroyIcon(hicon);

        if !ok {
            return None;
        }

        // Convert BGRA -> RGBA
        for chunk in pixels.chunks_exact_mut(4) {
            chunk.swap(0, 2);
        }

        Some(ColorImage::from_rgba_unmultiplied([size, size], &pixels))
    }
}
