use std::path::Path;
use crate::model::Tool;

/// 运行或处理工具
pub fn run_or_extract(app: &mut crate::App, tool: &Tool) {
    let path = Path::new(&tool.path);
    if !path.exists() {
        app.status_msg = "文件不存在".into();
        return;
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    // Path::extension() 返回不带点的扩展名。
    let archives = ["zip", "rar", "7z", "tar", "gz", "bz2", "xz"];

    if archives.iter().any(|a| a == &ext) {
        // 压缩包：提示使用压缩包管理
        app.show_archive_manager = true;
        app.status_msg = "请使用压缩包管理窗口解压".into();
        return;
    }

    if ext == ".py" || ext == ".pyw" {
        // 脚本：用 python 运行
        match std::process::Command::new("python").arg(&tool.path).spawn() {
            Ok(_) => {
                if app.auto_record {
                    app.tools_record.record_usage(&tool.path, &tool.name, &tool.category);
                    let app_dir = crate::config::app_dir();
                    if let Err(error) = app.tools_record.save(&app_dir) {
                        app.status_msg = format!("脚本已启动，但使用记录未保存：{}", error);
                        return;
                    }
                }
                app.status_msg = format!("已启动脚本: {}", tool.name);
            }
            Err(e) => {
                app.status_msg = format!("脚本启动失败：{}。请检查 Python 是否已安装并加入 PATH", e);
            }
        }
        return;
    }

    // 可执行文件：直接打开
    match open::that(&tool.path) {
        Ok(_) => {
            if app.auto_record {
                app.tools_record.record_usage(&tool.path, &tool.name, &tool.category);
                let app_dir = crate::config::app_dir();
                if let Err(error) = app.tools_record.save(&app_dir) {
                    app.status_msg = format!("工具已启动，但使用记录未保存：{}", error);
                    return;
                }
            }
            app.status_msg = format!("已启动: {}", tool.name);
        }
        Err(e) => {
            app.status_msg = format!("运行失败: {}", e);
        }
    }
}

/// 删除工具（文件 + 记录）
pub fn delete_tool(app: &mut crate::App, tool: &Tool) -> Result<(), String> {
    if let Some(warning) = app.tools_record.load_warning() {
        return Err(format!(
            "使用记录文件无法识别，为保护历史记录，已取消删除操作：{}",
            warning
        ));
    }
    let path = Path::new(&tool.path);

    // 只有实际文件删除成功后，才清理工具库记录。
    if !path.is_file() {
        return Err(format!("文件不存在或不是普通文件：{}", tool.path));
    }
    std::fs::remove_file(path)
        .map_err(|e| format!("删除文件失败：{} ({})", tool.path, e))?;

    // 删除自定义图标
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let parent = path.parent().unwrap_or(std::path::Path::new("."));
    for ext in &[".ico", ".png"] {
        let icon = parent.join(format!("{}{}", stem, ext));
        if icon.exists() {
            let _ = std::fs::remove_file(&icon);
        }
    }

    // 清理记录
    app.config.ensure_sections();
    let norm_key: String = tool
        .path
        .replace('/', "\\")
        .chars()
        .map(|c| c.to_ascii_lowercase())
        .collect();
    app.config.remove_tool_record(&norm_key);
    app.config.remove_tool_info(&tool.path);

    // 清理使用记录
    app.tools_record
        .records
        .retain(|_k, v| v.path != tool.path);
    let app_dir = crate::config::app_dir();
    app.tools_record.save(&app_dir)
        .map_err(|e| format!("文件已删除，但使用记录保存失败：{}", e))?;
    app.config.save().map_err(|e| format!("文件已删除，但保存配置失败：{}", e))?;
    Ok(())
}
