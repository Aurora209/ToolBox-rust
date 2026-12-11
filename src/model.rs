use std::path::{Path, PathBuf};

/// 显示模式
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DisplayMode {
    Grid,
    List,
}

/// 拖放操作
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DragAction {
    Copy,
    Move,
}

/// 版本来源：自动读取优先，手动填写其次，旧记录仅作历史参考。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionSource {
    Embedded,
    Manual,
    Historical,
    Unknown,
}

/// 工具模型
#[derive(Debug, Clone)]
pub struct Tool {
    pub name: String,
    pub path: String,
    /// Complete software folder when this row represents a portable bundle.
    pub bundle_root: Option<String>,
    pub ext: String,
    pub type_category: String,
    pub size: String,
    pub category: String,
    pub note: String,
    pub version: String,
    pub version_source: VersionSource,
    pub add_time: String,
}

/// 文件类型分类
pub fn get_file_type_category(ext: &str) -> &'static str {
    match ext.to_lowercase().as_str() {
        e if e == ".zip" || e == ".rar" || e == ".7z" || e == ".tar" || e == ".gz" || e == ".bz2" || e == ".xz" => "压缩包",
        e if e == ".exe" || e == ".msi" || e == ".com" => "可执行文件",
        e if e == ".bat" || e == ".cmd" || e == ".ps1" || e == ".vbs" || e == ".py" || e == ".sh" => "脚本文件",
        ".reg" => "注册表",
        ".lnk" => "快捷方式",
        e if e == ".txt" || e == ".pdf" || e == ".doc" || e == ".docx"
            || e == ".xls" || e == ".xlsx" || e == ".ppt" || e == ".pptx"
            || e == ".md" || e == ".html" => "文档",
        _ => "其他",
    }
}

/// 格式化文件大小
pub fn format_size(size: u64) -> String {
    if size < 1024 {
        format!("{} B", size)
    } else if size < 1024 * 1024 {
        format!("{:.2} KB", size as f64 / 1024.0)
    } else if size < 1024 * 1024 * 1024 {
        format!("{:.2} MB", size as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", size as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

/// 文件类型 → emoji 图标
pub fn get_emoji_icon(file_type: &str, ext: &str) -> &'static str {
    match ext.to_lowercase().as_str() {
        ".zip" | ".rar" | ".7z" => "🗜️",
        ".pdf" => "📕",
        ".doc" | ".docx" => "📘",
        ".xls" | ".xlsx" => "📗",
        ".ppt" | ".pptx" => "📙",
        ".jpg" | ".jpeg" | ".png" => "🖼️",
        ".mp3" => "🎵",
        ".mp4" => "🎬",
        _ => match file_type {
            "压缩包" => "📦",
            "可执行文件" => "⚙️",
            "脚本文件" => "📜",
            "注册表" => "🔧",
            "快捷方式" => "🔗",
            "文档" => "📄",
            _ => "📎",
        },
    }
}

/// 从文件自身的版本资源读取软件版本。
/// Windows EXE 读取 PE 版本资源；MSI 读取 Property 表中的 ProductVersion。
/// 没有嵌入版本信息时返回 None，不猜测或从文件名推断。
#[cfg(windows)]
pub fn read_file_version(path: &Path) -> Option<String> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "exe" => read_pe_file_version(path),
        "msi" => read_msi_product_version(path),
        _ => None,
    }
}

#[cfg(not(windows))]
pub fn read_file_version(_path: &Path) -> Option<String> {
    None
}

#[cfg(windows)]
fn format_fixed_version(ms: u32, ls: u32) -> String {
    format!(
        "{}.{}.{}.{}",
        (ms >> 16) & 0xffff,
        ms & 0xffff,
        (ls >> 16) & 0xffff,
        ls & 0xffff
    )
}

#[cfg(windows)]
fn read_pe_file_version(path: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
    };

    let wide_path: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let size = unsafe { GetFileVersionInfoSizeW(PCWSTR(wide_path.as_ptr()), None) };
    if size == 0 {
        return None;
    }

    let mut data = vec![0u8; size as usize];
    unsafe {
        GetFileVersionInfoW(
            PCWSTR(wide_path.as_ptr()),
            0,
            size,
            data.as_mut_ptr().cast(),
        )
    }.ok()?;

    let root: Vec<u16> = "\\".encode_utf16().chain(Some(0)).collect();
    let mut value_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
    let mut value_len = 0u32;
    let ok = unsafe {
        VerQueryValueW(
            data.as_ptr().cast(),
            PCWSTR(root.as_ptr()),
            &mut value_ptr,
            &mut value_len,
        )
    };
    if !ok.as_bool()
        || value_ptr.is_null()
        || value_len < std::mem::size_of::<VS_FIXEDFILEINFO>() as u32
    {
        return None;
    }

    // Version resource data is not guaranteed to be aligned for a Rust reference.
    let info = unsafe { std::ptr::read_unaligned(value_ptr.cast::<VS_FIXEDFILEINFO>()) };
    if info.dwSignature != 0xFEEF04BD {
        return None;
    }

    let (ms, ls) = if info.dwProductVersionMS != 0 || info.dwProductVersionLS != 0 {
        (info.dwProductVersionMS, info.dwProductVersionLS)
    } else {
        (info.dwFileVersionMS, info.dwFileVersionLS)
    };
    Some(format_fixed_version(ms, ls))
}

