//! Read-only local file identification. Categories are suggestions, not security verdicts.
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateKind {
    StandaloneExecutable,
    Installer,
    Archive,
    PortableBundle,
    InstallerBundle,
    Document,
    Other,
}

impl CandidateKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::StandaloneExecutable => "独立 EXE · 可直接运行",
            Self::Installer => "安装程序 · 需要安装",
            Self::Archive => "压缩包 · 需要解压",
            Self::PortableBundle => "已解压绿色软件 · 整目录保留",
            Self::InstallerBundle => "安装程序目录 · 整目录保留",
            Self::Document => "文档资料",
            Self::Other => "其他文件",
        }
    }

    pub fn is_directory(self) -> bool {
        matches!(self, Self::PortableBundle | Self::InstallerBundle)
    }
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub path: PathBuf,
    pub kind: CandidateKind,
    pub primary_launcher: Option<PathBuf>,
    pub file_count: usize,
    pub total_size: u64,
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
    pub source_layout: Option<String>,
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
        ("网络工具", &["wireshark","rustdesk","anydesk","teamviewer","1remote","winscp","flashfxp","securecrt","iperf","networkpinger","scanport","idm","utorrent","filezilla","putty","clashverge","openvpn","wireguard","nmap","网络诊断","远程桌面"]),
        ("系统工具", &["cpuz","gpuz","crystaldiskinfo","crystaldiskmark","sysinternals","autoruns","processmonitor","powertoys","hwinfo","diskgenius","everything","360drvmgr","驱动管理"]),
        ("办公工具", &["libreoffice","wps office","microsoft office","notepad++","notepadplusplus","sumatrapdf","pdf24","foxit","acrobat","文件批量重命名","文本编辑器"]),
        ("开发工具", &["visualstudiocode","vscode","beyondcompare","bcompare","githubdesktop","python","nodejs","jetbrains","dockerdesktop","navicat","开发工具","源代码编辑器"]),
        ("压缩解压", &["7zip","winrar","peazip","bandizip","压缩解压"]),
        ("图形设计", &["photoshop","illustrator","gimp","inkscape","blender","affinityphoto","cinema4d","krita","snipaste","axure","图像编辑"]),
        ("影音工具", &["vlcmediaplayer","vlc","ffmpeg","audacity","obsstudio","potplayer","bandicam","kwmusic","handbrake","mediainfo"]),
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
    let suggestion = if suggestion.trim().is_empty() { "待分类".to_string() } else { suggestion };
    let name = identified_name.clone().unwrap_or_else(|| stem.clone());
    let version = crate::model::read_file_version(&path).unwrap_or_default();
    let kind = classify_file_kind(&path, &fields);
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    Candidate {
        primary_launcher: if ext == ".exe" || ext == ".bat" || ext == ".cmd" || ext == ".lnk" { Some(path.clone()) } else { None },
        path, kind, file_count: 1, total_size: size,
        name, publisher: cleaned(&fields.publisher), description: cleaned(&fields.description),
        version, source, suggestion, reason, destination: String::new(),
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

fn classify_file_kind(path: &Path, fields: &Metadata) -> CandidateKind {
    let ext = path.extension().and_then(|v| v.to_str()).unwrap_or("").to_ascii_lowercase();
    if matches!(ext.as_str(), "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz") {
        CandidateKind::Archive
    } else if ext == "msi" || path.file_stem().and_then(|v| v.to_str()).map(installer_clue).unwrap_or(false) || installer_clue(&fields.description) {
        CandidateKind::Installer
    } else if ext == "exe" || ext == "bat" || ext == "cmd" || ext == "lnk" {
        CandidateKind::StandaloneExecutable
    } else if crate::model::get_file_type_category(&format!(".{}", ext)) == "文档" {
        CandidateKind::Document
    } else {
        CandidateKind::Other
    }
}

fn installer_clue(value: &str) -> bool {
    let s = value.to_lowercase();
    ["setup", "installer", "install", "bootstrap", "unins", "安装程序", "安装包"]
        .iter().any(|key| s.contains(key))
}

fn is_launcher(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str())
        .map(|e| matches!(e.to_ascii_lowercase().as_str(), "exe" | "bat" | "cmd" | "lnk"))
        .unwrap_or(false)
}

fn direct_launchers(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).ok().into_iter().flatten().flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if entry.file_type().map(|t| t.is_file()).unwrap_or(false) && is_launcher(&path) {
                Some(path)
            } else {
                None
            }
        }).collect()
}

