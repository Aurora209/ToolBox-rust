use std::path::{Path, PathBuf};
use ini::Ini;

/// 配置文件管理器
pub struct Config {
    pub ini: Ini,
    pub path: PathBuf,
}

impl Config {
    /// 加载或创建配置文件
    pub fn load(app_dir: &Path) -> Self {
        let path = app_dir.join("ToolBox.ini");
        let ini = if path.exists() {
            Ini::load_from_file(&path).unwrap_or_else(|_| Self::create_default_ini())
        } else {
            Self::create_default_ini()
        };
        let mut config = Self { ini, path };
        config.ensure_sections();
        config
    }

    fn create_default_ini() -> Ini {
        let mut ini = Ini::new();
        ini.with_section(Some("General"))
            .set("window_width", "1200")
            .set("window_height", "800")
            .set("auto_record", "1")
            .set("scan_interval", "30")
            .set("enable_subcategories", "1")
            .set("display_mode", "grid")
            .set("show_welcome_on_startup", "1");
        ini.with_section(Some("Categories")).set("count", "0");
        ini.with_section(Some("Subcategories")).set("count", "0");
        ini.with_section(Some("ToolInfo")).set("count", "0");
        ini.with_section(Some("ToolAddedRecord")).set("count", "0");
        ini
    }

    pub fn ensure_sections(&mut self) {
        for section in &["General", "Categories", "Subcategories", "ToolInfo", "ToolAddedRecord"] {
            let s: &str = section;
            if self.ini.section(Some(s)).is_none() {
                let _ = self.ini.with_section(Some(s.to_string())).set("count", "0");
            }
        }
    }

    /// 保存配置到文件
    pub fn save(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.ensure_sections();
        self.ini.write_to_file(&self.path)?;
        Ok(())
    }

    /// 获取配置值
    pub fn get_str(&self, section: &str, key: &str, default: &str) -> String {
        self.ini
            .section(Some(section))
            .and_then(|s| s.get(key))
            .unwrap_or(default)
            .to_string()
    }

    /// 获取 bool 值
    pub fn get_bool(&self, section: &str, key: &str, default: bool) -> bool {
        self.ini
            .section(Some(section))
            .and_then(|s| s.get(key))
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(default)
    }

    /// 获取 int 值
    pub fn get_int(&self, section: &str, key: &str, default: i64) -> i64 {
        self.ini
            .section(Some(section))
            .and_then(|s| s.get(key))
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    }

    /// 设置配置值
    pub fn set(&mut self, section: &str, key: &str, value: &str) {
        let _ = self.ini.with_section(Some(section.to_string())).set(key, value);
    }

    /// 获取所有主分类
    pub fn get_categories(&self) -> Vec<String> {
        let count = self.get_int("Categories", "count", 0);
        let mut cats = Vec::new();
        for i in 1..=count {
            let name = self.get_str("Categories", &i.to_string(), "");
            if !name.is_empty() {
                cats.push(name);
            }
        }
        cats
    }

    /// 获取子分类
    pub fn get_subcategories(&self, cat_idx: i64) -> Vec<String> {
        let prefix = format!("{}_", cat_idx);
        let mut entries = Vec::new();
        if let Some(section) = self.ini.section(Some("Subcategories")) {
            for (key, value) in section.iter() {
                if let Some(index) = key.strip_prefix(&prefix).and_then(|rest| rest.parse::<i64>().ok()) {
                    if index > 0 && !value.trim().is_empty() { entries.push((index, value.to_string())); }
                }
            }
        }
        entries.sort_by_key(|(index, _)| *index);
        entries.into_iter().map(|(_, value)| value).collect()
    }

    /// 设置工具名称
    pub fn set_tool_name(&mut self, tool_path: &str, name: &str) {
        self.set("ToolInfo", &format!("{}_name", tool_path), name);
    }

    /// 获取工具名称
    pub fn get_tool_name(&self, tool_path: &str) -> Option<String> {
        self.ini
            .section(Some("ToolInfo"))
            .and_then(|s| s.get(&format!("{}_name", tool_path)))
            .map(|s| s.to_string())
    }

