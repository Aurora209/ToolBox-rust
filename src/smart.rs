//! Read-only local file identification. Categories are suggestions, not security verdicts.
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct Candidate {
    pub path: PathBuf,
    pub name: String,
    pub publisher: String,
    pub description: String,
    pub version: String,
    pub source: String,
    pub suggestion: String,
    pub reason: String,
    pub destination: String,
    pub selected: bool,
    pub use_name: bool,
}

#[derive(Debug, Default)]
pub struct Report {
    pub candidates: Vec<Candidate>,
    pub errors: Vec<String>,
}

fn cleaned(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).take(240).collect::<String>().trim().to_owned()
}

fn meaningful(value: &str) -> bool {
    let s = value.trim().to_lowercase();
    !s.is_empty() && !matches!(s.as_str(), "setup" | "install" | "installer" | "setup.exe" | "application" | "安装程序" | "安装包" | "unknown" | "update" | "updater")
}

fn norm(value: &str) -> String {
    value.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

// Conflicting product clues stay unclassified rather than silently picking the first.
fn classify(evidence: &str, ext: &str) -> (String, String) {
    let s = norm(evidence);
    let rules: &[(&str, &[&str])] = &[
        ("网络工具", &["wireshark","rustdesk","anydesk","teamviewer","winscp","filezilla","putty","clashverge","openvpn","wireguard","nmap","网络诊断","远程桌面"]),
        ("系统工具", &["cpuz","gpuz","crystaldiskinfo","crystaldiskmark","sysinternals","autoruns","processmonitor","powertoys","hwinfo","diskgenius","驱动管理"]),
        ("办公工具", &["libreoffice","wps office","microsoft office","notepad++","notepadplusplus","sumatrapdf","pdf24","foxit","acrobat","文件批量重命名","文本编辑器"]),
        ("开发工具", &["visualstudiocode","vscode","beyondcompare","bcompare","githubdesktop","python","nodejs","jetbrains","dockerdesktop","源代码编辑器"]),
        ("压缩解压", &["7zip","winrar","peazip","bandizip","压缩解压"]),
        ("图形设计", &["photoshop","illustrator","gimp","inkscape","blender","affinityphoto","cinema4d","krita","图像编辑"]),
        ("影音工具", &["vlcmediaplayer","vlc","ffmpeg","audacity","obsstudio","potplayer","handbrake","mediainfo"]),
        ("安全工具", &["malwarebytes","bitdefender","keepass","veracrypt","kaspersky","密码管理器"]),
        ("浏览器", &["googlechrome","chromium","mozilla firefox","firefox","microsoftedge","bravebrowser"]),
    ];
    let mut hits = Vec::new();
    for (category, keys) in rules {
        if let Some(key) = keys.iter().find(|key| s.contains(&norm(key))) {
            hits.push((*category, *key));
        }
    }
    if hits.len() == 1 {
        return (hits[0].0.into(), format!("关键词匹配：{}", hits[0].1));
    }
    if hits.len() > 1 {
        return (String::new(), "存在多种分类线索，需人工确认".into());
    }
    if crate::model::get_file_type_category(ext) == "文档" {
        return ("文档资料".into(), "仅按文件类型建议".into());
    }
    (String::new(), "缺少可靠用途线索，待人工分类".into())
}

pub fn inspect(path: PathBuf) -> Candidate {
    let ext = format!(".{}", path.extension().and_then(|v| v.to_str()).unwrap_or("").to_ascii_lowercase());
    let stem = cleaned(&path.file_stem().unwrap_or_default().to_string_lossy());
    let mut fields = Metadata::default();
    if ext == ".exe" || ext == ".msi" {
        fields = platform_metadata(&path, &ext);
    }
    let identified_name = [&fields.name, &fields.description].into_iter()
        .find(|s| meaningful(s)).map(|s| cleaned(s));
    let mut source = if identified_name.is_some() {
        "文件内嵌元数据（发布者自报，未验证签名）".to_owned()
    } else { "文件名线索，名称未确认".to_owned() };
    // For ZIP, only read central-directory entry names. Never extract or run files.
    let mut zip_hints = String::new();
    if ext == ".zip" {
        if let Ok(file) = std::fs::File::open(&path) {
            if let Ok(zip) = zip::ZipArchive::new(file) {
                zip_hints = zip.file_names().take(64)
                    .map(|name| cleaned(name)).collect::<Vec<_>>().join(" ");
                if !zip_hints.is_empty() { source = "文件名及 ZIP 内部条目名线索，未确认产品".into(); }
            }
        }
    }
    let evidence = format!("{} {} {} {}", fields.name, fields.description, stem, zip_hints);
    let (suggestion, reason) = classify(&evidence, &ext);
    let name = identified_name.clone().unwrap_or_else(|| stem.clone());
    let version = crate::model::read_file_version(&path).unwrap_or_default();
    Candidate {
        path, name, publisher: cleaned(&fields.publisher), description: cleaned(&fields.description),
        version: version,
        source, suggestion, reason, destination: String::new(),
        selected: false, use_name: identified_name.is_some(),
    }
}

#[derive(Default)]
struct Metadata { name: String, publisher: String, description: String }

#[cfg(not(windows))]
fn platform_metadata(_path: &Path, _ext: &str) -> Metadata { Metadata::default() }

#[cfg(windows)]
fn platform_metadata(path: &Path, ext: &str) -> Metadata {
    if ext == ".msi" {
        return Metadata {
            name: crate::model::read_msi_property(path, "ProductName").unwrap_or_default(),
            publisher: crate::model::read_msi_property(path, "Manufacturer").unwrap_or_default(),
            description: String::new(),
        };
    }
    pe_strings(path).unwrap_or_default()
}

#[cfg(windows)]
fn pe_strings(path: &Path) -> Option<Metadata> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let size = unsafe { GetFileVersionInfoSizeW(PCWSTR(wide.as_ptr()), None) };
    if size == 0 || size > 16 * 1024 * 1024 { return None; }
    let mut data = vec![0u8; size as usize];
    unsafe { GetFileVersionInfoW(PCWSTR(wide.as_ptr()), 0, size, data.as_mut_ptr().cast()) }.ok()?;

    // Translation length is in bytes; string lengths are in UTF-16 code units.
    let query = |key: &str, unit: usize| -> Option<Vec<u8>> {
        let wide: Vec<u16> = key.encode_utf16().chain(Some(0)).collect();
        let mut value: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        if !unsafe { VerQueryValueW(data.as_ptr().cast(), PCWSTR(wide.as_ptr()), &mut value, &mut len) }.as_bool() || value.is_null() || len == 0 {
            return None;
        }
        let start = (value as usize).checked_sub(data.as_ptr() as usize)?;
        let end = start.checked_add((len as usize).checked_mul(unit)?)?;
        Some(data.get(start..end)?.to_vec())
    };
    let mut languages = Vec::new();
    if let Some(bytes) = query(r"\VarFileInfo\Translation", 1) {
        for pair in bytes.chunks_exact(4).take(64) {
            languages.push((u16::from_le_bytes([pair[0], pair[1]]), u16::from_le_bytes([pair[2], pair[3]])));
        }
    }
    for pair in [(0x0409, 0x04b0), (0x0804, 0x04b0), (0x0409, 0x04e4)] {
        if !languages.contains(&pair) { languages.push(pair); }
    }
    let field = |name: &str| -> String {
        for &(lang, cp) in &languages {
            if let Some(bytes) = query(&format!(r"\StringFileInfo\{:04x}{:04x}\{}", lang, cp, name), 2) {
                let units: Vec<u16> = bytes.chunks_exact(2)
                    .map(|p| u16::from_le_bytes([p[0], p[1]])).take_while(|v| *v != 0).collect();
                let value = cleaned(&String::from_utf16_lossy(&units));
                if !value.is_empty() { return value; }
            }
        }
        String::new()
    };
    Some(Metadata { name: field("ProductName"), publisher: field("CompanyName"), description: field("FileDescription") })
}

