//! Native Windows icons. Shell work runs on a single worker, never on the GUI thread.
use std::{path::{Path, PathBuf}, sync::{mpsc, OnceLock}, time::SystemTime};

#[derive(Clone, PartialEq, Eq)]
struct Stamp {
    size: u64,
    modified: Option<SystemTime>,
    created: Option<SystemTime>,
    generation: u64,
}

#[derive(Clone)]
struct CachedIcon {
    stamp: Stamp,
    // None means pending or unavailable; don't repeatedly extract a failed icon.
    texture: Option<egui::TextureHandle>,
}

struct Request {
    ctx: egui::Context,
    path: PathBuf,
    key: egui::Id,
    stamp: Stamp,
}

fn worker() -> Option<&'static mpsc::Sender<Request>> {
    static WORKER: OnceLock<Option<mpsc::Sender<Request>>> = OnceLock::new();
    WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Request>();
        std::thread::Builder::new().name("native-icon-loader".into()).spawn(move || {
            while let Ok(req) = rx.recv() {
                let current = req.ctx.data(|d| d.get_temp::<CachedIcon>(req.key));
                if !matches!(current, Some(ref c) if c.stamp == req.stamp) { continue; }
                let texture = load_native_icon(&req.path).map(|image| {
                    req.ctx.load_texture(req.path.to_string_lossy(), image, egui::TextureOptions::LINEAR)
                });
                req.ctx.data_mut(|d| {
                    let current = d.get_temp::<CachedIcon>(req.key);
                    if matches!(current, Some(ref c) if c.stamp == req.stamp) {
                        d.insert_temp(req.key, CachedIcon { stamp: req.stamp, texture });
                    }
                });
                req.ctx.request_repaint();
            }
        }).ok().map(|_| tx)
    }).as_ref()
}

/// Explicit refresh also invalidates shortcut targets and cached failures.
pub fn invalidate(ctx: &egui::Context) {
    let id = egui::Id::new("native_icon_generation_v2");
    ctx.data_mut(|d| {
        let n = d.get_temp::<u64>(id).unwrap_or(0);
        d.insert_temp(id, n.wrapping_add(1));
    });
}

pub fn texture(ctx: &egui::Context, path: &Path) -> Option<egui::TextureHandle> {
    let key = egui::Id::new(("native_icon_cache_v2", path));
    let generation = ctx.data(|d| d.get_temp::<u64>(egui::Id::new("native_icon_generation_v2"))).unwrap_or(0);
    let metadata = std::fs::metadata(path).ok();
    let stamp = Stamp {
        size: metadata.as_ref().map(|m| m.len()).unwrap_or(0),
        modified: metadata.as_ref().and_then(|m| m.modified().ok()),
        created: metadata.as_ref().and_then(|m| m.created().ok()),
        generation,
    };
    if let Some(entry) = ctx.data(|d| d.get_temp::<CachedIcon>(key)) {
        if entry.stamp == stamp { return entry.texture; }
    }
    ctx.data_mut(|d| d.insert_temp(key, CachedIcon { stamp: stamp.clone(), texture: None }));
    if let Some(sender) = worker() {
        let _ = sender.send(Request { ctx: ctx.clone(), path: path.to_path_buf(), key, stamp });
    }
    None
}

// Compose an icon from black and white backgrounds; handles old AND/XOR masks as well
// as modern alpha-blended icons. BGRA's reserved byte is not assumed to contain alpha.
fn compose_rgba(black: &[u8], white: &[u8]) -> Option<Vec<u8>> {
    if black.len() != white.len() || black.len() % 4 != 0 { return None; }
    let mut rgba = Vec::with_capacity(black.len());
    let mut visible = false;
    for (b, w) in black.chunks_exact(4).zip(white.chunks_exact(4)) {
        let delta = (0..3).map(|i| i32::from(w[i]) - i32::from(b[i])).sum::<i32>();
        let alpha = (255 - (delta / 3).clamp(0, 255)) as u8;
        visible |= alpha > 0;
        let straight = |c: u8| if alpha == 0 { 0 } else {
            ((u32::from(c) * 255 + u32::from(alpha) / 2) / u32::from(alpha)).min(255) as u8
        };
        rgba.extend_from_slice(&[straight(b[2]), straight(b[1]), straight(b[0]), alpha]);
    }
    visible.then_some(rgba)
}

