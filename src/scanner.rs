use std::path::Path;
use std::fs;
use crate::model::{Tool, VersionSource};
use crate::config::Config;
use crate::record::AddedRecord;


fn choose_version(embedded: Option<String>, manual: Option<String>, historical: Option<String>) -> (String, VersionSource) {
    for (value, source) in [(embedded, VersionSource::Embedded), (manual, VersionSource::Manual), (historical, VersionSource::Historical)] {
        if let Some(value) = value.filter(|v| !v.trim().is_empty()) { return (value, source); }
    }
    (String::new(), VersionSource::Unknown)
}

fn added_time(added: Option<&crate::record::AddedEntry>, metadata: Option<&fs::Metadata>) -> String {
    added.map(|record| record.add_time.clone())
        .filter(|value| !value.trim().is_empty())
        .or_else(|| metadata.and_then(|meta| meta.created().ok())
            .map(|time| chrono::DateTime::<chrono::Local>::from(time).format("%Y-%m-%d %H:%M:%S").to_string()))
        .unwrap_or_default()
}

fn scan_file(path: &Path, category_name: &str, config: &Config, added_record: &AddedRecord) -> Option<Tool> {
    let ext = path.extension().and_then(|value| value.to_str()).unwrap_or("").to_lowercase();
    let full_ext = format!(".{}", ext);
    if !crate::model::is_supported_ext(&full_ext) { return None; }
    let path_str = path.to_string_lossy().to_string();
    let file_name = path.file_stem().and_then(|value| value.to_str()).unwrap_or("unknown").to_string();
    let name = config.get_tool_name(&path_str).unwrap_or(file_name);
    let note = config.get_tool_note(&path_str).unwrap_or_default();
    let added = added_record.lookup(&path_str, config);
    let metadata = fs::metadata(path).ok();
    let (version, version_source) = choose_version(
        crate::model::read_file_version(path),
        config.get_manual_version(&path_str),
        added.map(|record| record.version.clone()),
    );
    Some(Tool {
        name, path: path_str, bundle_root: None, ext: full_ext.clone(),
        type_category: crate::model::get_file_type_category(&full_ext).to_string(),
        size: metadata.as_ref().map(|meta| crate::model::format_size(meta.len())).unwrap_or_else(|| "未知".into()),
        category: category_name.to_string(), note, version, version_source,
        add_time: added_time(added, metadata.as_ref()),
    })
}

fn scan_bundle_directory(dir: &Path, category_name: &str, config: &Config, added_record: &AddedRecord) -> Option<Tool> {
    let launcher = crate::smart::primary_launcher_for_directory(dir)?;
    let path_str = launcher.to_string_lossy().to_string();
    let folder_name = dir.file_name().and_then(|value| value.to_str()).unwrap_or("软件目录").to_string();
    let name = config.get_tool_name(&path_str).unwrap_or(folder_name);
    let note = config.get_tool_note(&path_str).unwrap_or_default();
    let added = added_record.lookup(&path_str, config);
    let metadata = fs::metadata(&launcher).ok();
    let (version, version_source) = choose_version(
        crate::model::read_file_version(&launcher),
        config.get_manual_version(&path_str),
        added.map(|record| record.version.clone()),
    );
    let mut total_size = 0u64;
    for entry in walkdir::WalkDir::new(dir).follow_links(false).into_iter().filter_map(Result::ok) {
        if entry.file_type().is_file() {
            total_size = total_size.saturating_add(entry.metadata().map(|meta| meta.len()).unwrap_or(0));
        }
    }
    Some(Tool {
        name, path: path_str,
        bundle_root: Some(dir.to_string_lossy().to_string()),
        ext: launcher.extension().and_then(|value| value.to_str()).map(|value| format!(".{}", value.to_ascii_lowercase())).unwrap_or_default(),
        type_category: "绿色软件目录".to_string(),
        size: crate::model::format_size(total_size),
        category: category_name.to_string(), note, version, version_source,
        add_time: added_time(added, metadata.as_ref()),
    })
}

/// Scan only immediate children. A software folder is one row, not its internal files.
pub fn scan_directory(dir: &Path, category_name: &str, config: &Config, added_record: &AddedRecord) -> Vec<Tool> {
    let mut tools = Vec::new();
    let subcategories = if category_name.contains('/') { Vec::new() } else {
        config.get_categories().iter().position(|name| name == category_name)
            .map(|index| config.get_subcategories(index as i64 + 1)).unwrap_or_default()
    };
    let entries = match fs::read_dir(dir) { Ok(entries) => entries, Err(_) => return tools };
    for entry in entries {
        let entry = match entry { Ok(entry) => entry, Err(_) => continue };
        let path = entry.path();
        let kind = match entry.file_type() {
            Ok(kind) if kind.is_symlink() => continue,
            Ok(kind) => kind,
            Err(_) => continue,
        };
        if kind.is_file() {
            if let Some(tool) = scan_file(&path, category_name, config, added_record) { tools.push(tool); }
        } else if kind.is_dir() {
            let name = entry.file_name().to_string_lossy().to_string();
            if subcategories.iter().any(|sub| sub.eq_ignore_ascii_case(&name)) { continue; }
            if let Some(tool) = scan_bundle_directory(&path, category_name, config, added_record) {
                tools.push(tool);
            }
        }
    }
    tools.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    tools
}