fn has_direct_launcher(dir: &Path) -> bool {
    !direct_launchers(dir).is_empty()
}

fn support_directory(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["app", "data", "config", "configs", "plugins", "plugin", "locales",
     "resources", "platforms", "lib", "libs", "bin", "binaries", "program", "programs", "runtime", "runtimes",
     "portable", "_internal", "qt", "themes", "translations"]
        .iter().any(|marker| name == *marker || name.starts_with(&format!("{}.", marker)))
}

/// Only treat a directory as one app bundle when a launcher and companion
/// assets belong together. A folder containing several unrelated EXEs is a collection.
fn inspectable_bundle(dir: &Path) -> Option<(Vec<PathBuf>, bool)> {
    let mut launchers = direct_launchers(dir);
    let mut child_dirs = Vec::new();
    let mut companion_files = 0usize;
    for entry in std::fs::read_dir(dir).ok()? {
        let entry = entry.ok()?;
        let kind = entry.file_type().ok()?;
        if kind.is_symlink() { continue; }
        if kind.is_dir() {
            child_dirs.push(entry.path());
        } else if kind.is_file() && !is_launcher(&entry.path()) {
            companion_files += 1;
        }
    }

    let nested_launcher_dirs: Vec<PathBuf> = child_dirs.iter()
        .filter(|path| has_direct_launcher(path))
        .cloned()
        .collect();

    let folder_label = dir.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
    let generic_collection = [
        "downloads", "download", "desktop", "programs", "software", "tools",
        "绿色软件", "已解压", "压缩包", "exe运行", "程序", "工具", "下载", "桌面",
    ].iter().any(|name| folder_label == *name);
    if generic_collection { return None; }

    if launchers.is_empty() {
        // Common green-app layout: Product\\App\\Product.exe plus sibling Data/Config folders.
        // Only group one nested launcher directory with clear app-folder evidence.
        let support_dirs = child_dirs.iter().filter(|path| {
            path.file_name().and_then(|n| n.to_str()).map(support_directory).unwrap_or(false)
        }).count();
        let folder_name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
        let generic_collection = [
            "downloads", "download", "desktop", "programs", "software", "tools",
            "绿色软件", "已解压", "压缩包", "exe运行", "程序", "工具", "下载", "桌面",
        ].iter().any(|name| folder_name == *name);
        if nested_launcher_dirs.len() != 1
            || !(support_dirs > 0 || companion_files > 0 || (child_dirs.len() == 1 && !generic_collection && meaningful(&folder_name)))
        {
            return None;
        }
        launchers = direct_launchers(&nested_launcher_dirs[0]);
    } else {
        // A folder containing several child app roots is a collection, not one app.
        // One nested helper launcher may still belong to the parent portable bundle.
        if nested_launcher_dirs.len() >= 2
            || (nested_launcher_dirs.len() > 0 && child_dirs.len() >= 3)
        {
            return None;
        }
    }
    if launchers.is_empty() { return None; }

    let support_dirs = child_dirs.iter().filter(|path| {
        path.file_name().and_then(|n| n.to_str()).map(support_directory).unwrap_or(false)
    }).count();
    let folder_name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
    let generic_collection = [
        "downloads", "download", "desktop", "programs", "software", "tools",
        "绿色软件", "已解压", "压缩包", "exe运行", "程序", "工具", "下载", "桌面",
    ].iter().any(|name| folder_name == *name);
    let has_named_app_folder = child_dirs.len() == 1 && !generic_collection
        && meaningful(&folder_name);
    let has_companions = companion_files > 0 || support_dirs > 0 || has_named_app_folder
        || !nested_launcher_dirs.is_empty();
    if !has_companions { return None; }

    launchers.sort_by_key(|path| {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
        let folder = dir.file_name().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
        let setup = installer_clue(&stem);
        (if stem == folder { 0 } else if !setup { 1 } else { 2 }, stem)
    });
    let installer = launchers.first().map(|p| installer_clue(&p.file_stem().and_then(|s| s.to_str()).unwrap_or(""))).unwrap_or(false);
    Some((launchers, installer))
}
fn inspect_bundle(dir: PathBuf, launchers: Vec<PathBuf>, installer: bool) -> Candidate {
    let primary = launchers.first().cloned();
    let mut metadata = Metadata::default();
    if let Some(path) = &primary {
        let ext = format!(".{}", path.extension().and_then(|e| e.to_str()).unwrap_or(""));
        if ext.eq_ignore_ascii_case(".exe") || ext.eq_ignore_ascii_case(".msi") {
            metadata = platform_metadata(path, &ext);
        }
    }
    let folder_name = cleaned(&dir.file_name().unwrap_or_default().to_string_lossy());
    let identified = [&metadata.name, &metadata.description].into_iter()
        .find(|s| meaningful(s)).map(|s| cleaned(s));
    let name = identified.clone().unwrap_or_else(|| folder_name.clone());

    let mut count = 0usize;
    let mut size = 0u64;
    let mut evidence_names = Vec::new();
    for entry in walkdir::WalkDir::new(&dir).follow_links(false).into_iter().skip(1) {
        match entry {
            Ok(entry) if entry.file_type().is_file() => {
                count += 1;
                size = size.saturating_add(entry.metadata().map(|m| m.len()).unwrap_or(0));
                if is_launcher(entry.path()) {
                    evidence_names.push(entry.file_name().to_string_lossy().into_owned());
                }
            }
            Ok(_) => {}
            Err(_) => {}
        }
    }
    let evidence = format!("{} {} {} {}", metadata.name, metadata.description, folder_name, evidence_names.join(" "));
    let (suggestion, reason) = classify(&evidence, "");
    let suggestion = if suggestion.trim().is_empty() { "待分类".to_string() } else { suggestion };
    Candidate {
        path: dir,
        kind: if installer { CandidateKind::InstallerBundle } else { CandidateKind::PortableBundle },
        primary_launcher: primary.clone(),
        file_count: count,
        total_size: size,
        name,
        publisher: cleaned(&metadata.publisher),
        description: cleaned(&metadata.description),
        version: primary.as_ref().and_then(|p| crate::model::read_file_version(p)).unwrap_or_default(),
        source: "目录结构识别：启动程序及其配套文件".into(),
        suggestion,
        reason,
        destination: String::new(),
        selected: false,
        use_name: identified.is_some(),
    }
}