#[cfg(windows)]
mod native {
    use std::{ffi::c_void, mem::size_of, os::windows::ffi::OsStrExt, ptr};
    use egui::ColorImage;
    type Handle = *mut c_void;
    const SIZE: usize = 96;

    #[repr(C)]
    struct ShellFileInfoW {
        h_icon: Handle, i_icon: i32, dw_attributes: u32,
        display_name: [u16; 260], type_name: [u16; 80],
    }
    #[repr(C)]
    struct BitmapInfoHeader {
        size: u32, width: i32, height: i32, planes: u16, bit_count: u16,
        compression: u32, size_image: u32, x_pels_per_meter: i32,
        y_pels_per_meter: i32, clr_used: u32, clr_important: u32,
    }
    #[repr(C)]
    struct BitmapInfo { header: BitmapInfoHeader, colors: [u32; 1] }

    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: Handle, flags: u32) -> i32;
        fn CoUninitialize();
    }
    #[link(name = "shell32")]
    extern "system" {
        fn SHGetFileInfoW(path: *const u16, attrs: u32, info: *mut ShellFileInfoW,
            size: u32, flags: u32) -> usize;
        fn SHDefExtractIconW(path: *const u16, index: i32, flags: u32,
            large: *mut Handle, small: *mut Handle, size: u32) -> i32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetDC(hwnd: Handle) -> Handle;
        fn ReleaseDC(hwnd: Handle, dc: Handle) -> i32;
        fn DestroyIcon(icon: Handle) -> i32;
        fn DrawIconEx(dc: Handle, x: i32, y: i32, icon: Handle, width: i32,
            height: i32, step: u32, brush: Handle, flags: u32) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(dc: Handle) -> Handle;
        fn CreateDIBSection(dc: Handle, info: *const BitmapInfo, usage: u32,
            bits: *mut *mut c_void, section: Handle, offset: u32) -> Handle;
        fn SelectObject(dc: Handle, object: Handle) -> Handle;
        fn DeleteObject(object: Handle) -> i32;
        fn DeleteDC(dc: Handle) -> i32;
        fn GdiFlush() -> i32;
    }

    struct Com(bool);
    impl Drop for Com {
        fn drop(&mut self) { if self.0 { unsafe { CoUninitialize(); } } }
    }
    struct Icon(Handle);
    impl Drop for Icon {
        fn drop(&mut self) { if !self.0.is_null() { unsafe { DestroyIcon(self.0); } } }
    }

    fn render(icon: &Icon) -> Option<ColorImage> {
        let screen = unsafe { GetDC(ptr::null_mut()) };
        if screen.is_null() { return None; }
        let dc = unsafe { CreateCompatibleDC(screen) };
        if dc.is_null() { unsafe { ReleaseDC(ptr::null_mut(), screen); } return None; }
        let bitmap_info = BitmapInfo {
            header: BitmapInfoHeader {
                size: size_of::<BitmapInfoHeader>() as u32, width: SIZE as i32, height: -(SIZE as i32),
                planes: 1, bit_count: 32, compression: 0, size_image: 0, x_pels_per_meter: 0,
                y_pels_per_meter: 0, clr_used: 0, clr_important: 0,
            },
            colors: [0],
        };
        let mut bits: Handle = ptr::null_mut();
        let bitmap = unsafe { CreateDIBSection(dc, &bitmap_info, 0, &mut bits, ptr::null_mut(), 0) };
        let result = if bitmap.is_null() || bits.is_null() {
            None
        } else {
            let old = unsafe { SelectObject(dc, bitmap) };
            if old.is_null() || old as usize == usize::MAX { None } else {
                let len = SIZE * SIZE * 4;
                let draw = |background: u8| -> Option<Vec<u8>> {
                    unsafe {
                        GdiFlush();
                        ptr::write_bytes(bits as *mut u8, background, len);
                        let pixels = std::slice::from_raw_parts_mut(bits as *mut u8, len);
                        for px in pixels.chunks_exact_mut(4) { px[3] = 255; }
                        let ok = DrawIconEx(dc, 0, 0, icon.0, SIZE as i32, SIZE as i32, 0, ptr::null_mut(), 3);
                        GdiFlush();
                        if ok == 0 { return None; }
                        Some(std::slice::from_raw_parts(bits as *const u8, len).to_vec())
                    }
                };
                let image = draw(0).and_then(|black| draw(255).and_then(|white| super::compose_rgba(&black, &white)))
                    .map(|rgba| ColorImage::from_rgba_unmultiplied([SIZE, SIZE], &rgba));
                unsafe { SelectObject(dc, old); }
                image
            }
        };
        unsafe {
            if !bitmap.is_null() { DeleteObject(bitmap); }
            DeleteDC(dc);
            ReleaseDC(ptr::null_mut(), screen);
        }
        result
    }

    pub fn load(path: &std::path::Path) -> Option<ColorImage> {
        if !path.is_file() { return None; }
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // On our dedicated worker STA initialization is balanced for S_OK and S_FALSE.
        let hr = unsafe { CoInitializeEx(ptr::null_mut(), 2) };
        let _com = Com(hr >= 0);
        // Extract actual EXE/ICO resources at a larger requested size before Shell fallback.
        // Never execute the file. LNK uses Shell first so its explicit icon location is respected.
        let ext = path.extension().and_then(|x| x.to_str()).unwrap_or("");
        if ext.eq_ignore_ascii_case("exe") || ext.eq_ignore_ascii_case("ico") {
            let mut handle = ptr::null_mut();
            let hr = unsafe { SHDefExtractIconW(wide.as_ptr(), 0, 0, &mut handle, ptr::null_mut(), SIZE as u32) };
            let icon = Icon(handle);
            if hr == 0 && !icon.0.is_null() {
                if let Some(image) = render(&icon) { return Some(image); }
            }
        }
        if hr < 0 && hr != 0x80010106u32 as i32 { return None; }
        let mut info: ShellFileInfoW = unsafe { std::mem::zeroed() };
        let found = unsafe { SHGetFileInfoW(wide.as_ptr(), 0, &mut info, size_of::<ShellFileInfoW>() as u32, 0x100) };
        let icon = Icon(info.h_icon);
        if found == 0 || icon.0.is_null() { None } else { render(&icon) }
    }
}

