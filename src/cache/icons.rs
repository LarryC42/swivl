//! High-resolution icons, resampled to the exact pixel sizes the cards use
//! so they land crisp, plus the dominant colour each card is lit with.
use crate::ui::theme::NEUTRAL_TINT;
use crate::windows_os::lnk::{read_lnk, wide};
use egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions};
use image::{imageops, RgbaImage};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use windows::core::PCWSTR;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows::Win32::Storage::FileSystem::SearchPathW;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{
    ExtractIconExW, IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK,
    SIIGBF_ICONONLY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, GetIconInfo, PrivateExtractIconsW, HICON, ICONINFO,
};

/// Icon edge in points on a resting card and on the focused card.
pub const ICON_SMALL: f32 = 34.0;
pub const ICON_LARGE: f32 = 60.0;
const SOURCE: i32 = 256;

pub struct IconSet {
    pub small: TextureHandle,
    pub large: TextureHandle,
    pub tint: Color32,
}

struct Rendered {
    small: ColorImage,
    large: ColorImage,
    tint: Color32,
}

pub struct IconCache {
    icons: HashMap<String, IconSet>,
    fallbacks: Vec<IconSet>,
    pending: HashSet<String>,
    no_custom_icon: HashSet<String>,
    req_tx: Sender<(String, PathBuf, f32)>,
    res_rx: Receiver<(String, Option<Rendered>)>,
}

impl IconCache {
    pub fn new() -> Self {
        let (req_tx, req_rx) = mpsc::channel::<(String, PathBuf, f32)>();
        let (res_tx, res_rx) = mpsc::channel();

        thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            while let Ok((key, path, scale)) = req_rx.recv() {
                let rendered = extract_icon(&path, 0).map(|img| render(&img, scale));
                if res_tx.send((key, rendered)).is_err() {
                    break;
                }
            }
        });

        Self {
            icons: HashMap::new(),
            fallbacks: Vec::new(),
            pending: HashSet::new(),
            no_custom_icon: HashSet::new(),
            req_tx,
            res_rx,
        }
    }

    fn upload(ctx: &Context, key: &str, r: Rendered) -> IconSet {
        IconSet {
            small: ctx.load_texture(format!("{key}#s"), r.small, TextureOptions::LINEAR),
            large: ctx.load_texture(format!("{key}#l"), r.large, TextureOptions::LINEAR),
            tint: r.tint,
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
                    let rendered = render(&img.into_rgba8(), ctx.pixels_per_point());
                    self.fallbacks
                        .push(Self::upload(ctx, &format!("fallback_app_{}", i + 1), rendered));
                }
            }
        }

        let mut fresh = false;
        while let Ok((key, rendered)) = self.res_rx.try_recv() {
            self.pending.remove(&key);
            match rendered {
                Some(r) => {
                    let set = Self::upload(ctx, &key, r);
                    self.icons.insert(key, set);
                }
                None => {
                    self.no_custom_icon.insert(key);
                }
            }
            fresh = true;
        }
        if fresh {
            ctx.request_repaint();
        }
    }

    pub fn request(&mut self, path: &Path, scale: f32) {
        let key = path.to_string_lossy().to_lowercase();
        if !self.icons.contains_key(&key)
            && !self.no_custom_icon.contains(&key)
            && self.pending.insert(key.clone())
        {
            let _ = self.req_tx.send((key, path.to_path_buf(), scale));
        }
    }

    pub fn get(&self, path: &Path) -> Option<&IconSet> {
        let key = path.to_string_lossy().to_lowercase();
        self.icons.get(&key).or_else(|| {
            if self.fallbacks.is_empty() {
                return None;
            }
            let hash = key
                .bytes()
                .fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
            Some(&self.fallbacks[hash % self.fallbacks.len()])
        })
    }
}

/// The artwork of a file as a PNG, as large as it has it. For a worker thread.
pub fn picture_png(path: &Path) -> Option<Vec<u8>> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let picture = extract_icon(path, 0)?;
    let mut png = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

/// Resample in premultiplied space so transparent edges never fringe dark.
fn render(src: &RgbaImage, scale: f32) -> Rendered {
    let mut pre = src.clone();
    for p in pre.pixels_mut() {
        let a = p[3] as u32;
        for c in 0..3 {
            p[c] = ((p[c] as u32 * a + 127) / 255) as u8;
        }
    }
    let sized = |points: f32| {
        let n = ((points * scale).round() as u32).max(8);
        let filter = if n < pre.width() {
            imageops::FilterType::Lanczos3
        } else {
            imageops::FilterType::CatmullRom
        };
        let mut out = imageops::resize(&pre, n, n, filter);
        for p in out.pixels_mut() {
            let a = p[3];
            for c in 0..3 {
                p[c] = p[c].min(a);
            }
        }
        ColorImage::from_rgba_premultiplied([n as usize, n as usize], out.as_raw())
    };
    Rendered {
        small: sized(ICON_SMALL),
        large: sized(ICON_LARGE),
        tint: dominant_tint(src),
    }
}