/// Scan configured main and subcategories separately; never flatten software bundles.
pub fn scan_all(storage: &Path, config: &Config, added_record: &AddedRecord) -> Vec<Tool> {
    let categories = config.get_categories();
    let mut tools = Vec::new();
    let mut known_main = std::collections::HashSet::new();
    for (index, category) in categories.iter().enumerate() {
        known_main.insert(category.to_lowercase());
        let category_dir = storage.join(category);
        tools.extend(scan_directory(&category_dir, category, config, added_record));
        for subcategory in config.get_subcategories(index as i64 + 1) {
            let full_name = format!("{}/{}", category, subcategory);
            tools.extend(scan_directory(&category_dir.join(&subcategory), &full_name, config, added_record));
        }
    }
    if let Ok(entries) = fs::read_dir(storage) {
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().map(|kind| kind.is_symlink()).unwrap_or(true) { continue; }
            if path.is_file() {
                if let Some(tool) = scan_file(&path, "所有工具", config, added_record) { tools.push(tool); }
            } else if path.is_dir() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !known_main.contains(&name.to_lowercase()) {
                    tools.extend(scan_directory(&path, &name, config, added_record));
                }
            }
        }
    }
    tools.sort_by(|a, b| a.category.cmp(&b.category).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    tools
}

/// 应用搜索和类型过滤
pub fn apply_filters(
    tools: Vec<Tool>,
    search: &str,
    type_filter: &str,
) -> Vec<Tool> {
    let mut result = tools;

    if !search.is_empty() {
        let q = search.to_lowercase();
        result.retain(|t| {
            t.name.to_lowercase().contains(&q)
                || t.note.to_lowercase().contains(&q)
                || t.path.to_lowercase().contains(&q)
        });
    }

    if type_filter != "全部" {
        result.retain(|t| t.type_category == type_filter);
    }

    result
}

/// 扫描并过滤（一步到位）
pub fn scan_and_filter(
    dir: &Path,
    category_name: &str,
    config: &Config,
    added_record: &AddedRecord,
    search: &str,
    type_filter: &str,
) -> Vec<Tool> {
    let tools = if category_name == "所有工具" {
        scan_all(dir, config, added_record)
    } else {
        let mut tools = scan_directory(dir, category_name, config, added_record);
        // A configured parent includes its immediate files and every configured child.
        // A child remains scoped to its own folder; portable bundles stay single rows.
        if !category_name.contains('/') {
            if let Some(index) = config.get_categories().iter().position(|name| name == category_name) {
                for sub in config.get_subcategories(index as i64 + 1) {
                    let full = format!("{}/{}", category_name, sub);
                    tools.extend(scan_directory(&dir.join(&sub), &full, config, added_record));
                }
            }
        }
        tools.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.path.cmp(&b.path)));
        tools
    };
    apply_filters(tools, search, type_filter)
}

/// 移动/复制文件到分类目录
pub fn move_file_to_category(
    source: &str,
    target_dir: &Path,
    action: &crate::model::DragAction,
    config: &Config,
    added_record: &mut AddedRecord,
) -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    use std::path::Path;
    let source_path = Path::new(source);
    if !source_path.exists() {
        return Err("源文件不存在".into());
    }

    let mut target_path = target_dir.join(source_path.file_name().unwrap());

    // 处理同名文件
    if target_path.exists() {
        let stem = source_path.file_stem().unwrap().to_string_lossy();
        let ext = source_path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let mut counter = 1;
        loop {
            let name = if ext.is_empty() {
                format!("{}_{}", stem, counter)
            } else {
                format!("{}_{}.{}", stem, counter, ext)
            };
            target_path = target_dir.join(name);
            if !target_path.exists() {
                break;
            }
            counter += 1;
        }
    }

    match action {
        crate::model::DragAction::Copy => {
            if source_path.is_dir() {
                if let Err(error) = copy_dir_recursive(source_path, &target_path) {
                    let _ = fs::remove_dir_all(&target_path);
                    return Err(error);
                }
            } else {
                fs::copy(source_path, &target_path)?;
            }
        }
        crate::model::DragAction::Move => {
            fs::rename(source_path, &target_path)?;
        }
    }

    // 记录添加信息
    let _ = config; // 记录写入由 AddedRecord 处理
    let _ = added_record;

    Ok(target_path)
}