#[cfg(windows)]
pub fn load_native_icon(path: &Path) -> Option<egui::ColorImage> { native::load(path) }

#[cfg(not(windows))]
pub fn load_native_icon(_path: &Path) -> Option<egui::ColorImage> { None }

/// Compatibility helper for text-only callers.
pub fn get_tool_icon(_tool_path: &str, _tool_name: &str, file_type: &str, ext: &str) -> String {
    crate::model::get_emoji_icon(file_type, ext).to_string()
}

#[cfg(test)]
mod tests {
    use super::compose_rgba;

    #[cfg(windows)]
    #[test]
    fn windows_system_executable_yields_visible_icon() {
        if let Some(windir) = std::env::var_os("WINDIR") {
            let path = std::path::PathBuf::from(windir).join("explorer.exe");
            if path.is_file() {
                let image = super::load_native_icon(&path).expect("Windows executable icon");
                assert_eq!(image.size, [96, 96]);
                assert!(image.pixels.iter().any(|pixel| pixel.a() > 0));
            }
        }
    }

    #[test]
    fn legacy_mask_and_alpha_are_recovered() {
        let black = [0, 0, 0, 0, 30, 60, 90, 0, 0, 0, 128, 0];
        let white = [255, 255, 255, 0, 30, 60, 90, 0, 127, 127, 255, 0];
        let result = compose_rgba(&black, &white).unwrap();
        assert_eq!(&result[..4], &[0, 0, 0, 0]);
        assert_eq!(&result[4..8], &[90, 60, 30, 255]);
        assert_eq!(&result[8..12], &[255, 0, 0, 128]);
        assert!(compose_rgba(&[0, 0, 0, 0], &[255, 255, 255, 0]).is_none());
    }
}
