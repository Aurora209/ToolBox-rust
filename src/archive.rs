use std::io::Read;
use std::path::Path;

/// 安全解压：检查路径是否在目标目录内
fn is_within_directory(base_dir: &Path, target: &Path) -> bool {
    let Ok(base) = base_dir.canonicalize() else { return false };
    let Ok(target) = target.canonicalize() else { return base == target };
    base == target || target.starts_with(&base)
}

/// 安全解压 zip
pub fn extract_zip(zip_path: &Path, extract_to: &Path) -> Result<(), String> {
    let file = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;

    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(|e| e.to_string())?;
        let out_path = extract_to.join(file.name());

        if !is_within_directory(extract_to, &out_path) {
            return Err(format!("检测到不安全的压缩条目路径：{}", file.name()));
        }

        if file.is_dir() {
            let _ = std::fs::create_dir_all(&out_path);
        } else {
            if let Some(parent) = out_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let mut out = std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
            std::io::copy(&mut file, &mut out).map_err(|e| e.to_string())?;
        }
    }

    Ok(())
}

/// 安全解压 tar
pub fn extract_tar(tar_path: &Path, extract_to: &Path) -> Result<(), String> {
    let file = std::fs::File::open(tar_path).map_err(|e| e.to_string())?;
    let mut decoder = flate2::read::GzDecoder::new(file);
    let mut archive = tar::Archive::new(&mut decoder);

    let entries = archive
        .entries()
        .map_err(|e| e.to_string())?;
    for entry in entries {
        let mut entry = entry.map_err(|e| e.to_string())?;
        let out_path = extract_to.join(entry.path().unwrap_or_default());

        if !is_within_directory(extract_to, &out_path) {
            return Err(format!(
                "检测到不安全的压缩条目路径：{}",
                entry.path().map(|p| p.display().to_string()).unwrap_or_default()
            ));
        }

        entry.unpack(&out_path).map_err(|e| e.to_string())?;
    }

    Ok(())
}

/// 安全解压 7z（完整容器解析）
pub fn extract_7z(sevenz_path: &Path, extract_to: &Path) -> Result<(), String> {
    use sevenz_rust2::{ArchiveReader, Password};

    let password = Password::new("");
    let mut reader = ArchiveReader::open(sevenz_path, password)
        .map_err(|e| format!("7z 读取失败: {}", e))?;

    let files: Vec<_> = reader.archive().files.clone();

    for file in &files {
        let entry_name = &file.name;
        let out_path = extract_to.join(entry_name);

        if !is_within_directory(extract_to, &out_path) {
            return Err(format!("检测到不安全的压缩条目路径：{}", entry_name));
        }

        // 目录标志位 0x40
        if file.is_directory() {
            let _ = std::fs::create_dir_all(&out_path);
        } else {
            if let Some(parent) = out_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let data = reader.read_file(entry_name).map_err(|e| e.to_string())?;
            std::fs::write(&out_path, data).map_err(|e| e.to_string())?;
        }
    }

    Ok(())
}

/// 根据扩展名选择解压方式
pub fn extract_archive(archive_path: &Path, extract_to: &Path) -> Result<(), String> {
    let ext = archive_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    match ext.as_str() {
        "zip" => extract_zip(archive_path, extract_to),
        "tar" | "gz" | "bz2" | "xz" => extract_tar(archive_path, extract_to),
        "7z" => extract_7z(archive_path, extract_to),
        "rar" => {
            // 调用 unrar 命令行工具解压
            let out_dir = extract_to.join(
                archive_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("extracted"),
            );
            std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
            let status = std::process::Command::new("unrar")
                .arg("x")
                .arg("-y")
                .arg(archive_path.to_string_lossy().to_string())
                .arg(format!("{}\\", out_dir.display()))
                .status()
                .map_err(|e| format!("未找到 unrar 工具：{}\n请安装 unrar 并添加到 PATH", e))?;
            if !status.success() {
                return Err(format!("unrar 解压失败（退出码 {}）", status.code().unwrap_or(-1)));
            }
            Ok(())
        },
        _ => Err(format!("不支持的压缩格式: .{}", ext)),
    }
}
