/// 获取工具图标（emoji 字符串，egui 文本渲染）
pub fn get_tool_icon(
    tool_path: &str,
    tool_name: &str,
    file_type: &str,
    ext: &str,
) -> String {
    use std::path::Path;

    let path = Path::new(tool_path);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or(tool_name);

    // 检查自定义图标文件
    let custom_ico = path.with_extension("ico");
    let custom_png = path.with_extension("png");

    if custom_ico.exists() || custom_png.exists() {
        return "🖼️".into();
    }

    // 按类型返回 emoji
    crate::model::get_emoji_icon(file_type, ext).to_string()
}