#[cfg(windows)]
fn read_msi_product_version(path: &Path) -> Option<String> {
    read_msi_property(path, "ProductVersion")
}

#[cfg(windows)]
pub(crate) fn read_msi_property(path: &Path, property: &str) -> Option<String> {
    if !matches!(property, "ProductName" | "Manufacturer" | "ProductVersion") { return None; }
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::System::ApplicationInstallationAndServicing::{
        MsiCloseHandle, MsiDatabaseOpenViewW, MsiOpenDatabaseW, MsiRecordGetStringW,
        MsiViewExecute, MsiViewFetch, MSIHANDLE, MSIDBOPEN_READONLY,
    };

    let wide_path: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let query: Vec<u16> = format!("SELECT `Value` FROM `Property` WHERE `Property`='{}'", property)
        .encode_utf16().chain(Some(0)).collect();

    let mut database = MSIHANDLE::default();
    if unsafe {
        MsiOpenDatabaseW(
            PCWSTR(wide_path.as_ptr()),
            MSIDBOPEN_READONLY,
            &mut database,
        )
    } != 0 {
        return None;
    }

    let mut view = MSIHANDLE::default();
    let open_result = unsafe {
        MsiDatabaseOpenViewW(database, PCWSTR(query.as_ptr()), &mut view)
    };
    if open_result != 0 {
        unsafe { MsiCloseHandle(database); }
        return None;
    }

    let execute_result = unsafe { MsiViewExecute(view, MSIHANDLE(0)) };
    if execute_result != 0 {
        unsafe {
            MsiCloseHandle(view);
            MsiCloseHandle(database);
        }
        return None;
    }

    let mut record = MSIHANDLE::default();
    let result = if unsafe { MsiViewFetch(view, &mut record) } == 0 {
        let mut buffer = vec![0u16; 256];
        let mut length = buffer.len() as u32;
        let read_result = unsafe {
            MsiRecordGetStringW(
                record,
                1,
                PWSTR(buffer.as_mut_ptr()),
                Some(&mut length),
            )
        };
        let value = if read_result == 0 {
            let end = buffer.iter().position(|ch| *ch == 0).unwrap_or(buffer.len());
            let version = String::from_utf16_lossy(&buffer[..end]);
            if version.trim().is_empty() { None } else { Some(version) }
        } else {
            None
        };
        unsafe { MsiCloseHandle(record); }
        value
    } else {
        None
    };

    unsafe {
        MsiCloseHandle(view);
        MsiCloseHandle(database);
    }
    result
}

#[cfg(all(test, windows))]
mod file_version_tests {
    use super::format_fixed_version;

    #[test]
    fn formats_pe_product_version_components() {
        assert_eq!(format_fixed_version(0x0002_0005, 0x0001_0009), "2.5.1.9");
    }
}

/// 支持的文件扩展名
pub const SUPPORTED_EXTS: &[&str] = &[
    ".exe", ".msi", ".zip", ".rar", ".7z", ".pdf", ".txt",
    ".bat", ".cmd", ".reg", ".lnk", ".png", ".jpg", ".jpeg",
    ".mp4", ".mp3", ".py", ".pyw", ".docx", ".xlsx", ".pptx",
];

/// 判断文件扩展名是否支持
pub fn is_supported_ext(ext: &str) -> bool {
    SUPPORTED_EXTS.iter().any(|e| e.eq_ignore_ascii_case(ext))
}

/// 压缩包包扩展名
pub const ARCHIVE_EXTS: &[&str] = &[
    ".zip", ".rar", ".7z", ".tar", ".gz", ".bz2", ".xz",
];

/// 获取应用数据目录。
/// 调试构建使用项目根目录；正式构建使用可执行文件所在目录，便于整体搬移。
pub fn app_dir() -> PathBuf {
    #[cfg(debug_assertions)]
    {
        if let Ok(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR") {
            return PathBuf::from(manifest_dir);
        }
    }

    std::env::current_exe()
        .ok()
        .and_then(|exe_path| exe_path.parent().map(PathBuf::from))
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}