fn find_child_directory(root: &Path, expected: &str) -> Option<PathBuf> {
    std::fs::read_dir(root).ok()?.filter_map(Result::ok).find_map(|entry| {
        let is_dir = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
        if is_dir && entry.file_name().to_string_lossy().eq_ignore_ascii_case(expected) {
            Some(entry.path())
        } else {
            None
        }
    })
}

fn is_green_software_root(root: &Path) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let name = root.file_name()?.to_string_lossy();
    if !name.eq_ignore_ascii_case("绿色软件") {
        return None;
    }
    Some((
        find_child_directory(root, "exe运行")?,
        find_child_directory(root, "压缩包")?,
        find_child_directory(root, "已解压")?,
    ))
}

fn recursive_launchers(root: &Path) -> Vec<PathBuf> {
    let mut launchers = walkdir::WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file() && is_launcher(entry.path()))
        .map(|entry| entry.into_path())
        .collect::<Vec<_>>();
    launchers.sort_by_key(|path| {
        let stem = path.file_stem().and_then(|value| value.to_str()).unwrap_or("").to_lowercase();
        let folder = root.file_name().and_then(|value| value.to_str()).unwrap_or("").to_lowercase();
        let setup = installer_clue(&stem);
        (if stem == folder { 0 } else if !setup { 1 } else { 2 }, stem)
    });
    launchers
}

/// Return the preferred launcher without exposing a bundle's internal files as separate tools.
pub fn primary_launcher_for_directory(root: &Path) -> Option<PathBuf> {
    recursive_launchers(root).into_iter().next()
}

fn apply_green_layout_subcategory(candidate: &mut Candidate, source_group: &str) {
    let subcategory = match candidate.kind {
        CandidateKind::StandaloneExecutable => "独立运行程序",
        CandidateKind::Installer => "安装程序",
        CandidateKind::Archive => "待解压软件包",
        CandidateKind::PortableBundle => "已解压绿色软件",
        CandidateKind::InstallerBundle => "安装程序目录",
        CandidateKind::Document => "文档资料",
        CandidateKind::Other => "其他文件",
    };
    let main_category = if candidate.suggestion.trim().is_empty() {
        "待分类"
    } else {
        candidate.suggestion.as_str()
    };
    candidate.suggestion = format!("{}/{}", main_category, subcategory);
    candidate.source = format!("{} · 来源分组：{}", candidate.source, source_group);
    candidate.reason = format!("{}；保留原始软件形态分组", candidate.reason);
}