    /// 设置工具备注
    pub fn set_tool_note(&mut self, tool_path: &str, note: &str) {
        // Store as a JSON string so multi-line notes and delimiter characters
        // survive INI persistence without corrupting adjacent fields.
        let encoded = serde_json::to_string(note).unwrap_or_else(|_| note.to_string());
        self.set("ToolInfo", &format!("{}_note", tool_path), &encoded);
    }

    /// 获取工具备注；兼容早期直接存储的纯文本备注。
    pub fn get_tool_note(&self, tool_path: &str) -> Option<String> {
        self.ini
            .section(Some("ToolInfo"))
            .and_then(|s| s.get(&format!("{}_note", tool_path)))
            .map(|value| {
                serde_json::from_str::<String>(value).unwrap_or_else(|_| value.to_string())
            })
    }

    /// 手动版本与名称、备注分开保存。使用相对应用目录的键，便于整体迁移。
    fn manual_version_key(&self, tool_path: &str) -> String {
        let path = Path::new(tool_path);
        let relative = self.path.parent()
            .and_then(|parent| path.strip_prefix(parent).ok())
            .unwrap_or(path);
        // Encode the normalized path as hex to avoid INI key delimiter/escape issues.
        let normalized = relative.to_string_lossy().replace('/', "\\");
        normalized.to_ascii_lowercase().as_bytes().iter()
            .map(|b| format!("{:02x}", b)).collect::<Vec<_>>().join("")
    }

    pub fn get_manual_version(&self, tool_path: &str) -> Option<String> {
        let key = self.manual_version_key(tool_path);
        self.ini.section(Some("ManualVersions"))
            .and_then(|section| section.get(&key))
            .map(str::to_owned)
            .filter(|value| !value.trim().is_empty())
    }

    pub fn set_manual_version(&mut self, tool_path: &str, version: &str) {
        let key = self.manual_version_key(tool_path);
        if version.trim().is_empty() {
            if let Some(section) = self.ini.section_mut(Some("ManualVersions")) {
                section.remove(&key);
            }
        } else {
            self.set("ManualVersions", &key, version.trim());
        }
    }

    /// 记录工具添加信息
    pub fn record_tool_added(&mut self, key: &str, value: &str) {
        self.set("ToolAddedRecord", key, value);
    }

    /// 获取工具添加记录
    pub fn get_tool_added_record(&self, key: &str) -> Option<String> {
        self.ini
            .section(Some("ToolAddedRecord"))
            .and_then(|s| s.get(key))
            .map(|s| s.to_string())
    }

    /// 删除工具记录
    pub fn remove_tool_record(&mut self, key: &str) {
        if let Some(section) = self.ini.section_mut(Some("ToolAddedRecord")) {
            section.remove(key);
        }
    }

    /// 删除 ToolInfo 记录
    pub fn remove_tool_info(&mut self, tool_path: &str) {
        self.set_manual_version(tool_path, "");
        if let Some(section) = self.ini.section_mut(Some("ToolInfo")) {
            section.remove(&format!("{}_name", tool_path));
            section.remove(&format!("{}_note", tool_path));
        }
    }

    /// 清空自定义名称时不删除其他元数据。
    pub fn remove_tool_name(&mut self, tool_path: &str) {
        if let Some(section) = self.ini.section_mut(Some("ToolInfo")) {
            section.remove(&format!("{}_name", tool_path));
        }
    }

    /// 仅删除工具备注，不影响用户自定义名称。
    pub fn remove_tool_note(&mut self, tool_path: &str) {
        if let Some(section) = self.ini.section_mut(Some("ToolInfo")) {
            section.remove(&format!("{}_note", tool_path));
        }
    }

    /// 添加主分类
    pub fn add_main_category(&mut self, name: &str) {
        let count = self.get_int("Categories", "count", 0) + 1;
        self.set("Categories", &count.to_string(), name);
        self.set("Categories", "count", &count.to_string());
    }

