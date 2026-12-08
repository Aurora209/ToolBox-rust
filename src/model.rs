use std::path::PathBuf;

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

/// 工具模型
#[derive(Debug, Clone)]
pub struct Tool {
    pub name: String,
    pub path: String,
    pub ext: String,
    pub type_category: String,
    pub size: String,
    pub category: String,
    pub note: String,
    pub version: String,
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

/// 获取应用目录（开发态：项目根；打包后：exe 所在目录）
pub fn app_dir() -> PathBuf {
    // 开发态：Cargo.toml 所在目录
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")
        .unwrap_or_else(|_| ".".into());
    PathBuf::from(manifest_dir)
}