fn inspect_green_directory(path: PathBuf, source_group: &str) -> Option<Candidate> {
    let file_count = walkdir::WalkDir::new(&path)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .count();
    if file_count == 0 {
        return None;
    }
    let launchers = recursive_launchers(&path);
    let installer = launchers.first()
        .map(|launcher| installer_clue(&launcher.file_stem().and_then(|value| value.to_str()).unwrap_or("")))
        .unwrap_or(false);
    let mut candidate = inspect_bundle(path, launchers, installer);
    apply_green_layout_subcategory(&mut candidate, source_group);
    Some(candidate)
}

fn inspect_green_file(path: PathBuf, source_group: &str) -> Option<Candidate> {
    let ext = format!(".{}", path.extension().and_then(|value| value.to_str()).unwrap_or(""));
    if !crate::model::is_supported_ext(&ext) {
        return None;
    }
    let mut candidate = inspect(path);
    apply_green_layout_subcategory(&mut candidate, source_group);
    Some(candidate)
}

/// Special handling for F:\\绿色软件: its three first-level folders are source
/// buckets, not a single software category. Every child directory is copied as a unit.
fn scan_green_software_layout(root: &Path, report: &mut Report) -> bool {
    let Some((exe_dir, archive_dir, extracted_dir)) = is_green_software_root(root) else {
        return false;
    };
    report.source_layout = Some(
        "已识别 F:\\绿色软件 结构：exe运行、压缩包、已解压。归档时会保留三种软件形态分组。".into()
    );

    let buckets = [
        (exe_dir, "exe运行"),
        (archive_dir, "压缩包"),
        (extracted_dir, "已解压"),
    ];
    for (bucket, group) in buckets {
        let entries = match std::fs::read_dir(&bucket) {
            Ok(entries) => entries,
            Err(error) => {
                report.errors.push(format!("无法读取来源目录 {}：{}", bucket.display(), error));
                continue;
            }
        };
        for entry in entries {
            match entry {
                Ok(entry) => {
                    let path = entry.path();
                    match entry.file_type() {
                        Ok(kind) if kind.is_symlink() => {
                            report.errors.push(format!("跳过符号链接：{}", path.display()));
                        }
                        Ok(kind) if kind.is_dir() => {
                            match inspect_green_directory(path.clone(), group) {
                                Some(candidate) => report.candidates.push(candidate),
                                None => report.errors.push(format!("目录没有可归档文件，已跳过：{}", path.display())),
                            }
                        }
                        Ok(kind) if kind.is_file() => {
                            if let Some(candidate) = inspect_green_file(path, group) {
                                report.candidates.push(candidate);
                            }
                        }
                        Ok(_) => {}
                        Err(error) => report.errors.push(format!("无法读取 {}：{}", path.display(), error)),
                    }
                }
                Err(error) => report.errors.push(format!("读取目录项失败：{}", error)),
            }
        }
    }

    // Include supported loose files placed directly under the selected root, without
    // flattening or absorbing the three named source buckets.
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                if let Some(candidate) = inspect_green_file(path, "根目录文件") {
                    report.candidates.push(candidate);
                }
            }
        }
    }

    report.candidates.sort_by(|a, b| a.path.cmp(&b.path));
    true
}