    /// Ensure a suggested category exists. Supports one optional subcategory path (main/sub).
    /// Returns true when the configuration was changed.
    pub fn ensure_category_path(&mut self, category_path: &str) -> Result<bool, String> {
        let parts: Vec<&str> = category_path.split('/').collect();
        if parts.is_empty() || parts.len() > 2 {
            return Err("分类路径格式无效。".into());
        }
        let valid = |name: &str| {
            let name = name.trim();
            !name.is_empty() && name != "." && name != ".."
                && name.chars().count() <= 48
                && !name.chars().any(|ch| ch.is_control() || "\\/:*?\"<>|".contains(ch))
        };
        if !valid(parts[0]) || (parts.len() == 2 && !valid(parts[1])) {
            return Err("分类名称包含空白、路径分隔符或 Windows 不允许的字符。".into());
        }
        let main_name = parts[0].trim();
        let categories = self.get_categories();
        let mut changed = false;
        let main_idx = if let Some(index) = categories.iter().position(|name| name == main_name) {
            index as i64 + 1
        } else {
            self.add_main_category(main_name);
            changed = true;
            self.get_categories().len() as i64
        };
        if parts.len() == 2 {
            let sub_name = parts[1].trim();
            if !self.get_subcategories(main_idx).iter().any(|name| name == sub_name) {
                self.add_subcategory(main_idx, sub_name);
                changed = true;
            }
        }
        Ok(changed)
    }

    /// 删除主分类
    pub fn delete_main_category(&mut self, idx: i64) {
        let count = self.get_int("Categories", "count", 0);
        if idx < 1 || idx > count {
            return;
        }
        // Move subsequent category entries left, including the final entry.
        for i in idx..count {
            let val = self.get_str("Categories", &(i + 1).to_string(), "");
            self.set("Categories", &i.to_string(), &val);
        }
        if let Some(section) = self.ini.section_mut(Some("Categories")) {
            section.remove(&count.to_string());
        }
        self.set("Categories", "count", &(count - 1).to_string());

        // Keep subcategories attached to their original parent after reindexing.
        let entries: Vec<(String, String, i64, i64)> = self.ini.section(Some("Subcategories"))
            .map(|section| section.iter().filter_map(|(key, value)| {
                let (parent, child) = key.split_once('_')?;
                Some((key.to_string(), value.to_string(), parent.parse().ok()?, child.parse().ok()?))
            }).collect()).unwrap_or_default();
        if let Some(section) = self.ini.section_mut(Some("Subcategories")) {
            for (key, _, parent, _) in &entries {
                if *parent >= idx { section.remove(key); }
            }
        }
        for (_, value, parent, child) in entries {
            if parent > idx {
                self.set("Subcategories", &format!("{}_{}", parent - 1, child), &value);
            }
        }
        // Only the registration changes; no filesystem deletion.
    }

    /// 添加子分类
    pub fn add_subcategory(&mut self, cat_idx: i64, name: &str) {
        let mut subs = self.get_subcategories(cat_idx);
        subs.push(name.to_string());
        self.write_subcategories(cat_idx, &subs);
    }

    fn write_subcategories(&mut self, cat_idx: i64, subs: &[String]) {
        let prefix = format!("{}_", cat_idx);
        if let Some(section) = self.ini.section_mut(Some("Subcategories")) {
            let keys: Vec<String> = section.iter().filter_map(|(key, _)| {
                key.strip_prefix(&prefix).and_then(|rest| rest.parse::<i64>().ok()).map(|_| key.to_string())
            }).collect();
            for key in keys { section.remove(&key); }
        }
        for (index, name) in subs.iter().enumerate() {
            self.set("Subcategories", &format!("{}_{}", cat_idx, index + 1), name);
        }
    }

    /// Unregister only; never remove a physical directory or files.
    pub fn delete_subcategory(&mut self, cat_idx: i64, sub_idx: i64) {
        let mut subs = self.get_subcategories(cat_idx);
        if sub_idx < 1 || sub_idx as usize > subs.len() { return; }
        subs.remove(sub_idx as usize - 1);
        self.write_subcategories(cat_idx, &subs);
    }
}

