#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
// 编译为 Windows GUI 程序（无控制台窗口）

mod config;
mod model;
mod scanner;
mod duplicates;
mod smart;
mod record;
mod archive;
mod runner;
mod icons;
mod ui;

use model::{Tool, DisplayMode, DragAction};
use std::path::PathBuf;

fn main() -> Result<(), eframe::Error> {
    // 加载中文字体（优先系统字体）
    let font_paths: Vec<&str> = vec![
        // Windows 系统字体
        "C:\\Windows\\Fonts\\msyh.ttc",
        "C:\\Windows\\Fonts\\msyh.ttf",
        "C:\\Windows\\Fonts\\simhei.ttf",
        "C:\\Windows\\Fonts\\simsun.ttc",
        // Linux 系统字体
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    ];

    let mut cjk_font: Option<Vec<u8>> = None;
    for path in &font_paths {
        if let Ok(data) = std::fs::read(path) {
            if !data.is_empty() {
                cjk_font = Some(data);
                break;
            }
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([1000.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        "本地文件管理器",
        options,
        Box::new(move |cc| {
            // 注册中文字体
            if let Some(font_bytes) = cjk_font {
                let mut fonts = egui::FontDefinitions::default();
                fonts.font_data.insert(
                    "CJK".to_string(),
                    egui::FontData::from_owned(font_bytes),
                );
                for family in [
                    egui::FontFamily::Proportional,
                    egui::FontFamily::Monospace,
                ] {
                    if let Some(list) = fonts.families.get_mut(&family) {
                        list.push("CJK".to_string());
                    }
                }
                cc.egui_ctx.set_fonts(fonts);
            }
            Ok(Box::new(App::default()))
        }),
    )
}

pub struct App {
    pub config: config::Config,
    pub storage_path: PathBuf,
    pub tools_record: record::ToolsRecord,
    pub added_record: record::AddedRecord,

    // UI 状态
    pub display_mode: DisplayMode,
    pub search_query: String,
    pub type_filter: String,
    pub drag_action: DragAction,
    pub selected_category: Option<String>,
    pub showing_all: bool,
    pub status_msg: String,
    pub auto_record: bool,

    // 当前显示的工具列表
    pub current_tools: Vec<Tool>,
    pub current_category_name: String,
    pub category_input: String,
    pub selected_tool_paths: std::collections::HashSet<String>,
    pub pending_delete_tools: Vec<Tool>,

    // 对话框
    pub show_category_settings: bool,
    pub show_tools_record: bool,
    pub show_archive_manager: bool,
    pub show_auto_record_settings: bool,
    pub show_import_files: bool,
    pub show_welcome: bool,
    pub duplicate_only: bool,
    pub duplicate_groups_by_path: std::collections::HashMap<PathBuf, usize>,
    pub duplicate_scan_pending: Option<bool>,
    pub show_duplicate_manager: bool,
    pub show_checksums: bool,
    pub checksum_path: Option<PathBuf>,
    pub checksum_job: Option<(PathBuf, std::sync::mpsc::Receiver<Result<duplicates::Checksums, String>>)>,
    pub checksum_result: Option<Result<duplicates::Checksums, String>>,
    pub checksum_expected: String,
    pub show_smart: bool,
    pub smart_report: Option<smart::Report>,
    pub smart_scan: Option<std::sync::mpsc::Receiver<smart::Report>>,
    pub smart_results: Vec<String>,
    pub duplicate_report: Option<duplicates::ScanReport>,
    pub duplicate_scan: Option<std::sync::mpsc::Receiver<duplicates::ScanReport>>,
    pub duplicate_scan_error: Option<String>,
    pub allow_duplicate_import: bool,
    pub import_details: Vec<String>,

    // 右键菜单目标
    pub context_menu_tool: Option<usize>,

    // 编辑对话框
    pub edit_name_tool: Option<usize>,
    pub edit_name_value: String,
    pub edit_note_tool: Option<usize>,
    pub edit_note_value: String,
    pub edit_version_tool: Option<usize>,
    pub edit_version_value: String,
    pub edit_version_error: Option<String>,
}

impl Default for App {
    fn default() -> Self {
        let app_dir = config::app_dir();
        let config = config::Config::load(&app_dir);
        let storage_path = app_dir.join("Storage");
        let _ = std::fs::create_dir_all(&storage_path);

        let tools_record = record::ToolsRecord::load(&app_dir);
        let added_record = record::AddedRecord::load(&config, &storage_path);
        let auto_record = config.get_bool("General", "auto_record", true);
        let status_msg = if tools_record.load_warning().is_some() {
            "使用记录格式异常：已暂停自动写入，原文件未修改".to_string()
        } else {
            "就绪".to_string()
        };

        let mut app = Self {
            config,
            storage_path,
            tools_record,
            added_record,
            display_mode: DisplayMode::Grid,
            search_query: String::new(),
            type_filter: "全部".into(),
            drag_action: DragAction::Copy,
            selected_category: None,
            showing_all: true,
            status_msg,
            auto_record,
            current_tools: Vec::new(),
            current_category_name: "所有工具".into(),
            category_input: String::new(),
            selected_tool_paths: std::collections::HashSet::new(),
            pending_delete_tools: Vec::new(),
            show_category_settings: false,
            show_tools_record: false,
            show_archive_manager: false,
            show_auto_record_settings: false,
            show_import_files: false,
            show_welcome: true,
            duplicate_only: false,
            duplicate_groups_by_path: std::collections::HashMap::new(),
            duplicate_scan_pending: Some(false),
            show_duplicate_manager: false,
            show_checksums: false,
            checksum_path: None,
            checksum_job: None,
            checksum_result: None,
            checksum_expected: String::new(),
            show_smart: false,
            smart_report: None,
            smart_scan: None,
            smart_results: Vec::new(),
            duplicate_report: None,
            duplicate_scan: None,
            duplicate_scan_error: None,
            allow_duplicate_import: false,
            import_details: Vec::new(),
            context_menu_tool: None,
            edit_name_tool: None,
            edit_name_value: String::new(),
            edit_note_tool: None,
            edit_note_value: String::new(),
            edit_version_tool: None,
            edit_version_value: String::new(),
            edit_version_error: None,
        };

        app.refresh_tools();
        app
    }
}

impl App {
    /// 获取当前扫描目录
    pub fn current_scan_dir(&self) -> PathBuf {
        if self.showing_all || self.selected_category.is_none() {
            self.storage_path.clone()
        } else {
            self.storage_path.join(self.selected_category.as_deref().unwrap_or(""))
        }
    }

    /// 刷新工具列表
    pub fn refresh_tools(&mut self) {
        // Indices belong to the previous visible list; never edit a different item after a refresh.
        self.edit_name_tool = None;
        self.edit_note_tool = None;
        self.edit_version_tool = None;
        self.edit_version_error = None;
        self.context_menu_tool = None;
        let dir = self.current_scan_dir();
        self.current_category_name = if self.showing_all {
            "所有工具".into()
        } else {
            self.selected_category.clone().unwrap_or_default()
        };
        self.current_tools = scanner::scan_and_filter(
            &dir,
            &self.current_category_name,
            &self.config,
            &self.added_record,
            &self.search_query,
            &self.type_filter,
        );
        if self.duplicate_only {
            self.current_tools.retain(|tool| self.duplicate_groups_by_path.contains_key(std::path::Path::new(&tool.path)));
        }
        // 过滤条件或分类变化后，只保留当前仍可见的选择，避免误批量操作。
        self.selected_tool_paths
            .retain(|path| self.current_tools.iter().any(|tool| tool.path == *path));
    }

    /// 运行工具
    pub fn run_tool(&mut self, tool: &Tool) {
        // 运行结果与错误状态由 runner 写入，避免在这里覆盖失败提示。
        runner::run_or_extract(self, tool);
    }

    /// 删除工具
    pub fn delete_tool(&mut self, tool: &Tool) -> Result<(), String> {
        let result = runner::delete_tool(self, tool);
        // A failed record save may still follow a successful physical deletion.
        self.request_duplicate_scan(false);
        // 即使配置保存失败或文件已不存在，也刷新界面，避免保留过期行。
        self.refresh_tools();
        match result {
            Ok(()) => {
                self.status_msg = format!("已删除: {}", tool.name);
                Ok(())
            }
            Err(error) => {
                self.status_msg = error.clone();
                Err(error)
            }
        }
    }

    /// 复制路径
    pub fn copy_path(&mut self, tool: &Tool, ctx: &egui::Context) {
        ctx.copy_text(tool.bundle_root.clone().unwrap_or_else(|| tool.path.clone()));
        self.status_msg = "路径已复制到剪贴板".into();
    }

    /// 修改标题
    pub fn rename_tool(&mut self, tool: &Tool, new_name: &str) {
        record::rename_tool(self, &tool.path, new_name);
        self.refresh_tools();
        self.status_msg = "工具名称已更新".into();
    }

    /// 编辑备注
    pub fn edit_note(&mut self, tool: &Tool, new_note: &str) -> Result<(), String> {
        record::edit_note(self, &tool.path, new_note)
            .map_err(|error| format!("备注保存失败：{}", error))?;
        self.refresh_tools();
        self.status_msg = "备注已保存".into();
        Ok(())
    }

    pub fn begin_version_edit(&mut self, idx: usize, tool: &Tool) {
        if tool.version_source == model::VersionSource::Embedded {
            return;
        }
        self.edit_version_tool = Some(idx);
        self.edit_version_value = self.config.get_manual_version(&tool.path)
            .unwrap_or_else(|| tool.version.clone());
        self.edit_version_error = None;
    }

    pub fn edit_version(&mut self, tool: &Tool, value: &str) -> Result<(), String> {
        let value = value.trim();
        if value.chars().count() > 100 || value.chars().any(char::is_control) {
            return Err("版本号最多 100 个字符，不能包含换行或控制字符。".into());
        }
        let path = std::path::Path::new(&tool.path);
        if !path.is_file() {
            return Err("文件已不存在，请刷新工具列表。".into());
        }
        if model::read_file_version(path).is_some() {
            return Err("文件已有可读取的版本资源，请刷新列表查看。".into());
        }
        let previous = self.config.get_manual_version(&tool.path);
        self.config.set_manual_version(&tool.path, value);
        if let Err(error) = self.config.save() {
            self.config.set_manual_version(&tool.path, previous.as_deref().unwrap_or(""));
            return Err(format!("版本号保存失败：{}", error));
        }
        self.refresh_tools();
        self.status_msg = if value.is_empty() { "已清除手动版本".into() } else { "手动版本已保存".into() };
        Ok(())
    }

    pub fn start_smart_scan(&mut self, files: Vec<PathBuf>, folder: Option<PathBuf>) {
        if self.smart_scan.is_some() { return; }
        self.smart_results.clear();
        self.smart_report = None;
        let (sender, receiver) = std::sync::mpsc::channel();
        match std::thread::Builder::new().name("smart-identification".into()).spawn(move || {
            let _ = sender.send(smart::scan(files, folder));
        }) {
            Ok(_) => self.smart_scan = Some(receiver),
            Err(error) => self.smart_results.push(error.to_string()),
        }
    }

    pub fn smart_categories(&self) -> Vec<String> {
        let mut result = Vec::new();
        for (i, cat) in self.config.get_categories().into_iter().enumerate() {
            result.push(cat.clone());
            for sub in self.config.get_subcategories((i+1) as i64) {
                result.push(format!("{}/{}", cat, sub));
            }
        }
        result
    }

    fn import_smart_bundle(&mut self, item: &smart::Candidate) -> Result<String, String> {
        if !item.path.is_dir() || !item.kind.is_directory() {
            return Err("该项目不是完整软件目录。".into());
        }
        let source = item.path.canonicalize().map_err(|e| format!("无法确认源目录：{}", e))?;
        let storage = self.storage_path.canonicalize().map_err(|e| format!("无法确认工具库：{}", e))?;
        if source.starts_with(&storage) {
            return Err("源目录已经位于工具库内，不能重复导入。".into());
        }
        let target_dir = self.current_scan_dir();
        std::fs::create_dir_all(&target_dir).map_err(|e| format!("无法创建分类目录：{}", e))?;
        let target = scanner::move_file_to_category(
            &item.path.to_string_lossy(),
            &target_dir,
            &DragAction::Copy,
            &self.config,
            &mut self.added_record,
        ).map_err(|e| format!("整目录复制失败：{}", e))?;

        let launcher = item.primary_launcher.as_ref()
            .and_then(|path| path.strip_prefix(&item.path).ok())
            .map(|relative| target.join(relative));
        if let Some(launcher) = launcher.filter(|path| path.is_file()) {
            let launcher_text = launcher.to_string_lossy().to_string();
            if item.use_name && !item.name.trim().is_empty() {
                self.config.set_tool_name(&launcher_text, &item.name);
            }
            let version = model::read_file_version(&launcher).unwrap_or_else(|| item.version.clone());
            let category = self.selected_category.clone().unwrap_or_default();
            self.added_record.record_added(
                &mut self.config, &launcher_text,
                launcher.file_stem().and_then(|s| s.to_str()).unwrap_or(&item.name),
                &category, "", &version,
            );
        }
        self.config.save().map_err(|e| format!("目录已复制，但保存软件信息失败：{}", e))?;
        self.request_duplicate_scan(false);
        self.refresh_tools();
        Ok(format!(
            "已整体复制目录「{}」，保留内部 {} 个文件及原有相对路径；目录内文件仍会参与全库重复检测。",
            target.file_name().and_then(|n| n.to_str()).unwrap_or("软件目录"),
            item.file_count
        ))
    }

    pub fn import_smart_selection(&mut self) {
        let selected = self.smart_report.as_ref()
            .map(|report| report.candidates.iter().filter(|item| item.selected).cloned().collect::<Vec<_>>())
            .unwrap_or_default();
        if selected.is_empty() {
            self.status_msg = "请先勾选需要整理的文件。".into();
            return;
        }

        let mut results = Vec::new();
        let previous = (self.selected_category.clone(), self.showing_all, self.drag_action);
        let mut valid_items = Vec::new();
        let mut categories_changed = false;

        // Create missing target categories only after the user confirms selected items.
        // Validate source paths first, so an out-of-scope item cannot create a category.
        for item in selected {
            if item.destination.trim().is_empty() {
                results.push(format!("未选择目标分类：{}", item.path.display()));
                continue;
            }
            let safe_path = item.path.canonicalize();
            let root = self.storage_path.canonicalize();
            if !matches!((&safe_path, &root), (Ok(path), Ok(root)) if !path.starts_with(root)) {
                results.push(format!("文件已在工具库中或路径无法核验，未整理：{}", item.path.display()));
                continue;
            }
            match self.config.ensure_category_path(&item.destination) {
                Ok(changed) => {
                    categories_changed |= changed;
                    valid_items.push(item);
                }
                Err(error) => results.push(format!("分类「{}」创建失败：{}", item.destination, error)),
            }
        }

        if categories_changed {
            if let Err(error) = self.config.save() {
                self.selected_category = previous.0;
                self.showing_all = previous.1;
                self.drag_action = previous.2;
                self.smart_results = vec![format!("自动创建分类后保存配置失败，已停止导入文件：{}", error)];
                self.status_msg = "分类配置保存失败，未执行智能整理。".into();
                return;
            }
        }

        let categories = self.smart_categories();
        self.drag_action = DragAction::Copy;
        let mut file_groups: std::collections::BTreeMap<String, Vec<(String, String)>> = std::collections::BTreeMap::new();
        for item in valid_items {
            if !categories.contains(&item.destination) {
                results.push(format!("未能建立有效目标分类：{}", item.path.display()));
                continue;
            }
            self.selected_category = Some(item.destination.clone());
            self.showing_all = false;
            if item.kind.is_directory() {
                match self.import_smart_bundle(&item) {
                    Ok(message) => results.push(format!("{}：{}", item.destination, message)),
                    Err(error) => results.push(format!("{}：{}", item.path.display(), error)),
                }
            } else {
                file_groups.entry(item.destination.clone()).or_default().push((
                    item.path.to_string_lossy().into_owned(),
                    if item.use_name { item.name.clone() } else { String::new() },
                ));
            }
        }
        for (category, entries) in file_groups {
            self.selected_category = Some(category.clone());
            self.showing_all = false;
            let files = entries.iter().map(|(path, _)| path.clone()).collect();
            let names = entries.into_iter().collect();
            self.import_tools_named(files, false, &names);
            results.push(format!("{}：{}", category, self.status_msg));
            results.extend(self.import_details.iter().cloned());
        }
        self.selected_category = previous.0;
        self.showing_all = previous.1;
        self.drag_action = previous.2;
        self.refresh_tools();
        self.smart_results = results;
        if let Some(report) = &mut self.smart_report {
            for item in &mut report.candidates { item.selected = false; }
        }
        self.status_msg = "智能分类整理完成；缺失分类已按确认的目标自动创建。".into();
    }

    pub fn duplicate_group(&self, path: &str) -> Option<&duplicates::DuplicateGroup> {
        let index = self.duplicate_groups_by_path.get(std::path::Path::new(path))?;
        self.duplicate_report.as_ref()?.groups.get(*index)
    }

    /// Invalidate old results immediately; coalesce requests while a worker is running.
    pub fn request_duplicate_scan(&mut self, force: bool) {
        self.duplicate_scan_pending = Some(force || self.duplicate_scan_pending.unwrap_or(false));
        self.duplicate_report = None;
        self.duplicate_groups_by_path.clear();
        self.duplicate_scan_error = None;
        if self.duplicate_only {
            self.duplicate_only = false;
            self.refresh_tools();
        }
    }

    pub fn open_file_properties(&mut self, path: PathBuf) {
        self.show_checksums = true;
        if self.checksum_path.as_ref() != Some(&path) {
            self.checksum_path = Some(path);
            self.checksum_result = None;
            self.checksum_expected.clear();
        }
    }

    pub fn start_checksum(&mut self) {
        if self.checksum_job.is_some() { return; }
        let Some(path) = self.checksum_path.clone() else { return; };
        self.checksum_result = None;
        let job_path = path.clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        match std::thread::Builder::new().name("file-checksum".into()).spawn(move || {
            let _ = sender.send(duplicates::checksums(&path).map_err(|e| e.to_string()));
        }) {
            Ok(_) => self.checksum_job = Some((job_path, receiver)),
            Err(error) => self.checksum_result = Some(Err(error.to_string())),
        }
    }

    fn start_duplicate_scan(&mut self, force: bool) {
        if self.duplicate_scan.is_some() { return; }
        let root = self.storage_path.clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        self.duplicate_report = None;
        self.duplicate_groups_by_path.clear();
        self.duplicate_scan_error = None;
        match std::thread::Builder::new().name("duplicate-scan".into()).spawn(move || {
            let _ = sender.send(duplicates::scan(&root, force));
        }) {
            Ok(_) => self.duplicate_scan = Some(receiver),
            Err(error) => self.duplicate_scan_error = Some(error.to_string()),
        }
    }

    /// Drag-and-drop always uses the safe default; only explicit import can allow duplicates.
    pub fn handle_drop(&mut self, files: Vec<String>) {
        self.import_tools(files, false);
    }

    pub fn import_tools(&mut self, files: Vec<String>, allow_duplicates: bool) {
        self.import_tools_named(files, allow_duplicates, &std::collections::HashMap::new());
    }

    fn import_tools_named(&mut self, files: Vec<String>, allow_duplicates: bool, names: &std::collections::HashMap<String,String>) {
        self.import_details.clear();
        if self.showing_all || self.selected_category.is_none() {
            self.status_msg = "请先选择一个分类，再导入文件".into();
            return;
        }
        let target_dir = self.current_scan_dir();
        if let Err(e) = std::fs::create_dir_all(&target_dir) {
            self.status_msg = format!("无法创建目标目录：{}", e);
            return;
        }
        let mut success = 0;
        let mut skipped = Vec::new();
        let mut failures = Vec::new();
        for file in &files {
            let path = std::path::Path::new(file);
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if !path.is_file() || !model::is_supported_ext(&format!(".{}", ext)) {
                failures.push(format!("不支持的文件：{}", file));
                continue;
            }
            if let (Ok(source), Ok(target)) = (path.canonicalize(), target_dir.canonicalize()) {
                if source.parent() == Some(target.as_path()) {
                    failures.push(format!("文件已在目标分类中：{}", file));
                    continue;
                }
            }
            if !allow_duplicates {
                match duplicates::find_existing(&self.storage_path, path) {
                    Ok(Some(existing)) => {
                        skipped.push(format!("重复文件，已跳过：{}；已存在：{}", file, existing.display()));
                        continue;
                    }
                    Ok(None) => {},
                    Err(error) => {
                        failures.push(format!("重复检测未完成，未导入 {}：{}", file, error));
                        continue;
                    }
                }
            }
            match scanner::move_file_to_category(
                file,
                &target_dir,
                &self.drag_action,
                &self.config,
                &mut self.added_record,
            ) {
                Ok(target_path) => {
                    let stored_path = target_path.to_string_lossy().to_string();
                    let stored_name = target_path.file_stem()
                        .and_then(|name| name.to_str())
                        .unwrap_or("未命名工具")
                        .to_string();
                    if let Some(name) = names.get(file).filter(|n| !n.trim().is_empty()) {
                        self.config.set_tool_name(&stored_path, name);
                    }
                    let stored_version = model::read_file_version(&target_path).unwrap_or_default();
                    let category = self.selected_category.clone().unwrap_or_default();
                    self.added_record.record_added(
                        &mut self.config,
                        &stored_path,
                        &stored_name,
                        &category,
                        "",
                        &stored_version,
                    );
                    success += 1;
                }
                Err(e) => failures.push(format!("{}：{}", file, e)),
            }
        }
        // Import failures can also leave a partially copied file. Refresh the snapshot.
        self.request_duplicate_scan(false);
        if success > 0 {
            if let Err(error) = self.config.save() {
                failures.push(format!("文件已导入，但添加时间和版本记录保存失败：{}", error));
            }
        }
        self.refresh_tools();
        self.status_msg = format!("导入成功 {} 个，重复跳过 {} 个，其他问题 {} 项", success, skipped.len(), failures.len());
        if let Some(detail) = skipped.first().or_else(|| failures.first()) {
            self.status_msg.push_str(&format!("。{}", detail));
        }
        self.import_details = skipped;
        self.import_details.extend(failures);
    }

    /// 保存配置
    pub fn save_config(&mut self) {
        let _ = self.config.save();
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let dropped: Vec<String> = ctx.input(|i| {
            i.raw.dropped_files.iter()
                .filter_map(|file| file.path.as_ref())
                .map(|path| path.to_string_lossy().to_string())
                .collect()
        });
        if !dropped.is_empty() {
            // A physical move should be confirmed through the explicit import dialog.
            if self.drag_action == DragAction::Move {
                self.status_msg = "移动导入请使用导入文件按钮，避免误移动拖入的文件。".into();
            } else {
                self.handle_drop(dropped);
            }
        }
        if let Some(receiver) = &self.duplicate_scan {
            match receiver.try_recv() {
                Ok(report) => {
                    self.duplicate_scan = None;
                    // Never publish a result from before a known import/delete/extraction.
                    if self.duplicate_scan_pending.is_none() {
                        self.duplicate_groups_by_path.clear();
                        for (index, group) in report.groups.iter().enumerate() {
                            for path in &group.paths {
                                self.duplicate_groups_by_path.insert(path.clone(), index);
                            }
                        }
                        self.duplicate_report = Some(report);
                    }
                },
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.duplicate_scan = None;
                    self.duplicate_scan_error = Some("检测线程异常结束，请刷新重试。".into());
                },
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(150));
                }
            }
        }
        if self.duplicate_scan.is_none() {
            if let Some(force) = self.duplicate_scan_pending.take() {
                self.start_duplicate_scan(force);
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
            }
        }
        if let Some((path, receiver)) = &self.checksum_job {
            match receiver.try_recv() {
                Ok(result) => {
                    if self.checksum_path.as_ref() == Some(path) {
                        self.checksum_result = Some(result);
                    }
                    self.checksum_job = None;
                },
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    if self.checksum_path.as_ref() == Some(path) {
                        self.checksum_result = Some(Err("校验线程异常结束，请重试。".into()));
                    }
                    self.checksum_job = None;
                },
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(150)),
            }
        }
        if let Some(receiver) = &self.smart_scan {
            match receiver.try_recv() {
                Ok(mut report) => {
                    for item in &mut report.candidates {
                        let suggestion = if item.suggestion.trim().is_empty() {
                            "待分类"
                        } else {
                            item.suggestion.as_str()
                        };
                        item.destination = suggestion.to_string();
                        // Confident recommendations are preselected. Unknown or conflicting
                        // files remain unchecked but have a safe fallback destination.
                        item.selected = suggestion != "待分类"
                            && !item.reason.contains("需人工确认")
                            && !item.reason.contains("缺少可靠用途线索");
                    }
                    self.smart_report = Some(report);
                    self.smart_scan = None;
                },
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.smart_scan = None;
                    self.smart_results.push("识别线程异常结束，请重新扫描。".into());
                },
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(150)),
            }
        }
        ui::main_panel(self, ctx);
        // A child dialog can queue a rescan after the polling step above.
        if self.duplicate_scan_pending.is_some() || self.checksum_job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
    }
}