fn hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d < 1e-5 {
        0.
    } else if max == r {
        ((g - b) / d).rem_euclid(6.)
    } else if max == g {
        (b - r) / d + 2.
    } else {
        (r - g) / d + 4.
    } / 6.;
    (h, if max > 0. { d / max } else { 0. }, max)
}

/// The most prominent hue in the icon, pushed to a luminous accent.
pub fn dominant_tint(img: &RgbaImage) -> Color32 {
    const BINS: usize = 12;
    let mut bins = [[0f32; 4]; BINS];
    let step = (img.width() / 48).max(1) as usize;
    for (x, y, p) in img.enumerate_pixels() {
        if !(x as usize).is_multiple_of(step) || !(y as usize).is_multiple_of(step) || p[3] < 128
        {
            continue;
        }
        let (r, g, b) = (p[0] as f32 / 255., p[1] as f32 / 255., p[2] as f32 / 255.);
        let (h, s, v) = hsv(r, g, b);
        if s < 0.22 || v < 0.2 {
            continue;
        }
        let w = s * s * v;
        let bin = &mut bins[((h * BINS as f32) as usize).min(BINS - 1)];
        bin[0] += r * w;
        bin[1] += g * w;
        bin[2] += b * w;
        bin[3] += w;
    }
    let total: f32 = bins.iter().map(|b| b[3]).sum();
    let best = bins
        .iter()
        .max_by(|a, b| a[3].total_cmp(&b[3]))
        .copied()
        .unwrap_or_default();
    if total < 4. || best[3] <= 0. {
        return NEUTRAL_TINT;
    }
    let (h, s, _) = hsv(best[0] / best[3], best[1] / best[3], best[2] / best[3]);
    let c = egui::ecolor::Hsva::new(h, s.clamp(0.5, 0.82), 1., 1.);
    Color32::from(c)
}

/// A bare command name resolves the way the shell would find it.
fn locate(path: &Path) -> PathBuf {
    if path.components().count() > 1 || path.as_os_str().is_empty() {
        return path.to_path_buf();
    }
    let name = wide(path.as_os_str());
    let ext = wide(std::ffi::OsStr::new(".exe"));
    let mut buf = vec![0u16; 520];
    let n = unsafe {
        SearchPathW(
            PCWSTR::null(),
            PCWSTR(name.as_ptr()),
            PCWSTR(ext.as_ptr()),
            Some(&mut buf),
            None,
        )
    } as usize;
    if n == 0 || n >= buf.len() {
        return path.to_path_buf();
    }
    PathBuf::from(String::from_utf16_lossy(&buf[..n]))
}

fn extract_icon(path: &Path, depth: u8) -> Option<RgbaImage> {
    if path.to_string_lossy().starts_with("shell:") {
        return shell_image(path);
    }
    let path = locate(path);
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        // Scripts carry no artwork; the built-in set gives them character.
        "cmd" | "bat" | "ps1" => None,
        "lnk" if depth < 3 => {
            let info = read_lnk(&path)?;
            if let Some((file, index)) = info.icon {
                if let Some(img) = module_icon(&locate(&file), index) {
                    return Some(img);
                }
            }
            match info.target {
                Some(target) => extract_icon(&target, depth + 1),
                None => shell_image(&path),
            }
        }
        "exe" | "com" if crate::windows_os::appalias::resolve(&path).is_some() => {
            // A Store alias has no artwork of its own: use the app's tile, or
            // failing that the program it starts.
            let alias = crate::windows_os::appalias::resolve(&path)?;
            shell_image(&alias.shell_path()).or_else(|| module_icon(&alias.target, 0))
        }
        "exe" | "com" | "cpl" | "dll" | "ico" => module_icon(&path, 0).or_else(|| {
            // Store app aliases are empty stubs; only the shell knows their art.
            path.to_string_lossy()
                .to_ascii_lowercase()
                .contains("\\windowsapps\\")
                .then(|| shell_image(&path))
                .flatten()
        }),
        _ => shell_image(&path),
    }
}

