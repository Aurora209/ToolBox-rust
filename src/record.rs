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

/// 工具使用记录集合（对应 tools_record.json）。
///
/// 兼容两种历史布局：
/// 1. 包装格式：{"records": {"分类/工具名": {...}}}
/// 2. 旧版平铺格式：{"分类/工具名": {...}}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToolsRecord {
    pub records: std::collections::HashMap<String, UsageRecord>,
    /// 如果已有文件无法识别，禁止后续自动保存，避免用空集合覆盖原文件。
    #[serde(skip)]
    load_warning: Option<String>,
}

impl ToolsRecord {
    /// 从文件加载两种兼容格式。
    pub fn load(app_dir: &Path) -> Self {
        let path = app_dir.join("tools_record.json");
        if !path.exists() {
            return Self::default();
        }

        let json = match std::fs::read_to_string(&path) {
            Ok(json) => json,
            Err(error) => {
                return Self {
                    load_warning: Some(format!("读取 {} 失败：{}", path.display(), error)),
                    ..Self::default()
                };
            }
        };

        // 当前结构化格式优先；如果不是该格式，再尝试兼容旧版平铺 map。
        match serde_json::from_str::<ToolsRecord>(&json) {
            Ok(mut record) => {
                record.load_warning = None;
                record
            }
            Err(wrapper_error) => {
                match serde_json::from_str::<std::collections::HashMap<String, UsageRecord>>(&json) {
                    Ok(records) => Self {
                        records,
                        load_warning: None,
                    },
                    Err(flat_error) => Self {
                        records: std::collections::HashMap::new(),
                        load_warning: Some(format!(
                            "无法识别 {} 的使用记录格式；为保护原始历史记录，已暂停自动写入。包装格式错误：{}；平铺格式错误：{}",
                            path.display(), wrapper_error, flat_error
                        )),
                    },
                }
            }
        }
    }

    /// 返回加载警告；非空时表示自动保存已被保护性禁用。
    pub fn load_warning(&self) -> Option<&str> {
        self.load_warning.as_deref()
    }

    /// 保存为统一的包装格式，并在替换前保留上一份文件。
    pub fn save(&self, app_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(warning) = &self.load_warning {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, warning.clone()).into());
        }

        std::fs::create_dir_all(app_dir)?;
        let path = app_dir.join("tools_record.json");
        let temp_path = app_dir.join("tools_record.json.tmp");
        let backup_path = app_dir.join("tools_record.json.bak");

        // 始终写出包装格式，与 load 的主格式保持一致。
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(&temp_path, json)?;

        let had_original = path.exists();
        if had_original {
            if let Err(error) = std::fs::copy(&path, &backup_path) {
                let _ = std::fs::remove_file(&temp_path);
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    format!("备份旧使用记录失败，已保留原文件：{}", error),
                ).into());
            }
            if let Err(error) = std::fs::remove_file(&path) {
                let _ = std::fs::remove_file(&temp_path);
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    format!("无法替换使用记录，原文件仍保留：{}", error),
                ).into());
            }
        }

        if let Err(error) = std::fs::rename(&temp_path, &path) {
            // Windows 上替换失败时，仅从本次保存创建的备份恢复，避免误用陈旧备份。
            let restore_result = if had_original && backup_path.exists() && !path.exists() {
                std::fs::copy(&backup_path, &path).map(|_| ())
            } else {
                Ok(())
            };
            let _ = std::fs::remove_file(&temp_path);
            return match restore_result {
                Ok(()) => Err(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    format!("写入使用记录失败：{}；原记录已保留或恢复", error),
                ).into()),
                Err(restore_error) => Err(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    format!(
                        "写入使用记录失败：{}；自动恢复也失败：{}。请勿删除 tools_record.json.bak",
                        error, restore_error
                    ),
                ).into()),
            };
        }

        Ok(())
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

#[cfg(test)]
mod tools_record_tests {
    use super::{ToolsRecord, UsageRecord};
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn test_dir(label: &str) -> PathBuf {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("toolbox-record-{}-{}-{}", label, std::process::id(), nonce));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_records() -> HashMap<String, UsageRecord> {
        let mut records = HashMap::new();
        records.insert(
            "办公工具/编辑器".to_string(),
            UsageRecord {
                name: "编辑器".to_string(),
                category: "办公工具".to_string(),
                path: r"D:\Tools\editor.exe".to_string(),
                first_added: "2026-12-01 09:00:00".to_string(),
                last_used: "2026-12-08 10:30:00".to_string(),
                usage_count: 7,
            },
        );
        records
    }