pub fn scan(mut files: Vec<PathBuf>, folder: Option<PathBuf>) -> Report {
    let mut report = Report::default();
    if let Some(folder) = folder {
        // Recursively inspect the selected directory and all nested folders.
        // Do not follow symlinks: the scan must stay within the folder the user selected.
        for entry in walkdir::WalkDir::new(&folder).follow_links(false).into_iter() {
            match entry {
                Ok(entry) if entry.depth() > 0 && entry.file_type().is_file() => {
                    files.push(entry.into_path());
                }
                Ok(_) => {}
                Err(error) => report.errors.push(error.to_string()),
            }
        }
    }
    files.sort(); files.dedup();
    for path in files {
        let ext = format!(".{}", path.extension().and_then(|v| v.to_str()).unwrap_or(""));
        if !crate::model::is_supported_ext(&ext) { continue; }
        match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_file() && !meta.file_type().is_symlink() => report.candidates.push(inspect(path)),
            Ok(_) => report.errors.push(format!("非普通文件，已跳过：{}", path.display())),
            Err(e) => report.errors.push(format!("{}: {}", path.display(), e)),
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folder_scan_recurses_into_nested_directories_and_filters_extensions() {
        let dir = std::env::temp_dir().join(format!(
            "toolbox-smart-recursive-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        let nested = dir.join("Downloads").join("Vendor").join("Version 2");
        std::fs::create_dir_all(&nested).unwrap();
        let top_file = dir.join("Downloads").join("setup.exe");
        let nested_file = nested.join("renamed-installer.msi");
        let deep_file = nested.join("portable.zip");
        let ignored_file = nested.join("debug.dll");
        std::fs::write(&top_file, b"top").unwrap();
        std::fs::write(&nested_file, b"msi").unwrap();
        std::fs::write(&deep_file, b"zip").unwrap();
        std::fs::write(&ignored_file, b"dll").unwrap();

        let report = scan(Vec::new(), Some(dir.join("Downloads")));
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert_eq!(report.candidates.len(), 3);
        assert!(report.candidates.iter().any(|item| item.path == top_file));
        assert!(report.candidates.iter().any(|item| item.path == nested_file));
        assert!(report.candidates.iter().any(|item| item.path == deep_file));
        assert!(!report.candidates.iter().any(|item| item.path == ignored_file));

        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rules_classify_known_products_not_generic_installers() {
        assert_eq!(classify("RustDesk setup", ".exe").0, "网络工具");
        assert_eq!(classify("7-Zip", ".exe").0, "压缩解压");
        assert_eq!(classify("setup_123", ".exe").0, "");
        assert_eq!(classify("RustDesk and Photoshop", ".zip").0, "");
        assert_eq!(classify("notes", ".pdf").0, "文档资料");
        assert!(!meaningful("Setup"));
    }
}
