use std::path::Path;
use serde::{Deserialize, Serialize};
use crate::config::Config;

/// 工具使用记录
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageRecord {
    pub name: String,
    pub category: String,
    pub path: String,
    pub first_added: String,
    pub last_used: String,
    pub usage_count: u32,
}

/// 工具使用记录集合（对应 tools_record.json）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToolsRecord {
    pub records: std::collections::HashMap<String, UsageRecord>,
}

impl ToolsRecord {
    /// 从文件加载
    pub fn load(app_dir: &Path) -> Self {
        let path = app_dir.join("tools_record.json");
        if path.exists() {
            if let Ok(json) = std::fs::read_to_string(&path) {
                if let Ok(record) = serde_json::from_str(&json) {
                    return record;
                }
            }
        }
        Self::default()
    }

    /// 保存到文件
    pub fn save(&self, app_dir: &Path) {
        let path = app_dir.join("tools_record.json");
        if let Ok(json) = serde_json::to_string_pretty(&self.records) {
            let _ = std::fs::write(&path, json);
        }
    }

    /// 记录工具使用
    pub fn record_usage(&mut self, tool_path: &str, tool_name: &str, category: &str) {
        let key = format!("{}/{}", category, tool_name);
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();

        let rec = self
            .records
            .entry(key)
            .or_insert(UsageRecord {
                name: tool_name.into(),
                category: category.into(),
                path: tool_path.into(),
                first_added: now.clone(),
                last_used: now.clone(),
                usage_count: 0,
            });

        rec.last_used = now;
        rec.usage_count += 1;
    }

    /// 清理不存在的记录
    pub fn prune_missing(&mut self) {
        self.records.retain(|_k, v| Path::new(&v.path).exists());
    }
}

/// 工具添加记录（版本/添加时间/备注）
#[derive(Debug, Clone)]
pub struct AddedEntry {
    pub name: String,
    pub category: String,
    pub add_time: String,
    pub tool_type: String,
    pub note: String,
    pub version: String,
}

/// 工具添加记录集合（从 ToolAddedRecord ini section 加载）
pub struct AddedRecord {
    pub entries: std::collections::HashMap<String, AddedEntry>,
}

impl AddedRecord {
    /// 从配置加载
    pub fn load(config: &Config, _storage_path: &Path) -> Self {
        let mut entries = std::collections::HashMap::new();

        if let Some(section) = config.ini.section(Some("ToolAddedRecord".to_string())) {
            for (key, _val) in section.iter() {
                if key == "count" {
                    continue;
                }
                let value = config.get_str("ToolAddedRecord", key, "");
                let parts: Vec<&str> = value.split('|').collect();
                if parts.len() >= 6 {
                    let norm_key = key.to_lowercase();
                    entries.insert(
                        norm_key,
                        AddedEntry {
                            name: parts[0].into(),
                            category: parts[1].into(),
                            add_time: parts[2].into(),
                            tool_type: parts[3].into(),
                            note: parts[4].into(),
                            version: parts[5].into(),
                        },
                    );
                }
            }
        }

        Self { entries }
    }

    /// 查找工具记录
    pub fn lookup(&self, tool_path: &str, _config: &Config) -> Option<&AddedEntry> {
        let norm: String = tool_path
            .replace('/', "\\")
            .chars()
            .map(|c| c.to_ascii_lowercase())
            .collect();
        self.entries.get(&norm)
    }

    /// 记录工具添加
    pub fn record_added(
        &mut self,
        config: &mut Config,
        tool_path: &str,
        tool_name: &str,
        category: &str,
        note: &str,
        version: &str,
    ) {
        let add_time = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let ext = std::path::Path::new(tool_path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        let tool_type = crate::model::get_file_type_category(&format!(".{}", ext));

        let norm_key: String = tool_path
            .replace('/', "\\")
            .chars()
            .map(|c| c.to_ascii_lowercase())
            .collect();

        self.entries.insert(
            norm_key.clone(),
            AddedEntry {
                name: tool_name.into(),
                category: category.into(),
                add_time: add_time.clone(),
                tool_type: tool_type.to_string(),
                note: note.into(),
                version: version.into(),
            },
        );

        config.record_tool_added(
            &norm_key,
            &format!("{}|{}|{}|{}|{}|{}", tool_name, category, add_time, tool_type, note, version),
        );
    }

    /// 清理不存在的记录
    pub fn prune_missing(&mut self, config: &mut Config, storage_path: &Path) {
        let keep: Vec<String> = self
            .entries
            .keys()
            .filter(|k| storage_path.join(k.replace('\\', "/")).exists())
            .cloned()
            .collect();

        self.entries.retain(|k, _v| keep.contains(k));

        for key in self.entries.keys().cloned() {
            if !keep.contains(&key) {
                config.remove_tool_record(&key);
            }
        }
        let _ = config.save();
    }
}

/// 修改工具名称
pub fn rename_tool(app: &mut crate::App, tool_path: &str, new_name: &str) {
    if new_name.is_empty() {
        app.config.remove_tool_info(tool_path);
    } else {
        app.config.set_tool_name(tool_path, new_name);
    }
    let _ = app.config.save();
}

/// 编辑备注
pub fn edit_note(app: &mut crate::App, tool_path: &str, new_note: &str) {
    if new_note.is_empty() {
        app.config.remove_tool_info(tool_path);
    } else {
        app.config.set_tool_note(tool_path, new_note);
    }
    let _ = app.config.save();
}