    #[test]
    fn loads_wrapped_records_format() {
        let dir = test_dir("wrapped");
        let expected = sample_records();
        let json = serde_json::to_string(&ToolsRecord {
            records: expected,
            load_warning: None,
        }).unwrap();
        std::fs::write(dir.join("tools_record.json"), json).unwrap();

        let loaded = ToolsRecord::load(&dir);
        assert!(loaded.load_warning().is_none());
        let record = loaded.records.get("办公工具/编辑器").unwrap();
        assert_eq!(record.usage_count, 7);
        assert_eq!(record.path, r"D:\Tools\editor.exe");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn loads_legacy_flat_map_format() {
        let dir = test_dir("flat");
        let expected = sample_records();
        let json = serde_json::to_string_pretty(&expected).unwrap();
        std::fs::write(dir.join("tools_record.json"), json).unwrap();

        let loaded = ToolsRecord::load(&dir);
        assert!(loaded.load_warning().is_none());
        let record = loaded.records.get("办公工具/编辑器").unwrap();
        assert_eq!(record.usage_count, 7);
        assert_eq!(record.last_used, "2026-12-08 10:30:00");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn saves_wrapped_format_and_round_trips() {
        let dir = test_dir("roundtrip");
        let mut record = ToolsRecord { records: sample_records(), load_warning: None };
        record.save(&dir).unwrap();

        let json = std::fs::read_to_string(dir.join("tools_record.json")).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(value.get("records").and_then(|v| v.as_object()).is_some());

        let loaded = ToolsRecord::load(&dir);
        assert!(loaded.load_warning().is_none());
        assert_eq!(loaded.records.get("办公工具/编辑器").unwrap().usage_count, 7);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn migrates_flat_map_to_wrapped_format_and_keeps_legacy_backup() {
        let dir = test_dir("migration");
        let legacy_records = sample_records();
        let legacy_json = serde_json::to_string_pretty(&legacy_records).unwrap();
        std::fs::write(dir.join("tools_record.json"), &legacy_json).unwrap();

        let mut loaded = ToolsRecord::load(&dir);
        assert!(loaded.load_warning().is_none());
        loaded.record_usage(r"D:\Tools\new.exe", "新工具", "办公工具");
        loaded.save(&dir).unwrap();

        let current: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(dir.join("tools_record.json")).unwrap()
        ).unwrap();
        assert!(current.get("records").and_then(|v| v.as_object()).is_some());
        assert!(current["records"].get("办公工具/编辑器").is_some());
        assert!(current["records"].get("办公工具/新工具").is_some());

        let backup = std::fs::read_to_string(dir.join("tools_record.json.bak")).unwrap();
        let old: HashMap<String, UsageRecord> = serde_json::from_str(&backup).unwrap();
        assert_eq!(old.get("办公工具/编辑器").unwrap().usage_count, 7);
        assert!(!old.contains_key("办公工具/新工具"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn refuses_to_overwrite_unrecognized_existing_file() {
        let dir = test_dir("invalid");
        let original = "{ this is not valid json; keep me";
        std::fs::write(dir.join("tools_record.json"), original).unwrap();

        let mut loaded = ToolsRecord::load(&dir);
        assert!(loaded.load_warning().is_some());
        loaded.record_usage(r"D:\Tools\new.exe", "新工具", "办公工具");
        assert!(loaded.save(&dir).is_err());

        let unchanged = std::fs::read_to_string(dir.join("tools_record.json")).unwrap();
        assert_eq!(unchanged, original);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn keeps_previous_record_backup_before_replacement() {
        let dir = test_dir("backup");
        let mut record = ToolsRecord { records: sample_records(), load_warning: None };
        record.save(&dir).unwrap();
        record.record_usage(r"D:\Tools\new.exe", "新工具", "办公工具");
        record.save(&dir).unwrap();

        let backup = std::fs::read_to_string(dir.join("tools_record.json.bak")).unwrap();
        let old: ToolsRecord = serde_json::from_str(&backup).unwrap();
        assert_eq!(old.records.get("办公工具/编辑器").unwrap().usage_count, 7);
        assert!(!old.records.contains_key("办公工具/新工具"));
        let _ = std::fs::remove_dir_all(dir);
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

#[cfg(test)]
mod added_record_tests {
    use super::AddedRecord;
    use crate::config::Config;
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn records_import_time_and_detected_version_for_the_stored_path() {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("toolbox-added-record-{}-{}", std::process::id(), nonce));
        std::fs::create_dir_all(&dir).unwrap();
        let mut config = Config::load(&dir);
        let mut record = AddedRecord { entries: HashMap::new() };
        let path = r"C:\Storage\网络工具\sample.exe";

        record.record_added(&mut config, path, "sample", "网络工具", "", "1.2.3.4");
        let entry = record.lookup(path, &config).unwrap();
        assert!(!entry.add_time.is_empty());
        assert_eq!(entry.version, "1.2.3.4");
        assert_eq!(entry.category, "网络工具");

        let normalized = path.replace('/', "\\").to_ascii_lowercase();
        assert!(config.get_tool_added_record(&normalized).is_some());
        let _ = std::fs::remove_dir_all(dir);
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
pub fn edit_note(
    app: &mut crate::App,
    tool_path: &str,
    new_note: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    if new_note.trim().is_empty() {
        app.config.remove_tool_note(tool_path);
    } else {
        app.config.set_tool_note(tool_path, new_note.trim());
    }
    app.config.save()
}