/// 获取应用目录
pub fn app_dir() -> PathBuf {
    crate::model::app_dir()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subcategories_are_sorted_and_reindexed_without_losing_siblings() {
        let mut config = Config { ini: Config::create_default_ini(), path: PathBuf::new() };
        config.add_main_category("A");
        config.set("Subcategories", "1_3", "C");
        config.set("Subcategories", "1_1", "A");
        config.set("Subcategories", "1_2", "B");
        assert_eq!(config.get_subcategories(1), vec!["A", "B", "C"]);
        config.delete_subcategory(1, 2);
        assert_eq!(config.get_subcategories(1), vec!["A", "C"]);
        config.add_subcategory(1, "D");
        assert_eq!(config.get_subcategories(1), vec!["A", "C", "D"]);
    }

    #[test]
    fn manual_versions_persist_and_remain_independent() {
        let dir = std::env::temp_dir().join(format!("toolbox-version-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Storage").join("sample.zip");
        let path = path.to_string_lossy();
        let mut config = Config::load(&dir);
        config.set_tool_name(&path, "自定义名称");
        config.set_tool_note(&path, "备注");
        config.set_manual_version(&path, "v2.5 Beta");
        config.save().unwrap();
        let mut loaded = Config::load(&dir);
        assert_eq!(loaded.get_manual_version(&path).as_deref(), Some("v2.5 Beta"));
        loaded.remove_tool_name(&path);
        assert_eq!(loaded.get_manual_version(&path).as_deref(), Some("v2.5 Beta"));
        assert_eq!(loaded.get_tool_note(&path).as_deref(), Some("备注"));
        loaded.set_manual_version(&path, "");
        assert_eq!(loaded.get_manual_version(&path), None);
        assert_eq!(loaded.get_tool_note(&path).as_deref(), Some("备注"));
        loaded.save().unwrap();
        assert_eq!(Config::load(&dir).get_manual_version(&path), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn note_storage_round_trips_multiline_and_legacy_plain_text() {
        let mut config = Config { ini: Config::create_default_ini(), path: PathBuf::new() };
        let path = r"C:\\Storage\\Network\\tool.exe";
        let multiline = "第一行备注\n第二行备注 | 参数说明";
        config.set_tool_note(path, multiline);
        assert_eq!(config.get_tool_note(path).as_deref(), Some(multiline));

        config.set("ToolInfo", &format!("{}_note", path), "旧版纯文本备注");
        assert_eq!(config.get_tool_note(path).as_deref(), Some("旧版纯文本备注"));
    }

    #[test]
    fn ensure_category_path_creates_missing_categories_once() {
        let mut config = Config { ini: Config::create_default_ini(), path: PathBuf::new() };
        assert!(config.ensure_category_path("网络工具").unwrap());
        assert!(!config.ensure_category_path("网络工具").unwrap());
        assert!(config.ensure_category_path("网络工具/远程连接").unwrap());
        assert!(!config.ensure_category_path("网络工具/远程连接").unwrap());
        assert_eq!(config.get_categories(), vec!["网络工具".to_string()]);
        assert_eq!(config.get_subcategories(1), vec!["远程连接".to_string()]);
        assert!(config.ensure_category_path("../危险目录").is_err());
    }

    #[test]
    fn clearing_note_does_not_remove_custom_tool_name() {
        let mut config = Config { ini: Config::create_default_ini(), path: PathBuf::new() };
        let path = r"C:\\Storage\\Network\\tool.exe";
        config.set_tool_name(path, "我的工具名称");
        config.set_tool_note(path, "这是备注");
        config.remove_tool_note(path);
        assert_eq!(config.get_tool_name(path).as_deref(), Some("我的工具名称"));
        assert_eq!(config.get_tool_note(path), None);
    }

    #[test]
    fn removing_categories_preserves_other_subcategories() {
        let mut config = Config { ini: Config::create_default_ini(), path: PathBuf::new() };
        config.add_main_category("A");
        config.add_main_category("B");
        config.add_main_category("C");
        config.add_subcategory(2, "B-child");
        config.add_subcategory(3, "C-child");
        config.delete_main_category(2);
        assert_eq!(config.get_categories(), vec!["A".to_string(), "C".to_string()]);
        assert_eq!(config.get_subcategories(2), vec!["C-child".to_string()]);
        config.delete_main_category(2);
        config.delete_main_category(1);
        assert!(config.get_categories().is_empty());
    }
}