/// Pull the largest icon out of a binary; `None` when it has none of its own.
fn module_icon(path: &Path, index: i32) -> Option<RgbaImage> {
    let file = wide(path.as_os_str());
    if file.len() > 260 {
        return None;
    }
    unsafe {
        if ExtractIconExW(PCWSTR(file.as_ptr()), -1, None, None, 0) == 0 {
            return None;
        }
        let mut name = [0u16; 260];
        name[..file.len()].copy_from_slice(&file);
        let mut icons = [HICON::default()];
        let got = PrivateExtractIconsW(&name, index, SOURCE, SOURCE, Some(&mut icons), None, 0);
        if got == 0 || got == u32::MAX || icons[0].is_invalid() {
            return None;
        }
        let mut info = ICONINFO::default();
        let img = if GetIconInfo(icons[0], &mut info).is_ok() {
            let color = bitmap_pixels(info.hbmColor);
            let mask = bitmap_pixels(info.hbmMask);
            for bmp in [info.hbmColor, info.hbmMask] {
                if !bmp.is_invalid() {
                    let _ = DeleteObject(bmp.into());
                }
            }
            color.map(|mut img| {
                // Icons without an alpha channel rely on their mask instead.
                if img.pixels().all(|p| p[3] == 0) {
                    for (x, y, p) in img.enumerate_pixels_mut() {
                        let hidden = mask
                            .as_ref()
                            .and_then(|m| m.get_pixel_checked(x, y))
                            .is_some_and(|m| m[0] > 127);
                        p[3] = if hidden { 0 } else { 255 };
                    }
                }
                img
            })
        } else {
            None
        };
        let _ = DestroyIcon(icons[0]);
        img
    }
}

/// Ask the shell for an item's icon (folders, documents, store apps).
fn shell_image(path: &Path) -> Option<RgbaImage> {
    let file = wide(path.as_os_str());
    unsafe {
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(file.as_ptr()), None).ok()?;
        let bitmap = factory
            .GetImage(
                SIZE {
                    cx: SOURCE,
                    cy: SOURCE,
                },
                SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK,
            )
            .ok()?;
        let img = bitmap_pixels(bitmap);
        let _ = DeleteObject(bitmap.into());
        let mut img = img?;
        if img.pixels().all(|p| p[3] == 0) {
            for p in img.pixels_mut() {
                p[3] = 255;
            }
        } else {
            // Shell bitmaps arrive premultiplied.
            for p in img.pixels_mut() {
                let a = p[3] as u32;
                for c in 0..3 {
                    let straight = (p[c] as u32 * 255 + a / 2).checked_div(a);
                    p[c] = straight.unwrap_or(0).min(255) as u8;
                }
            }
        }
        Some(img)
    }
}

unsafe fn bitmap_pixels(bitmap: HBITMAP) -> Option<RgbaImage> {
    if bitmap.is_invalid() {
        return None;
    }
    let mut bm = BITMAP::default();
    if GetObjectW(
        bitmap.into(),
        std::mem::size_of::<BITMAP>() as i32,
        Some(&mut bm as *mut BITMAP as _),
    ) == 0
    {
        return None;
    }
    let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
    if w <= 0 || h <= 0 || w > 1024 || h > 1024 {
        return None;
    }
    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let hdc = CreateCompatibleDC(None);
    let rows = GetDIBits(
        hdc,
        bitmap,
        0,
        h as u32,
        Some(pixels.as_mut_ptr() as _),
        &mut bmi,
        DIB_RGB_COLORS,
    );
    let _ = DeleteDC(hdc);
    if rows == 0 {
        return None;
    }
    for chunk in pixels.as_chunks_mut::<4>().0 {
        chunk.swap(0, 2); // BGRA -> RGBA
    }
    RgbaImage::from_raw(w as u32, h as u32, pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tint_follows_the_dominant_hue() {
        let mut img = RgbaImage::from_pixel(32, 32, image::Rgba([230, 40, 30, 255]));
        for x in 0..8 {
            for y in 0..32 {
                img.put_pixel(x, y, image::Rgba([30, 60, 220, 255]));
            }
        }
        let tint = dominant_tint(&img);
        assert!(tint.r() > 200 && tint.b() < 140, "{tint:?}");
        let grey = RgbaImage::from_pixel(32, 32, image::Rgba([128, 128, 128, 255]));
        assert_eq!(dominant_tint(&grey), NEUTRAL_TINT);
    }

    #[test]
    fn icons_render_at_exact_pixel_sizes() {
        let img = RgbaImage::from_pixel(256, 256, image::Rgba([10, 200, 90, 255]));
        let r = render(&img, 1.5);
        assert_eq!(r.small.size, [51, 51]);
        assert_eq!(r.large.size, [90, 90]);
    }

    #[test]
    fn system_programs_yield_large_icons() {
        let root = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into());
        let img = extract_icon(&Path::new(&root).join("explorer.exe"), 0).unwrap();
        assert!(img.width() >= 48, "{}", img.width());
        assert!(img.pixels().any(|p| p[3] > 0));
        assert!(extract_icon(Path::new("notepad.exe"), 0).is_some());
    }
}
