/// 文件版本信息读取
#[derive(Debug, Clone, Default)]
pub struct VersionInfo {
    pub file_version: String,
    pub product_version: String,
    pub product_name: String,
}

/// 获取文件的版本信息
#[cfg(windows)]
pub fn get_file_version_info(file_path: &str) -> Option<VersionInfo> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
    };

    let wide_path: Vec<u16> = file_path
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    // 通过注册表读取版本信息（简化方式）
    // 完整实现需要 SHGetFileInfoW + GetFileVersionInfoW
    // 这里提供一个基础版本
    let _ = (wide_path, HKEY_LOCAL_MACHINE, KEY_READ, RegOpenKeyExW, RegQueryValueExW, RegCloseKey, PCWSTR);

    // 暂时返回 None，后续完善
    None
}

/// 非 Windows 平台
#[cfg(not(windows))]
pub fn get_file_version_info(_file_path: &str) -> Option<VersionInfo> {
    None
}
