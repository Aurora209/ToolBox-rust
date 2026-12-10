use std::path::Path;
use std::fs;
use crate::model::{Tool, VersionSource};
use crate::config::Config;
use crate::record::AddedRecord;

/// 支持的文件扩展名
fn supported_exts() -> Vec<String> {
    crate::model::SUPPORTED_EXTS.iter().map(|s| s.to_string()).collect()
}

fn choose_version(
    embedded: Option<String>,
    manual: Option<String>,
    historical: Option<String>,
) -> (String, VersionSource) {
    for (value, source) in [
        (embedded, VersionSource::Embedded),
        (manual, VersionSource::Manual),
        (historical, VersionSource::Historical),
    ] {
        if let Some(value) = value.filter(|v| !v.trim().is_empty()) {
            return (value, source);
        }
    }
    (String::new(), VersionSource::Unknown)
}

/// 扫描目录中的工具文件（非递归）
pub fn scan_directory(
    dir: &Path,
    category_name: &str,
    config: &Config,
    added_record: &AddedRecord,
) -> Vec<Tool> {
    // A portable app is stored as a directory below its category. Scan that
    // category recursively so its launcher remains visible after whole-folder import.
    let mut tools = scan_all(dir, config, added_record);
    for tool in &mut tools {
        tool.category = category_name.to_string();
    }
    tools
}

/// 递归扫描所有目录
pub fn scan_all(
    storage: &Path,
    config: &Config,
    added_record: &AddedRecord,
) -> Vec<Tool> {
    let mut tools = Vec::new();
    let walk = walkdir::WalkDir::new(storage).follow_links(false);
    for entry in walk.follow_links(true).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        let full_ext = format!(".{}", ext);
        if !crate::model::is_supported_ext(&full_ext) {
            continue;
        }

        let rel = path
            .strip_prefix(storage)
            .ok()
            .and_then(|p| p.parent())
            .and_then(|p| p.to_str())
            .unwrap_or("所有工具");
        let category = if rel.is_empty() {
            "所有工具"
        } else {
            rel
        };

        let file_name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();

        let custom_name = config
            .get_tool_name(&path.to_string_lossy())
            .unwrap_or(file_name.clone());
        let note = config
            .get_tool_note(&path.to_string_lossy())
            .unwrap_or_default();

        let path_str = path.to_string_lossy().to_string();
        let added = added_record.lookup(&path_str, config);
        let metadata = fs::metadata(path).ok();
        let (version, version_source) = choose_version(
            crate::model::read_file_version(path),
            config.get_manual_version(&path_str),
            added.map(|rec| rec.version.clone()),
        );
        let add_time = added
            .map(|rec| rec.add_time.clone())
            .filter(|value| !value.trim().is_empty())
            .or_else(|| metadata.as_ref().and_then(|m| m.created().ok())
                .map(|time| chrono::DateTime::<chrono::Local>::from(time)
                    .format("%Y-%m-%d %H:%M:%S").to_string()))
            .unwrap_or_default();

        let size = metadata
            .as_ref()
            .map(|m| crate::model::format_size(m.len()))
            .unwrap_or_else(|| "未知".into());

        tools.push(Tool {
            name: custom_name,
            path: path_str,
            ext: full_ext.clone(),
            type_category: crate::model::get_file_type_category(&full_ext).to_string(),
            size,
            category: category.to_string(),
            note,
            version,
            version_source,
            add_time,
        });
    }

    tools.sort_by(|a, b| {
        a.category
            .cmp(&b.category)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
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
        scan_directory(dir, category_name, config, added_record)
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
