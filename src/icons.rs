//! Windows Shell icon extraction for executable files and shortcuts.
//! The Shell resolves .lnk IconLocation (including DLL/ICO resources) exactly as Explorer does.

#[cfg(windows)]
mod native {
    use std::{ffi::c_void, mem::size_of, os::windows::ffi::OsStrExt, ptr};
    use egui::ColorImage;

    type Handle = *mut c_void;
    #[repr(C)]
    struct ShellFileInfoW {
        h_icon: Handle,
        i_icon: i32,
        dw_attributes: u32,
        display_name: [u16; 260],
        type_name: [u16; 80],
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct BitmapInfoHeader {
        size: u32, width: i32, height: i32, planes: u16, bit_count: u16,
        compression: u32, size_image: u32, x_pels_per_meter: i32,
        y_pels_per_meter: i32, clr_used: u32, clr_important: u32,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct RgbQuad { blue: u8, green: u8, red: u8, reserved: u8 }
    #[repr(C)]
    struct BitmapInfo { header: BitmapInfoHeader, colors: [RgbQuad; 1] }

    #[link(name = "shell32")]
    extern "system" {
        fn SHGetFileInfoW(path: *const u16, attrs: u32, info: *mut ShellFileInfoW,
            size: u32, flags: u32) -> usize;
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
    }

    pub fn load(path: &std::path::Path) -> Option<ColorImage> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut info: ShellFileInfoW = unsafe { std::mem::zeroed() };
        // SHGFI_ICON | SHGFI_LARGEICON. Shell resolves shortcut IconLocation as Explorer does.
        let found = unsafe {
            SHGetFileInfoW(wide.as_ptr(), 0, &mut info, size_of::<ShellFileInfoW>() as u32, 0x100)
        };
        if found == 0 || info.h_icon.is_null() { return None; }

        let screen = unsafe { GetDC(ptr::null_mut()) };
        if screen.is_null() {
            unsafe { DestroyIcon(info.h_icon); }
            return None;
        }
        let dc = unsafe { CreateCompatibleDC(screen) };
        if dc.is_null() {
            unsafe { ReleaseDC(ptr::null_mut(), screen); DestroyIcon(info.h_icon); }
            return None;
        }

        let bitmap_info = BitmapInfo {
            header: BitmapInfoHeader {
                size: size_of::<BitmapInfoHeader>() as u32, width: 32, height: -32,
                planes: 1, bit_count: 32, compression: 0, size_image: 0,
                x_pels_per_meter: 0, y_pels_per_meter: 0, clr_used: 0, clr_important: 0,
            },
            colors: [RgbQuad::default()],
        };
        let mut bits: *mut c_void = ptr::null_mut();
        let bitmap = unsafe { CreateDIBSection(dc, &bitmap_info, 0, &mut bits, ptr::null_mut(), 0) };
        if bitmap.is_null() || bits.is_null() {
            unsafe { if !bitmap.is_null() { DeleteObject(bitmap); } DeleteDC(dc); ReleaseDC(ptr::null_mut(), screen); DestroyIcon(info.h_icon); }
            return None;
        }
        let old = unsafe { SelectObject(dc, bitmap) };
        // DIB memory is undefined on allocation; clear it so transparent pixels stay transparent.
        unsafe { std::ptr::write_bytes(bits as *mut u8, 0, 32 * 32 * 4); }
        let drawn = unsafe { DrawIconEx(dc, 0, 0, info.h_icon, 32, 32, 0, ptr::null_mut(), 3) };
        let rgba = if drawn != 0 {
            let bgra = unsafe { std::slice::from_raw_parts(bits as *const u8, 32 * 32 * 4) };
            let mut rgba = vec![0u8; bgra.len()];
            for (src, dst) in bgra.chunks_exact(4).zip(rgba.chunks_exact_mut(4)) {
                let alpha = src[3];
                dst[3] = alpha;
                if alpha == 0 {
                    dst[0] = 0; dst[1] = 0; dst[2] = 0;
                } else {
                    // GDI can return premultiplied BGRA; egui ColorImage expects straight RGBA.
                    let unpremultiply = |channel: u8| -> u8 {
                        ((u32::from(channel) * 255 + u32::from(alpha) / 2) / u32::from(alpha)).min(255) as u8
                    };
                    dst[0] = unpremultiply(src[2]);
                    dst[1] = unpremultiply(src[1]);
                    dst[2] = unpremultiply(src[0]);
                }
            }
            Some(rgba)
        } else { None };

        unsafe {
            SelectObject(dc, old);
            DeleteObject(bitmap);
            DeleteDC(dc);
            ReleaseDC(ptr::null_mut(), screen);
            DestroyIcon(info.h_icon);
        }
        rgba.map(|pixels| ColorImage::from_rgba_unmultiplied([32, 32], &pixels))
    }
}

#[cfg(windows)]
pub fn load_native_icon(path: &std::path::Path) -> Option<egui::ColorImage> {
    native::load(path)
}

#[cfg(not(windows))]
pub fn load_native_icon(_path: &std::path::Path) -> Option<egui::ColorImage> {
    None
}

/// Retained compatibility helper for non-image fallback labels.
pub fn get_tool_icon(
    _tool_path: &str,
    _tool_name: &str,
    file_type: &str,
    ext: &str,
) -> String {
    crate::model::get_emoji_icon(file_type, ext).to_string()
}