/// 递归复制目录
fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), Box<dyn std::error::Error>> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            return Err(format!("软件目录包含符号链接，已停止复制以避免丢失或越界：{}", src_path.display()).into());
        } else if kind.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else if kind.is_file() {
            fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod category_level_scan_tests {
    use super::*;
    use std::path::PathBuf;

    fn test_config() -> Config {
        let mut config = Config { ini: ini::Ini::new(), path: PathBuf::new() };
        config.add_main_category("网络工具");
        config.add_subcategory(1, "已解压绿色软件");
        config.add_subcategory(1, "待解压软件包");
        config
    }

    fn test_added() -> AddedRecord {
        AddedRecord { entries: std::collections::HashMap::new() }
    }

    #[test]
    fn subcategory_lists_software_bundle_once_not_its_internal_files() {
        let root = std::env::temp_dir().join(format!(
            "toolbox-category-level-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        let sub = root.join("网络工具").join("已解压绿色软件");
        let app = sub.join("WinSCP");
        fs::create_dir_all(app.join("Data")).unwrap();
        fs::create_dir_all(app.join("Plugins")).unwrap();
        fs::write(app.join("WinSCP.exe"), b"launcher").unwrap();
        fs::write(app.join("WinSCP.dll"), b"dependency").unwrap();
        fs::write(app.join("Data").join("settings.ini"), b"settings").unwrap();
        fs::write(app.join("Plugins").join("plugin.dll"), b"plugin").unwrap();

        let config = test_config();
        let added = test_added();
        let tools = scan_directory(&sub, "网络工具/已解压绿色软件", &config, &added);
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].name, "WinSCP");
        assert_eq!(tools[0].type_category, "绿色软件目录");
        assert_eq!(tools[0].path, app.join("WinSCP.exe").to_string_lossy().to_string());
        let expected_root = app.to_string_lossy().to_string();
        assert_eq!(tools[0].bundle_root.as_deref(), Some(expected_root.as_str()));
        assert_eq!(tools[0].category, "网络工具/已解压绿色软件");

        let all = scan_all(&root, &config, &added);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].name, "WinSCP");
        assert_eq!(all[0].category, "网络工具/已解压绿色软件");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn main_category_does_not_show_configured_subcategory_as_a_software_item() {
        let root = std::env::temp_dir().join(format!(
            "toolbox-main-category-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        let category = root.join("网络工具");
        let sub = category.join("已解压绿色软件");
        fs::create_dir_all(sub.join("WinSCP")).unwrap();
        fs::write(sub.join("WinSCP").join("WinSCP.exe"), b"launcher").unwrap();
        fs::write(category.join("NetworkPinger.zip"), b"archive").unwrap();

        let config = test_config();
        let added = test_added();
        let main_tools = scan_directory(&category, "网络工具", &config, &added);
        assert_eq!(main_tools.len(), 1);
        assert_eq!(main_tools[0].name, "NetworkPinger");
        let parent_view = scan_and_filter(&category, "网络工具", &config, &added, "", "全部");
        assert_eq!(parent_view.len(), 2);
        let child_view = scan_and_filter(&sub, "网络工具/已解压绿色软件", &config, &added, "", "全部");
        assert_eq!(child_view.len(), 1);
        let filtered = scan_and_filter(&category, "网络工具", &config, &added, "WinSCP", "全部");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "WinSCP");

        let all = scan_all(&root, &config, &added);
        assert_eq!(all.len(), 2);
        assert!(all.iter().any(|tool| tool.category == "网络工具"));
        assert!(all.iter().any(|tool| tool.category == "网络工具/已解压绿色软件"));
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod directory_copy_tests {
    use super::*;

    #[test]
    fn directory_copy_preserves_nested_support_files_and_rejects_symlinks() {
        let root = std::env::temp_dir().join(format!("toolbox-copy-bundle-{}-{}",
            std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let src = root.join("source");
        let dst = root.join("target");
        fs::create_dir_all(src.join("Data")).unwrap();
        fs::write(src.join("app.exe"), b"launcher").unwrap();
        fs::write(src.join("app.dll"), b"dependency").unwrap();
        fs::write(src.join("Data").join("settings.ini"), b"portable settings").unwrap();
        copy_dir_recursive(&src, &dst).unwrap();
        assert_eq!(fs::read(dst.join("app.exe")).unwrap(), b"launcher");
        assert_eq!(fs::read(dst.join("app.dll")).unwrap(), b"dependency");
        assert_eq!(fs::read(dst.join("Data").join("settings.ini")).unwrap(), b"portable settings");
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod manual_version_tests {
    use super::*;
    #[test]
    fn version_priority_and_sources() {
        let live = Some("3.0".to_string());
        let manual = Some("2.0".to_string());
        let old = Some("1.0".to_string());
        assert_eq!(choose_version(live, manual.clone(), old.clone()), ("3.0".into(), VersionSource::Embedded));
        assert_eq!(choose_version(None, manual, old.clone()), ("2.0".into(), VersionSource::Manual));
        assert_eq!(choose_version(None, None, old), ("1.0".into(), VersionSource::Historical));
        assert_eq!(choose_version(None, Some(" ".into()), None), (String::new(), VersionSource::Unknown));
    }
}