pub fn scan(mut files: Vec<PathBuf>, folder: Option<PathBuf>) -> Report {
    let mut report = Report::default();
    if let Some(folder) = folder.as_deref() {
        if scan_green_software_layout(folder, &mut report) {
            return report;
        }
    }
    let mut directories = Vec::new();
    if let Some(folder) = folder {
        for entry in walkdir::WalkDir::new(&folder).follow_links(false).into_iter() {
            match entry {
                Ok(entry) if entry.file_type().is_dir() => directories.push(entry.into_path()),
                Ok(entry) if entry.file_type().is_file() => files.push(entry.into_path()),
                Ok(_) => {},
                Err(error) => report.errors.push(error.to_string()),
            }
        }
    }
    directories.sort_by_key(|path| path.components().count());
    let mut bundle_roots: Vec<PathBuf> = Vec::new();
    for dir in directories {
        if bundle_roots.iter().any(|root| dir.starts_with(root)) { continue; }
        if let Some((launchers, installer)) = inspectable_bundle(&dir) {
            bundle_roots.push(dir.clone());
            report.candidates.push(inspect_bundle(dir, launchers, installer));
        }
    }

    files.sort();
    files.dedup();
    for path in files {
        if bundle_roots.iter().any(|root| path.starts_with(root)) { continue; }
        let ext = format!(".{}", path.extension().and_then(|v| v.to_str()).unwrap_or(""));
        if !crate::model::is_supported_ext(&ext) { continue; }
        match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_file() && !meta.file_type().is_symlink() => report.candidates.push(inspect(path)),
            Ok(_) => report.errors.push(format!("非普通文件，已跳过：{}", path.display())),
            Err(e) => report.errors.push(format!("{}: {}", path.display(), e)),
        }
    }
    report.candidates.sort_by(|a,b| a.path.cmp(&b.path));
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn green_software_root_keeps_exe_archives_and_extracted_bundles_separate() {
        let temp = std::env::temp_dir().join(format!(
            "toolbox-green-root-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        let root = temp.join("绿色软件");
        let exe = root.join("exe运行");
        let archives = root.join("压缩包");
        let extracted = root.join("已解压");
        std::fs::create_dir_all(&exe).unwrap();
        std::fs::create_dir_all(&archives).unwrap();
        std::fs::create_dir_all(&extracted).unwrap();

        let checker = exe.join("checker-win-x64.exe");
        let rename = exe.join("文件批量重命名.exe");
        let archive = archives.join("BCompare.zip");
        std::fs::write(&checker, b"checker").unwrap();
        std::fs::write(&rename, b"rename").unwrap();
        std::fs::write(&archive, b"archive").unwrap();

        let package_dir = archives.join("DG1342");
        std::fs::create_dir_all(package_dir.join("Data")).unwrap();
        std::fs::write(package_dir.join("setup.exe"), b"setup").unwrap();
        std::fs::write(package_dir.join("Data").join("config.dat"), b"data").unwrap();

        let winscp = extracted.join("WinSCP");
        std::fs::create_dir_all(winscp.join("Data")).unwrap();
        std::fs::write(winscp.join("WinSCP.exe"), b"launcher").unwrap();
        std::fs::write(winscp.join("WinSCP.dll"), b"dependency").unwrap();
        std::fs::write(winscp.join("Data").join("settings.xml"), b"settings").unwrap();

        let flashfxp = extracted.join("FlashFXP");
        std::fs::create_dir_all(flashfxp.join("App")).unwrap();
        std::fs::create_dir_all(flashfxp.join("Data")).unwrap();
        std::fs::write(flashfxp.join("App").join("FlashFXP.exe"), b"launcher").unwrap();
        std::fs::write(flashfxp.join("App").join("runtime.dll"), b"dependency").unwrap();
        std::fs::write(flashfxp.join("Data").join("settings.ini"), b"settings").unwrap();

        let report = scan(Vec::new(), Some(root.clone()));
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert!(report.source_layout.is_some());
        assert_eq!(report.candidates.len(), 5);

        let find = |path: &Path| report.candidates.iter().find(|item| item.path == path).unwrap();
        assert_eq!(find(&checker).kind, CandidateKind::StandaloneExecutable);
        assert!(find(&checker).suggestion.ends_with("/独立运行程序"));
        assert_eq!(find(&archive).kind, CandidateKind::Archive);
        assert!(find(&archive).suggestion.ends_with("/待解压软件包"));

        let package = find(&package_dir);
        assert_eq!(package.kind, CandidateKind::InstallerBundle);
        assert!(package.suggestion.ends_with("/安装程序目录"));
        assert_eq!(package.file_count, 2);

        let portable = find(&winscp);
        assert_eq!(portable.kind, CandidateKind::PortableBundle);
        assert!(portable.suggestion.ends_with("/已解压绿色软件"));
        assert_eq!(portable.file_count, 3);
        assert!(portable.primary_launcher.as_ref().unwrap().ends_with("WinSCP.exe"));

        let nested = find(&flashfxp);
        assert_eq!(nested.kind, CandidateKind::PortableBundle);
        assert!(nested.suggestion.ends_with("/已解压绿色软件"));
        assert_eq!(nested.file_count, 3);
        assert!(nested.primary_launcher.as_ref().unwrap().ends_with("FlashFXP.exe"));

        assert!(!report.candidates.iter().any(|item| item.path == winscp.join("WinSCP.exe")));
        assert!(!report.candidates.iter().any(|item| item.path == flashfxp.join("App").join("FlashFXP.exe")));
        std::fs::remove_dir_all(temp).unwrap();
    }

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
    fn portable_bundle_is_one_candidate_and_preserves_companion_tree() {
        let dir = std::env::temp_dir().join(format!("toolbox-portable-{}-{}",
            std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let root = dir.join("Downloads");
        let app = root.join("WinSCP");
        std::fs::create_dir_all(app.join("Data")).unwrap();
        std::fs::write(app.join("WinSCP.exe"), b"launcher").unwrap();
        std::fs::write(app.join("WinSCP.ini"), b"settings").unwrap();
        std::fs::write(app.join("WinSCP.dll"), b"dependency").unwrap();
        std::fs::write(app.join("Data").join("settings.xml"), b"portable data").unwrap();
        let report = scan(Vec::new(), Some(root.clone()));
        assert_eq!(report.candidates.len(), 1);
        let item = &report.candidates[0];
        assert_eq!(item.kind, CandidateKind::PortableBundle);
        assert_eq!(item.file_count, 4);
        assert_eq!(item.primary_launcher.as_deref(), Some(app.join("WinSCP.exe").as_path()));
        assert!(item.path.join("Data").join("settings.xml").is_file());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn portable_bundle_with_nested_app_launcher_keeps_sibling_data_folder() {
        let dir = std::env::temp_dir().join(format!("toolbox-nested-portable-{}-{}",
            std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let root = dir.join("Downloads");
        let app = root.join("MyGreenApp");
        std::fs::create_dir_all(app.join("App")).unwrap();
        std::fs::create_dir_all(app.join("Data")).unwrap();
        std::fs::write(app.join("App").join("MyGreenApp.exe"), b"launcher").unwrap();
        std::fs::write(app.join("App").join("runtime.dll"), b"dependency").unwrap();
        std::fs::write(app.join("Data").join("settings.ini"), b"portable settings").unwrap();
        let report = scan(Vec::new(), Some(root.clone()));
        assert_eq!(report.candidates.len(), 1);
        let item = &report.candidates[0];
        assert_eq!(item.kind, CandidateKind::PortableBundle);
        assert_eq!(item.primary_launcher.as_deref(), Some(app.join("App").join("MyGreenApp.exe").as_path()));
        assert_eq!(item.file_count, 3);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn generic_download_root_is_not_grouped_with_child_apps() {
        let dir = std::env::temp_dir().join(format!("toolbox-download-root-{}-{}",
            std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let root = dir.join("Downloads");
        std::fs::create_dir_all(root.join("Vendor")).unwrap();
        std::fs::write(root.join("setup.exe"), b"installer").unwrap();
        std::fs::write(root.join("Vendor").join("portable.exe"), b"launcher").unwrap();
        let report = scan(Vec::new(), Some(root.clone()));
        assert_eq!(report.candidates.len(), 2);
        assert!(report.candidates.iter().all(|item| !item.kind.is_directory()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn folder_with_unrelated_standalone_exes_is_not_grouped() {
        let dir = std::env::temp_dir().join(format!("toolbox-standalone-{}-{}",
            std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("checker.exe"), b"one").unwrap();
        std::fs::write(dir.join("rename.exe"), b"two").unwrap();
        let report = scan(Vec::new(), Some(dir.clone()));
        assert_eq!(report.candidates.len(), 2);
        assert!(report.candidates.iter().all(|item| item.kind == CandidateKind::StandaloneExecutable));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unknown_classification_gets_safe_review_category() {
        let (suggestion, reason) = classify("checker-win-x64", ".exe");
        let destination = if suggestion.trim().is_empty() { "待分类" } else { &suggestion };
        assert_eq!(destination, "待分类");
        assert!(reason.contains("缺少可靠用途线索"));
    }

    #[test]
    fn rules_classify_known_products_not_generic_installers() {
        assert_eq!(classify("RustDesk setup", ".exe").0, "网络工具");
        assert_eq!(classify("7-Zip", ".exe").0, "压缩解压");
        assert_eq!(classify("setup_123", ".exe").0, "");
        assert_eq!(classify("RustDesk and Photoshop", ".zip").0, "");
        assert_eq!(classify("notes", ".pdf").0, "文档资料");
        assert!(!meaningful("Setup"));
        assert_eq!(classify_file_kind(Path::new("setup.exe"), &Metadata::default()), CandidateKind::Installer);
        assert_eq!(classify_file_kind(Path::new("tool.exe"), &Metadata::default()), CandidateKind::StandaloneExecutable);
        assert_eq!(classify_file_kind(Path::new("tool.zip"), &Metadata::default()), CandidateKind::Archive);
    }
}
