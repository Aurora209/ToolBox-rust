use crate::App;
use crate::model::{DisplayMode, DragAction, Tool};
use eframe::egui;

pub fn main_panel(app: &mut App, ctx: &egui::Context) {
    let dark = app.config.get_bool("General", "dark_theme", false);
    apply_theme(ctx, dark);
    let palette = theme_palette(dark);

    egui::TopBottomPanel::top("app_header")
        .frame(egui::Frame::default().fill(palette.header).inner_margin(egui::Margin::symmetric(18.0, 12.0)))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                icon_tile(ui, "grid", palette, 36.0);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("本地文件管理器").size(20.0).strong().color(palette.text));
                    ui.label(egui::RichText::new("LOCAL FILE MANAGER").size(9.0).color(palette.text_secondary));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(if dark { "切换浅色" } else { "切换深色" }).clicked() {
                        app.config.set("General", "dark_theme", if dark { "0" } else { "1" });
                        if let Err(e) = app.config.save() { app.status_msg = format!("主题保存失败：{}", e); }
                        ctx.request_repaint();
                    }
                    ui.separator();
                    ui.colored_label(
                        if app.auto_record { palette.success } else { palette.text_secondary },
                        if app.auto_record { "● 自动记录已开启" } else { "○ 自动记录已关闭" },
                    );
                });
            });
        });

    egui::TopBottomPanel::bottom("status_bar")
        .frame(egui::Frame::default().fill(palette.status).inner_margin(egui::Margin::symmetric(16.0, 8.0)))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("共 {} 个工具", app.current_tools.len())).strong().color(palette.text));
                ui.separator();
                ui.label(&app.status_msg);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(if app.auto_record { "自动记录：开启" } else { "自动记录：关闭" }).color(palette.text_secondary));
                    ui.separator();
                    ui.label(egui::RichText::new(format!("存储位置：{}", app.storage_path.display())).color(palette.text_secondary));
                });
            });
        });

    egui::SidePanel::left("navigation")
        .resizable(true)
        .default_width(218.0)
        .min_width(175.0)
        .max_width(320.0)
        .frame(egui::Frame::default().fill(palette.sidebar).inner_margin(egui::Margin::same(14.0)))
        .show(ctx, |ui| {
            ui.add_space(4.0);
            ui.label(egui::RichText::new("工具库").size(11.0).color(palette.text_secondary).strong());
            ui.add_space(6.0);
            nav_button(ui, "所有工具", "grid", app.showing_all, palette, || {
                app.showing_all = true;
                app.selected_category = None;
                app.refresh_tools();
            });

            ui.add_space(10.0);
            let categories = app.config.get_categories();
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("分类").size(11.0).color(palette.text_secondary).strong());
                if !categories.is_empty() {
                    let all_collapsed = categories.iter().all(|cat| app.config.get_bool("Sidebar", cat, false));
                    let action = if all_collapsed { "全部展开" } else { "全部折叠" };
                    if ui.small_button(action).clicked() {
                        let value = if all_collapsed { "0" } else { "1" };
                        for cat in &categories {
                            app.config.set("Sidebar", cat, value);
                        }
                        if let Err(error) = app.config.save() {
                            app.status_msg = format!("分类折叠状态保存失败：{}", error);
                        }
                    }
                }
            });
            ui.add_space(4.0);
            // Each section receives its own bounded viewport; all management entries remain reachable.
            let remaining = (ui.available_height() - 40.0).max(100.0);
            let management_height = (remaining * 0.50).min(8.0 * 38.0).max(45.0);
            let category_scroll_height = (remaining - management_height).max(45.0);
            egui::ScrollArea::vertical()
                .id_salt("sidebar_category_tree")
                .max_height(category_scroll_height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if categories.is_empty() {
                        ui.label(egui::RichText::new("暂无分类").color(palette.text_secondary).size(12.0));
                        if primary_button(ui, "＋ 添加分类", palette).clicked() {
                            app.show_category_settings = true;
                        }
                    } else {
                        for (i, cat) in categories.iter().enumerate() {
                            let mut collapsed = app.config.get_bool("Sidebar", cat, false);
                            let subs = app.config.get_subcategories((i + 1) as i64);
                            let selected = !app.showing_all && app.selected_category.as_deref() == Some(cat.as_str());
                            if nav_action(ui, cat, if !collapsed && !subs.is_empty() { "folder-open" } else { "folder" }, selected, palette)
                                .on_hover_text("点击查看本分类及全部子分类；再次点击展开或折叠")
                                .clicked() {
                                // First selection opens the parent; clicking the selected parent toggles it.
                                if !subs.is_empty() {
                                    collapsed = if selected { !collapsed } else { false };
                                    app.config.set("Sidebar", cat, if collapsed { "1" } else { "0" });
                                    if let Err(error) = app.config.save() {
                                        app.status_msg = format!("分类折叠状态保存失败：{}", error);
                                    }
                                }
                                app.showing_all = false;
                                app.selected_category = Some(cat.clone());
                                app.refresh_tools();
                            }

                            if !collapsed {
                                for sub in subs {
                                    let full = format!("{}/{}", cat, sub);
                                    let selected = app.selected_category.as_deref() == Some(full.as_str())
                                        && !app.showing_all;
                                    nav_sub_button(ui, &sub, selected, palette, || {
                                        app.showing_all = false;
                                        app.selected_category = Some(full.clone());
                                        app.refresh_tools();
                                    });
                                }
                            }
                        }
                        if nav_action(ui, "添加分类", "folder", false, palette).clicked() {
                            app.show_category_settings = true;
                        }
                    }
                });

            ui.add_space(4.0);
            ui.separator();
            ui.label(egui::RichText::new("管理").size(11.0).color(palette.text_secondary).strong());
            egui::ScrollArea::vertical().id_salt("sidebar_management_v2")
                .max_height(ui.available_height().max(1.0)).auto_shrink([false, false]).show(ui, |ui| {
            if nav_action(ui, "分类设置", "folder", false, palette).clicked() { app.show_category_settings = true; }
            if nav_action(ui, "工具记录", "clock", false, palette).clicked() { app.show_tools_record = true; }
            if nav_action(ui, "文件指纹与重复检测", "shield", app.show_duplicate_manager, palette).clicked() {
                app.show_duplicate_manager = true;
                if app.duplicate_report.is_none() && app.duplicate_scan.is_none() && app.duplicate_scan_pending.is_none() {
                    app.request_duplicate_scan(false);
                }
            }
            if nav_action(ui, "单文件完整性校验", "shield", false, palette).clicked() {
                if let Some(path) = rfd::FileDialog::new().set_title("选择需要计算指纹的文件").pick_file() {
                    app.open_file_properties(path);
                }
            }
            if nav_action(ui, "压缩包管理", "archive", false, palette).clicked() { app.show_archive_manager = true; }
            if nav_action(ui, "智能分类整理", "folder", false, palette).clicked() { app.show_smart = true; }
            if nav_action(ui, "自动记录设置", "sliders", false, palette).clicked() { app.show_auto_record_settings = true; }
            if nav_action(ui, "使用帮助", "help", false, palette).clicked() { app.show_welcome = true; }
            });
        });

    egui::CentralPanel::default()
        .frame(egui::Frame::default().fill(palette.content).inner_margin(egui::Margin::same(18.0)))
        .show(ctx, |ui| {
            let category_title = if app.showing_all { "所有工具" } else { app.current_category_name.as_str() };
            let heading = format!("{}（{}）", category_title, app.current_tools.len());
            if ui.available_width() < 820.0 || !app.selected_tool_paths.is_empty() {
                tool_view_heading(ui, &heading, palette);
                import_actions(ui, app, palette);
            } else {
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(egui::vec2(ui.available_width() * 0.55, 42.0),
                        egui::Layout::top_down(egui::Align::Min), |ui| tool_view_heading(ui, &heading, palette));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| import_actions(ui, app, palette));
                });
            }
            ui.add_space(8.0);

            ui.horizontal_wrapped(|ui| {
                ui.label("搜索");
                let response = ui.add_sized(
                    [250.0, 34.0],
                    egui::TextEdit::singleline(&mut app.search_query)
                        .text_color(palette.text)
                        .margin(egui::Margin::symmetric(10.0, 7.0))
                        .hint_text(egui::RichText::new("名称、备注或文件路径").color(palette.text_secondary)),
                );
                if response.changed() { app.refresh_tools(); }
                if ui.button("清空").clicked() {
                    app.search_query.clear();
                    app.refresh_tools();
                }
                ui.separator();
                ui.label("类型");
                egui::ComboBox::from_id_salt("type_filter")
                    .selected_text(&app.type_filter)
                    .show_ui(ui, |ui| {
                        for v in ["全部", "绿色软件目录", "可执行文件", "脚本文件", "注册表", "快捷方式", "压缩包", "文档", "其他"] {
                            if ui.selectable_value(&mut app.type_filter, v.to_string(), v).changed() {
                                app.refresh_tools();
                            }
                        }
                    });
            });
            ui.add_space(4.0);
            library_integrity_bar(ui, app, ctx, palette);
            ui.add_space(8.0);

            let icon_size_id = egui::Id::new("tool_icon_size_v1");
            let mut icon_size = ctx.data(|d| d.get_temp::<f32>(icon_size_id)).unwrap_or(56.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("显示模式").color(palette.text_secondary));
                ui.radio_value(&mut app.display_mode, DisplayMode::Grid, "图标模式");
                ui.radio_value(&mut app.display_mode, DisplayMode::List, "列表模式");
                if app.display_mode == DisplayMode::Grid {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new("图标大小").color(palette.text_secondary));
                        ui.add(egui::Slider::new(&mut icon_size, 40.0..=96.0).show_value(false).step_by(4.0));
                    });
                }
            });
            ctx.data_mut(|d| d.insert_temp(icon_size_id, icon_size));
            ui.add_space(6.0);

            // Summary cards are shown in icon mode. Python-style list mode uses
            // the full content height for the seven-column details table.
            if app.display_mode == DisplayMode::Grid {
                let archives = app.current_tools.iter().filter(|t| t.type_category == "压缩包").count();
                let shortcuts = app.current_tools.iter().filter(|t| t.ext.eq_ignore_ascii_case(".lnk")).count();
                let records: u64 = app.tools_record.records.values().map(|r| u64::from(r.usage_count)).sum();
                ui.columns(4, |cols| {
                    metric_card(&mut cols[0], "当前工具", &app.current_tools.len().to_string(), "当前筛选结果", "grid", palette);
                    metric_card(&mut cols[1], "启动次数", &records.to_string(), "全部累计启动次数", "clock", palette);
                    metric_card(&mut cols[2], "快捷方式", &shortcuts.to_string(), "当前筛选结果", "link", palette);
                    metric_card(&mut cols[3], "压缩包", &archives.to_string(), "当前筛选结果", "archive", palette);
                });
                ui.add_space(8.0);
            }

            if app.current_tools.is_empty() {
                egui::Frame::group(ui.style())
                    .fill(palette.card)
                    .rounding(egui::Rounding::same(12.0))
                    .stroke(egui::Stroke::new(1.0, palette.border))
                    .inner_margin(egui::Margin::same(22.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.set_min_height(150.0);
                        ui.vertical_centered(|ui| {
                            ui.add_space(20.0);
                            icon_tile(ui, "folder", palette, 64.0);
                            ui.add_space(4.0);
                            let filtering = !app.search_query.is_empty() || app.type_filter != "全部" || app.duplicate_only;
                            let no_categories = app.config.get_categories().is_empty();
                            let (title, description, action) = if filtering {
                                ("没有匹配的工具", "尝试其他关键词，或清除当前筛选条件。", "清除筛选")
                            } else if no_categories {
                                ("建立你的工具库", "先创建一个分类，再添加常用软件或拖入文件。", "创建分类")
                            } else if app.showing_all {
                                ("这里还没有工具", "选择目标分类，再添加你的常用软件。", "导入工具")
                            } else {
                                ("这个分类还没有工具", "点击导入，或将文件拖入当前分类。", "导入工具")
                            };
                            ui.label(egui::RichText::new(title).size(20.0).strong().color(palette.text));
                            ui.label(egui::RichText::new(description).color(palette.text_secondary));
                            ui.add_space(6.0);
                            if primary_button(ui, action, palette).clicked() {
                                if filtering {
                                    app.search_query.clear();
                                    app.type_filter = "全部".into();
                                    app.duplicate_only = false;
                                    app.refresh_tools();
                                } else if no_categories {
                                    app.show_category_settings = true;
                                } else {
                                    app.show_import_files = true;
                                }
                            }
                            ui.add_space(12.0);
                        });
                    });
            } else {
                let scroll_id = egui::Id::new(("tool_view_v2", app.selected_category.as_deref(), app.display_mode == DisplayMode::Grid));
                egui::ScrollArea::vertical().id_salt(scroll_id).auto_shrink([false, false]).show(ui, |ui| {
                    match app.display_mode {
                        DisplayMode::Grid => grid_view(ui, app, ctx, palette, icon_size),
                        DisplayMode::List => list_view(ui, app, ctx, palette),
                    }
                });
            }
        });

    if app.show_welcome { welcome_dialog(ctx, app); }
    if app.show_category_settings { category_settings_dialog(ctx, app, palette); }
    if app.show_tools_record { tools_record_dialog(ctx, app); }
    if app.show_archive_manager { archive_manager_dialog(ctx, app); }
    if app.show_duplicate_manager { duplicate_manager_dialog(ctx, app, palette); }
    if app.show_checksums { file_properties_dialog(ctx, app, palette); }
    if app.show_smart { smart_dialog(ctx, app, palette); }
    if app.show_auto_record_settings { auto_record_dialog(ctx, app); }
    if app.show_import_files { import_files_dialog(ctx, app, palette); }
    if let Some(idx) = app.edit_name_tool { edit_name_dialog(ctx, app, idx); }
    if let Some(idx) = app.edit_note_tool { edit_note_dialog(ctx, app, idx); }
    if let Some(idx) = app.edit_version_tool { edit_version_dialog(ctx, app, idx); }
    if !app.pending_delete_tools.is_empty() { delete_confirmation_dialog(ctx, app); }
}

fn tool_view_heading(ui: &mut egui::Ui, title: &str, p: ThemePalette) {
    ui.add(egui::Label::new(egui::RichText::new(title).size(22.0).strong().color(p.text)).truncate()).on_hover_text(title);
    ui.label(egui::RichText::new("管理你的软件收藏，快速启动并整理常用工具").size(12.0).color(p.text_secondary));
}

fn import_actions(ui: &mut egui::Ui, app: &mut App, p: ThemePalette) {
    ui.horizontal_wrapped(|ui| {
        if primary_button(ui, "＋ 导入文件", p).clicked() { app.show_import_files = true; }
        ui.selectable_value(&mut app.drag_action, DragAction::Copy, "复制导入");
        ui.selectable_value(&mut app.drag_action, DragAction::Move, "移动导入");
        if !app.selected_tool_paths.is_empty() {
            ui.label(format!("已选 {}", app.selected_tool_paths.len()));
            if ui.button("取消选择").clicked() { app.selected_tool_paths.clear(); }
            if ui.button("删除选中").clicked() {
                app.pending_delete_tools = app.current_tools.iter()
                    .filter(|tool| app.selected_tool_paths.contains(&tool.path)).cloned().collect();
            }
        }
    });
}

#[derive(Clone, Copy)]
struct ThemePalette {
    header: egui::Color32,
    status: egui::Color32,
    sidebar: egui::Color32,
    content: egui::Color32,
    card: egui::Color32,
    border: egui::Color32,
    accent: egui::Color32,
    text_secondary: egui::Color32,
    text: egui::Color32,
    tint: egui::Color32,
    input: egui::Color32,
    hover: egui::Color32,
    success: egui::Color32,
    icon: egui::Color32,
}

fn theme_palette(dark: bool) -> ThemePalette {
    if dark {
        ThemePalette {
            header: egui::Color32::from_rgb(18, 25, 39),
            status: egui::Color32::from_rgb(18, 25, 39),
            sidebar: egui::Color32::from_rgb(20, 28, 43),
            content: egui::Color32::from_rgb(13, 20, 34),
            card: egui::Color32::from_rgb(22, 31, 48),
            border: egui::Color32::from_rgb(52, 66, 87),
            accent: egui::Color32::from_rgb(23, 105, 194),
            text_secondary: egui::Color32::from_rgb(166, 182, 203),
            text: egui::Color32::from_rgb(238, 243, 250),
            tint: egui::Color32::from_rgb(31, 60, 93),
            input: egui::Color32::from_rgb(25, 36, 54),
            hover: egui::Color32::from_rgb(41, 54, 75),
            success: egui::Color32::from_rgb(88, 211, 159),
            icon: egui::Color32::from_rgb(123, 190, 255),
        }
    } else {
        ThemePalette {
            header: egui::Color32::from_rgb(255, 255, 255),
            status: egui::Color32::from_rgb(255, 255, 255),
            sidebar: egui::Color32::from_rgb(248, 250, 253),
            content: egui::Color32::from_rgb(243, 247, 252),
            card: egui::Color32::from_rgb(255, 255, 255),
            border: egui::Color32::from_rgb(207, 217, 229),
            accent: egui::Color32::from_rgb(20, 99, 190),
            text_secondary: egui::Color32::from_rgb(82, 98, 119),
            text: egui::Color32::from_rgb(27, 39, 56),
            tint: egui::Color32::from_rgb(221, 235, 251),
            input: egui::Color32::WHITE,
            hover: egui::Color32::from_rgb(232, 239, 248),
            success: egui::Color32::from_rgb(17, 116, 79),
            icon: egui::Color32::from_rgb(20, 99, 190),
        }
    }
}

fn apply_theme(ctx: &egui::Context, dark: bool) {
    let p = theme_palette(dark);
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(9.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.interact_size.y = 32.0;
    style.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
    style.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(13.0));
    style.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(20.0));
    style.visuals = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let v = &mut style.visuals;
    // Strong text uses active.fg_stroke in egui 0.29. Never set it to white in light mode.
    v.override_text_color = None;
    v.window_fill = p.card;
    v.panel_fill = p.content;
    v.extreme_bg_color = p.input;
    v.faint_bg_color = p.hover;
    v.code_bg_color = p.input;
    v.hyperlink_color = p.icon;
    v.selection.bg_fill = p.tint;
    v.selection.stroke = egui::Stroke::new(1.0, p.icon);
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, p.text);
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, p.border);
    v.widgets.noninteractive.bg_fill = p.card;
    v.widgets.noninteractive.weak_bg_fill = p.card;
    v.widgets.noninteractive.rounding = egui::Rounding::same(10.0);
    for (widget, fill, stroke) in [
        (&mut v.widgets.inactive, p.card, p.border),
        (&mut v.widgets.hovered, p.hover, p.icon),
        (&mut v.widgets.active, p.tint, p.icon),
        (&mut v.widgets.open, p.hover, p.border),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = egui::Stroke::new(1.0, stroke);
        widget.fg_stroke = egui::Stroke::new(1.0, p.text);
        widget.rounding = egui::Rounding::same(8.0);
        widget.expansion = 0.0;
    }
    ctx.set_style(style);
}

fn primary_button(ui: &mut egui::Ui, label: &str, palette: ThemePalette) -> egui::Response {
    ui.add(egui::Button::new(egui::RichText::new(label).color(egui::Color32::WHITE))
        .fill(palette.accent)
        .stroke(egui::Stroke::NONE)
        .rounding(egui::Rounding::same(8.0)))
}

fn nav_row(ui: &mut egui::Ui, label: &str, icon: &str, selected: bool, indent: f32, p: ThemePalette) -> egui::Response {
    let width = ui.available_width().max(1.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 30.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let color = if selected { p.icon } else { p.text };
        let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
        let background = egui::Rect::from_min_max(rect.min + egui::vec2(indent, 0.0), rect.max);
        if selected || response.hovered() {
            painter.rect_filled(background, 6.0, if selected { p.tint } else { p.hover });
        }
        if selected {
            painter.rect_filled(egui::Rect::from_center_size(
                egui::pos2(background.left() + 2.0, rect.center().y), egui::vec2(3.0, 17.0)), 1.5, p.icon);
        }
        if indent > 0.0 {
            let x = rect.left() + 12.0;
            painter.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.center().y)], egui::Stroke::new(1.0, p.border));
            painter.line_segment([egui::pos2(x, rect.center().y), egui::pos2(rect.left() + indent + 4.0, rect.center().y)], egui::Stroke::new(1.0, p.border));
        }
        draw_icon(&painter, egui::pos2(background.left() + 17.0, rect.center().y), 15.0, icon, color);
        painter.text(egui::pos2(background.left() + 31.0, rect.center().y),
            egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(13.0), color);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(label)
}

fn nav_action(ui: &mut egui::Ui, label: &str, icon: &str, selected: bool, p: ThemePalette) -> egui::Response {
    nav_row(ui, label, icon, selected, 0.0, p)
}

fn nav_sub_button(ui: &mut egui::Ui, label: &str, selected: bool, p: ThemePalette, on_click: impl FnOnce()) {
    if nav_row(ui, label, "folder", selected, 20.0, p).clicked() { on_click(); }
}

fn nav_button(ui: &mut egui::Ui, label: &str, icon: &str, selected: bool, p: ThemePalette, on_click: impl FnOnce()) {
    if nav_action(ui, label, icon, selected, p).clicked() { on_click(); }
}

// Native vector icons: no emoji font or external assets required.
fn draw_icon(painter: &egui::Painter, center: egui::Pos2, size: f32, icon: &str, color: egui::Color32) {
    let at = |x: f32, y: f32| center + egui::vec2(x * size, y * size);
    let stroke = egui::Stroke::new((size / 10.0).max(1.3), color);
    let line = |x1, y1, x2, y2| { painter.line_segment([at(x1,y1), at(x2,y2)], stroke); };
    let rect = |x1, y1, x2, y2| { painter.rect_stroke(egui::Rect::from_min_max(at(x1,y1),at(x2,y2)), 2.0, stroke); };
    match icon {
        "grid" => {
            for x in [-0.43, 0.06] { for y in [-0.43, 0.06] { rect(x, y, x+0.36, y+0.36); } }
        }
        "folder" => {
            painter.add(egui::Shape::line(vec![at(-0.46,0.34),at(-0.46,-0.34),at(-0.08,-0.34),at(0.03,-0.19),at(0.46,-0.19),at(0.46,0.34),at(-0.46,0.34)],stroke));
        }
        "folder-open" => {
            painter.add(egui::Shape::line(vec![at(-0.46,0.34),at(-0.46,-0.34),at(-0.08,-0.34),at(0.03,-0.19),at(0.38,-0.19),at(0.38,-0.07)],stroke));
            painter.add(egui::Shape::line(vec![at(-0.46,0.34),at(-0.26,-0.07),at(0.48,-0.07),at(0.30,0.34),at(-0.46,0.34)],stroke));
        }
        "shield" => {
            painter.add(egui::Shape::line(vec![at(0.0,-0.45),at(0.40,-0.27),at(0.34,0.15),at(0.0,0.45),at(-0.34,0.15),at(-0.40,-0.27),at(0.0,-0.45)],stroke));
            line(-0.18,0.0,-0.04,0.14); line(-0.04,0.14,0.20,-0.15);
        }
        "clock" => {
            painter.circle_stroke(center, size*0.44, stroke);
            line(0.0,-0.26,0.0,0.03); line(0.0,0.03,0.23,0.17);
        }
        "archive" => {
            rect(-0.44,-0.19,0.44,0.40); rect(-0.49,-0.40,0.49,-0.19); line(-0.13,0.02,0.13,0.02);
        }
        "link" => {
            rect(-0.47,-0.27,-0.03,0.27); rect(0.03,-0.27,0.47,0.27); line(-0.15,0.0,0.15,0.0);
        }
        "sliders" => {
            for (y,x) in [(-0.31,-0.15),(0.0,0.19),(0.31,-0.02)] {
                line(-0.43,y,0.43,y); painter.circle_filled(at(x,y),size*0.12,color);
            }
        }
        _ => {
            painter.circle_stroke(center,size*0.45,stroke);
            painter.text(center,egui::Align2::CENTER_CENTER,"?",egui::FontId::proportional(size*0.74),color);
        }
    }
}

fn icon_tile(ui: &mut egui::Ui, icon: &str, p: ThemePalette, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size,size),egui::Sense::hover());
    ui.painter().rect_filled(rect, egui::Rounding::same(size*0.25),p.tint);
    draw_icon(ui.painter(),rect.center(),size*0.48,icon,p.icon);
}

fn paint_tool_icon(ui: &egui::Ui, ctx: &egui::Context, tool: &Tool, p: ThemePalette, rect: egui::Rect) {
    if !ui.is_rect_visible(rect) { return; }
    let size = rect.width().min(rect.height());
    if let Some(texture) = crate::icons::texture(ctx, std::path::Path::new(&tool.path)) {
        // Native artwork doesn't need a colored square behind it.
        ui.painter().image(texture.id(), rect.shrink(size * 0.05),
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
    } else {
        let fallback = if tool.type_category == "绿色软件目录" || tool.type_category == "文档" { "folder" }
            else if tool.type_category == "压缩包" { "archive" }
            else if tool.type_category == "快捷方式" { "link" } else { "grid" };
        ui.painter().rect_filled(rect, egui::Rounding::same(size * 0.22), p.tint);
        draw_icon(ui.painter(), rect.center(), size * 0.48, fallback, p.icon);
    }
}

fn tool_icon_tile(ui: &mut egui::Ui, ctx: &egui::Context, tool: &Tool, p: ThemePalette, size: f32) -> egui::Response {
    // In list mode the row owns clicks, double-clicks and context menus.
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    paint_tool_icon(ui, ctx, tool, p, rect);
    response
}

fn metric_card(ui: &mut egui::Ui, title: &str, value: &str, hint: &str, icon: &str, p: ThemePalette) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width().max(1.0), 76.0), egui::Sense::hover());
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
    painter.rect_filled(rect, 9.0, p.card);
    painter.rect_stroke(rect.shrink(0.5), 9.0, egui::Stroke::new(1.0, p.border));
    let icon_center = rect.left_top() + egui::vec2(20.0, 17.0);
    painter.rect_filled(egui::Rect::from_center_size(icon_center, egui::vec2(20.0, 20.0)), 5.0, p.tint);
    draw_icon(&painter, icon_center, 12.0, icon, p.icon);
    painter.text(rect.left_top()+egui::vec2(35.0,17.0), egui::Align2::LEFT_CENTER, title, egui::FontId::proportional(12.0), p.text_secondary);
    painter.text(rect.left_top()+egui::vec2(10.0,41.0), egui::Align2::LEFT_CENTER, value, egui::FontId::proportional(23.0), p.text);
    painter.text(rect.left_top()+egui::vec2(10.0,64.0), egui::Align2::LEFT_CENTER, hint, egui::FontId::proportional(11.0), p.text_secondary);
    response.on_hover_text(format!("{}：{} · {}", title, value, hint));
}

/// Compute widths using the complete outer card, not its interior.
fn grid_geometry(available: f32, requested_icon: f32, gap: f32) -> (usize, f32, f32) {
    let available = available.max(1.0);
    let min_width = (requested_icon + 50.0).max(116.0);
    let cols = (((available + gap) / (min_width + gap)).floor() as usize).max(1);
    let width = ((available - gap * (cols.saturating_sub(1) as f32)) / cols as f32).max(1.0);
    (cols, width, requested_icon.min((width - 20.0).max(1.0)))
}

fn grid_view(ui: &mut egui::Ui, app: &mut App, ctx: &egui::Context, palette: ThemePalette, icon_size: f32) {
    let gap = 8.0;
    let (cols, width, size) = grid_geometry(ui.available_width(), icon_size, gap);
    // A running archive may refresh the view: stop at that operation and render the new list next frame.
    let count = app.current_tools.len();
    let mut stop = false;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
        for first in (0..count).step_by(cols) {
            ui.horizontal_top(|ui| {
                for i in first..(first + cols).min(count) {
                    let Some(tool) = app.current_tools.get(i).cloned() else { stop = true; break; };
                    let ran = ui.push_id(&tool.path, |ui| {
                        tool_card(ui, app, ctx, &tool, i, palette, size, width)
                    }).inner;
                    if ran { stop = true; break; }
                }
            });
            if stop { ctx.request_repaint(); break; }
        }
    });
}

fn tool_card(
    ui: &mut egui::Ui, app: &mut App, ctx: &egui::Context, tool: &Tool, idx: usize,
    p: ThemePalette, icon_size: f32, width: f32,
) -> bool {
    let height = icon_size + 76.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    if !ui.is_rect_visible(rect) { return false; }
    let mut selected = app.selected_tool_paths.contains(&tool.path);
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
    painter.rect_filled(rect, 9.0, if selected { p.tint } else if response.hovered() { p.hover } else { p.card });
    painter.rect_stroke(rect.shrink(0.5), 9.0, egui::Stroke::new(1.0, if selected { p.icon } else { p.border }));

    // The checkbox is an independent target. The rest of the card is the normal tool target.
    let check_rect = egui::Rect::from_min_size(rect.min + egui::vec2(8.0, 5.0), egui::vec2(24.0, 22.0));
    let mut check_ui = ui.new_child(egui::UiBuilder::new().id_salt("card_select")
        .max_rect(check_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    check_ui.set_clip_rect(ui.clip_rect().intersect(check_rect));
    let check = check_ui.checkbox(&mut selected, "");
    if check.changed() {
        if selected { app.selected_tool_paths.insert(tool.path.clone()); }
        else { app.selected_tool_paths.remove(&tool.path); }
    }

    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.center().x, rect.top() + 25.0 + icon_size * 0.5), egui::vec2(icon_size, icon_size));
    paint_tool_icon(ui, ctx, tool, p, icon_rect);
    let label_rect = egui::Rect::from_min_max(egui::pos2(rect.left()+6.0, icon_rect.bottom()+4.0),
        egui::pos2(rect.right()-6.0, icon_rect.bottom()+24.0));
    let mut name_ui = ui.new_child(egui::UiBuilder::new().id_salt("card_name")
        .max_rect(label_rect).layout(egui::Layout::top_down(egui::Align::Center)));
    name_ui.set_clip_rect(ui.clip_rect().intersect(label_rect));
    name_ui.add_sized(label_rect.size(), egui::Label::new(egui::RichText::new(&tool.name).strong().color(p.text))
        .halign(egui::Align::Center).truncate()).on_hover_text(&tool.name);
    painter.text(egui::pos2(rect.center().x, icon_rect.bottom()+33.0), egui::Align2::CENTER_CENTER,
        &tool.type_category, egui::FontId::proportional(11.0), p.text_secondary);
    if let Some(group) = app.duplicate_group(&tool.path) {
        painter.text(egui::pos2(rect.center().x, icon_rect.bottom()+45.0), egui::Align2::CENTER_CENTER,
            format!("重复 · {} 份", group.paths.len()), egui::FontId::proportional(10.0), ui.visuals().warn_fg_color);
    }
    let over_checkbox = ctx.input(|input| input.pointer.interact_pos().map(|pos| check_rect.contains(pos)).unwrap_or(false));
    let mut run = response.double_clicked() && !over_checkbox;
    if response.clicked() && !over_checkbox && !run {
        if ctx.input(|input| input.modifiers.ctrl) {
            if !app.selected_tool_paths.insert(tool.path.clone()) { app.selected_tool_paths.remove(&tool.path); }
        } else {
            app.selected_tool_paths.clear();
            app.selected_tool_paths.insert(tool.path.clone());
        }
    }
    response.on_hover_text(&tool.name).context_menu(|menu| {
        if menu.button(if tool.type_category == "压缩包" { "解压到所在目录" } else { "运行" }).clicked() { run = true; menu.close_menu(); }
        if menu.button("复制完整路径").clicked() { app.copy_path(tool, ctx); menu.close_menu(); }
        if menu.button("文件属性").clicked() { app.open_file_properties(std::path::PathBuf::from(&tool.path)); menu.close_menu(); }
        if menu.button("打开所在位置").clicked() {
            let target = tool.bundle_root.as_deref().map(std::path::Path::new)
                .unwrap_or_else(|| std::path::Path::new(&tool.path).parent().unwrap_or(std::path::Path::new(".")));
            let _ = open::that(target);
            menu.close_menu();
        }
        menu.separator();
        if menu.button("修改名称").clicked() { app.edit_name_tool = Some(idx); app.edit_name_value = tool.name.clone(); menu.close_menu(); }
        if tool.version_source != crate::model::VersionSource::Embedded && menu.button("编辑版本号").clicked() { app.begin_version_edit(idx, tool); menu.close_menu(); }
        if menu.button("编辑备注").clicked() { app.edit_note_tool = Some(idx); app.edit_note_value = tool.note.clone(); menu.close_menu(); }
        if menu.button("删除文件…").clicked() { app.pending_delete_tools = vec![tool.clone()]; menu.close_menu(); }
    });
    if run { app.run_tool(tool); }
    run
}

// Resizable, full-width table based on the former Python application's column layout.
// The serial-number cell also hosts the bulk-selection checkbox.
// Python-style details table: serial, name, category, version, added time, type, note.
const LIST_MIN_WIDTHS: [f32; 7] = [58.0, 140.0, 100.0, 82.0, 118.0, 92.0, 140.0];

fn default_list_widths(available: f32) -> [f32; 7] {
    // Proportions follow the former Python table; the final note column absorbs spare space.
    let ratios = [0.06, 0.22, 0.145, 0.105, 0.145, 0.10, 0.225];
    let mut widths = [0.0; 7];
    for i in 0..6 {
        widths[i] = (available * ratios[i]).max(LIST_MIN_WIDTHS[i]);
    }
    let fixed: f32 = widths[..6].iter().sum();
    widths[6] = (available - fixed).max(LIST_MIN_WIDTHS[6]);
    widths
}

fn list_cell(
    ui: &mut egui::Ui,
    row: egui::Rect,
    x: f32,
    width: f32,
    id: impl std::hash::Hash,
    content: impl FnOnce(&mut egui::Ui),
) {
    let rect = egui::Rect::from_min_size(
        egui::pos2(x + 5.0, row.top() + 1.0),
        egui::vec2((width - 10.0).max(1.0), (row.height() - 2.0).max(1.0)),
    );
    let clip = ui.clip_rect().intersect(rect);
    let mut cell = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id)
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    cell.set_clip_rect(clip);
    content(&mut cell);
}

fn table_cell_text(
    ui: &mut egui::Ui,
    text: &str,
    color: egui::Color32,
    align: egui::Align,
) -> egui::Response {
    let width = ui.available_width();
    ui.add_sized(
        [width, 30.0],
        egui::Label::new(egui::RichText::new(text).color(color))
            .halign(align)
            .truncate(),
    )
}

fn list_view(ui: &mut egui::Ui, app: &mut App, ctx: &egui::Context, palette: ThemePalette) {
    let id = egui::Id::new("tool_list_column_widths_python_style_v3");
    let available = ui.available_width();
    let mut widths = ctx
        .data(|d| d.get_temp::<[f32; 7]>(id))
        .unwrap_or_else(|| default_list_widths(available));

    // Keep the table full width. The final note column expands/contracts with the window.
    let fixed_width: f32 = widths[..6].iter().sum();
    widths[6] = (available - fixed_width).max(LIST_MIN_WIDTHS[6]);

    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("列表模式 · 单击选择，Ctrl+单击多选，双击运行，右键打开菜单")
                .size(11.0)
                .color(palette.text_secondary),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("重置列宽").clicked() {
                widths = default_list_widths(available);
            }
        });
    });

    egui::ScrollArea::horizontal()
        .id_salt("tool_list_horizontal_python_style_v3")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let total: f32 = widths.iter().sum();
            ui.set_min_width(total.max(available));

            // Header row.
            let (header, _) =
                ui.allocate_exact_size(egui::vec2(total, 36.0), egui::Sense::hover());
            ui.painter().rect_filled(header, 0.0, palette.card);
            ui.painter().rect_stroke(
                header,
                0.0,
                egui::Stroke::new(1.0, palette.border),
            );

            let headers = ["序号", "名称", "分类", "版本", "添加时间", "类型", "备注"];
            let mut x = header.left();
            let mut updated = widths;

            for (col, title) in headers.iter().enumerate() {
                list_cell(
                    ui,
                    header,
                    x,
                    widths[col],
                    ("python_table_header_v3", col),
                    |cell| {
                        table_cell_text(cell, title, palette.text, egui::Align::Center);
                    },
                );
                x += widths[col];

                if col < widths.len() - 1 {
                    let handle = egui::Rect::from_center_size(
                        egui::pos2(x - 3.0, header.center().y),
                        egui::vec2(9.0, header.height()),
                    );
                    let response = ui
                        .interact(handle, id.with(col), egui::Sense::drag())
                        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                    let color = if response.hovered() || response.dragged() {
                        palette.icon
                    } else {
                        palette.border
                    };
                    ui.painter().line_segment(
                        [
                            egui::pos2(x - 3.0, header.top() + 5.0),
                            egui::pos2(x - 3.0, header.bottom() - 5.0),
                        ],
                        egui::Stroke::new(1.5, color),
                    );
                    if response.dragged() {
                        updated[col] = (widths[col] + response.drag_delta().x)
                            .clamp(LIST_MIN_WIDTHS[col], 1600.0);
                        ctx.request_repaint();
                    }
                }
            }

            // Data rows: click selects and paints the same blue selection row as the Python UI.
            for i in 0..app.current_tools.len() {
                let Some(tool) = app.current_tools.get(i).cloned() else { break; };
                let (row, _) =
                    ui.allocate_exact_size(egui::vec2(total, 34.0), egui::Sense::hover());
                let row_response = ui.interact(
                    row,
                    id.with(("python_table_row_v3", tool.path.as_str())),
                    egui::Sense::click(),
                );

                if row_response.clicked() {
                    let ctrl = ctx.input(|input| input.modifiers.ctrl);
                    if ctrl {
                        if !app.selected_tool_paths.insert(tool.path.clone()) {
                            app.selected_tool_paths.remove(&tool.path);
                        }
                    } else {
                        app.selected_tool_paths.clear();
                        app.selected_tool_paths.insert(tool.path.clone());
                    }
                }

                let selected = app.selected_tool_paths.contains(&tool.path);
                let fill = if selected {
                    palette.accent
                } else if row_response.hovered() {
                    palette.hover
                } else {
                    palette.card
                };
                let primary_text = if selected {
                    egui::Color32::WHITE
                } else {
                    palette.text
                };
                let secondary_text = if selected {
                    egui::Color32::from_rgb(235, 244, 255)
                } else {
                    palette.text_secondary
                };

                ui.painter().rect_filled(row, 0.0, fill);
                ui.painter().line_segment(
                    [row.left_bottom(), row.right_bottom()],
                    egui::Stroke::new(1.0, palette.border),
                );

                let mut x = row.left();
                for col in 0..widths.len() {
                    list_cell(
                        ui,
                        row,
                        x,
                        widths[col],
                        (&tool.path, "python_table_cell_v3", col),
                        |cell| match col {
                            0 => {
                                table_cell_text(
                                    cell,
                                    &(i + 1).to_string(),
                                    secondary_text,
                                    egui::Align::Center,
                                );
                            }
                            1 => {
                                let label = if app.duplicate_group(&tool.path).is_some() {
                                    format!("[重复] {}", tool.name)
                                } else {
                                    tool.name.clone()
                                };
                                cell.horizontal(|cell| {
                                    tool_icon_tile(cell, ctx, &tool, palette, 18.0);
                                    let response = table_cell_text(cell, &label, primary_text, egui::Align::Min);
                                    if let Some(group) = app.duplicate_group(&tool.path) {
                                        response.on_hover_text(format!("{}\n全库检测：同组 {} 份（扫描快照），右键查看文件属性。", tool.name, group.paths.len()));
                                    } else {
                                        response.on_hover_text(&tool.name);
                                    }
                                });
                            }
                            2 => {
                                table_cell_text(
                                    cell,
                                    &tool.category,
                                    primary_text,
                                    egui::Align::Center,
                                );
                            }
                            3 => {
                                use crate::model::VersionSource;
                                let editable = tool.version_source != VersionSource::Embedded;
                                let value = if tool.version.is_empty() { "添加版本…" } else { tool.version.as_str() };
                                let color = if editable && !selected { palette.icon } else { secondary_text };
                                if editable {
                                    let response = cell.add_sized(
                                        [cell.available_width(), 30.0],
                                        egui::Label::new(egui::RichText::new(value).color(color))
                                            .halign(egui::Align::Center)
                                            .truncate()
                                            .sense(egui::Sense::click()),
                                    ).on_hover_cursor(egui::CursorIcon::PointingHand)
                                     .on_hover_text(match tool.version_source {
                                         VersionSource::Manual => "手动填写的版本 · 点击修改",
                                         VersionSource::Historical => "历史记录中的版本，未从当前文件验证 · 点击填写",
                                         _ => "无法自动识别版本 · 点击手动添加",
                                     });
                                    if response.clicked() {
                                        app.begin_version_edit(i, &tool);
                                    }
                                } else {
                                    table_cell_text(cell, value, color, egui::Align::Center)
                                        .on_hover_text("自动读取自当前文件的版本资源");
                                }
                            }
                            4 => {
                                let value = if tool.add_time.is_empty() {
                                    "—"
                                } else {
                                    tool.add_time.as_str()
                                };
                                table_cell_text(
                                    cell,
                                    value,
                                    secondary_text,
                                    egui::Align::Center,
                                ).on_hover_text("导入时记录；旧文件使用文件系统创建时间作为回退");
                            }
                            5 => {
                                table_cell_text(
                                    cell,
                                    &tool.type_category,
                                    primary_text,
                                    egui::Align::Center,
                                );
                            }
                            _ => {
                                let empty = tool.note.trim().is_empty();
                                let value = if empty { "添加备注…" } else { tool.note.as_str() };
                                let color = if empty && !selected { palette.icon } else { secondary_text };
                                let response = table_cell_text(
                                    cell,
                                    value,
                                    color,
                                    egui::Align::Min,
                                ).on_hover_text(if empty { "点击添加备注" } else { "点击编辑备注" });
                                if response.clicked() {
                                    app.edit_note_tool = Some(i);
                                    app.edit_note_value = tool.note.clone();
                                }
                            }
                        },
                    );
                    x += widths[col];
                }

                let mut run = row_response.double_clicked();

                row_response.context_menu(|menu| {
                    if menu
                        .button(if tool.type_category == "压缩包" {
                            "解压到所在目录"
                        } else {
                            "运行"
                        })
                        .clicked()
                    {
                        run = true;
                        menu.close_menu();
                    }
                    if menu.button("复制完整路径").clicked() {
                        app.copy_path(&tool, ctx);
                        menu.close_menu();
                    }
                    if menu.button("文件属性").clicked() {
                        app.open_file_properties(std::path::PathBuf::from(&tool.path));
                        menu.close_menu();
                    }
                    if menu.button("打开所在位置").clicked() {
                        let target = tool.bundle_root.as_deref().map(std::path::Path::new)
                            .unwrap_or_else(|| std::path::Path::new(&tool.path).parent().unwrap_or(std::path::Path::new(".")));
                        let _ = open::that(target);
                        menu.close_menu();
                    }
                    menu.separator();
                    if menu.button("修改名称").clicked() {
                        app.edit_name_tool = Some(i);
                        app.edit_name_value = tool.name.clone();
                        menu.close_menu();
                    }
                    if tool.version_source != crate::model::VersionSource::Embedded
                        && menu.button("编辑版本号").clicked() {
                        app.begin_version_edit(i, &tool);
                        menu.close_menu();
                    }
                    if menu.button("编辑备注").clicked() {
                        app.edit_note_tool = Some(i);
                        app.edit_note_value = tool.note.clone();
                        menu.close_menu();
                    }
                    if menu.button("删除文件…").clicked() {
                        app.pending_delete_tools = vec![tool.clone()];
                        menu.close_menu();
                    }
                });
                if run {
                    app.run_tool(&tool);
                    ctx.request_repaint();
                    break;
                }
            }

            widths = updated;
        });

    ctx.data_mut(|d| d.insert_temp(id, widths));
}

// All dialogs are immediate native viewports, sharing the same App instance.
// The embedded fallback is only used on backends without multi-window support.
const DIALOG_WIDTH: f32 = 596.0;
const DIALOG_HEIGHT: f32 = 476.0;

fn standard_dialog(
    ctx: &egui::Context,
    title: &str,
    id: &'static str,
    open: &mut bool,
    mut contents: impl FnMut(&mut egui::Ui),
) {
    let dark = ctx.style().visuals.dark_mode;
    let p = theme_palette(dark);
    let builder = egui::ViewportBuilder::default()
        .with_title(title)
        .with_inner_size([DIALOG_WIDTH, DIALOG_HEIGHT])
        .with_min_inner_size([480.0, 340.0])
        .with_resizable(true)
        .with_taskbar(false);
    ctx.show_viewport_immediate(egui::ViewportId::from_hash_of(id), builder, |child, class| {
        if class == egui::ViewportClass::Embedded {
            egui::Window::new(title)
                .id(egui::Id::new(id))
                .open(open)
                .collapsible(false)
                .default_size([DIALOG_WIDTH - 36.0, DIALOG_HEIGHT - 36.0])
                .min_size([444.0, 304.0])
                .frame(egui::Frame::window(&child.style())
                    .fill(p.card).rounding(egui::Rounding::same(12.0))
                    .inner_margin(egui::Margin::same(18.0)))
                .show(child, |ui| contents(ui));
            return;
        }
        if child.input(|i| i.viewport().close_requested()) {
            *open = false;
            child.request_repaint_of(child.parent_viewport_id());
            return;
        }
        apply_theme(child, dark);
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(p.card).inner_margin(egui::Margin::same(18.0)))
            .show(child, |ui| contents(ui));
    });
}

fn dialog_body(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui)) {
    let height = (ui.available_height() - 60.0).max(80.0);
    egui::ScrollArea::vertical()
        .id_salt("standard_dialog_body")
        .max_height(height)
        .min_scrolled_height(height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            contents(ui);
        });
}

fn dialog_footer(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui)) {
    ui.separator();
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 36.0),
        egui::Layout::right_to_left(egui::Align::Center),
        contents,
    );
}

fn dialog_done(ui: &mut egui::Ui) -> bool {
    ui.add_sized([88.0, 32.0], egui::Button::new("完成")).clicked()
}

fn dialog_heading(ui: &mut egui::Ui, p: ThemePalette, icon: &str, title: &str, subtitle: &str) {
    ui.horizontal(|ui| {
        icon_tile(ui, icon, p, 38.0);
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(title).size(19.0).strong().color(p.text));
            ui.label(egui::RichText::new(subtitle).size(12.0).color(p.text_secondary));
        });
    });
    ui.add_space(8.0);
}

fn dialog_empty(ui: &mut egui::Ui, p: ThemePalette, icon: &str, title: &str, subtitle: &str) {
    egui::Frame::group(ui.style()).fill(p.content)
        .stroke(egui::Stroke::new(1.0, p.border))
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::same(18.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.vertical_centered(|ui| {
                icon_tile(ui, icon, p, 36.0);
                ui.label(egui::RichText::new(title).strong().color(p.text));
                ui.label(egui::RichText::new(subtitle).size(12.0).color(p.text_secondary));
            });
        });
}

fn delete_confirmation_dialog(ctx: &egui::Context, app: &mut App) {
    let count = app.pending_delete_tools.len();
    let mut open = true;
    standard_dialog(ctx, "确认删除工具文件", "delete_dialog_v2", &mut open, |ui| {
        dialog_body(ui, |ui| {
            ui.colored_label(
                egui::Color32::from_rgb(210, 105, 65),
                "危险操作：这会从磁盘删除实际文件，而不只是从列表隐藏。",
            );
            let bundle_count = app.pending_delete_tools.iter().filter(|tool| tool.bundle_root.is_some()).count();
            let file_count = count.saturating_sub(bundle_count);
            ui.label(format!("即将删除 {} 个普通文件、{} 个完整软件目录及其关联记录。", file_count, bundle_count));
            if bundle_count > 0 {
                ui.colored_label(egui::Color32::from_rgb(210, 105, 65), "删除绿色软件目录会连同目录内的主程序、DLL、插件、配置和数据文件一起删除。");
            }
            ui.label("此操作不可撤销。请确认已备份或不再需要这些文件。");
        });
        dialog_footer(ui, |ui| {
                if ui.button("取消").clicked() {
                    app.pending_delete_tools.clear();
                }
                if ui.button("确认删除").clicked() {
                    let pending = std::mem::take(&mut app.pending_delete_tools);
                    let mut deleted = 0usize;
                    let mut errors = Vec::new();
                    for tool in &pending {
                        match app.delete_tool(tool) {
                            Ok(()) => deleted += 1,
                            Err(error) => errors.push(error),
                        }
                    }
                    app.selected_tool_paths.clear();
                    app.status_msg = if errors.is_empty() {
                        format!("成功删除 {} 个工具文件", deleted)
                    } else {
                        format!("删除完成：成功 {} 个，失败 {} 个。{}", deleted, errors.len(), errors[0])
                    };
                }
            });
        });
    if !open { app.pending_delete_tools.clear(); }
}

fn welcome_dialog(ctx: &egui::Context, app: &mut App) {
    let p = theme_palette(ctx.style().visuals.dark_mode);
    let mut open = true;
    let mut close = false;
    standard_dialog(ctx, "使用帮助", "help_dialog_v2", &mut open, |ui| {
        dialog_body(ui, |ui| {
            dialog_heading(ui, p, "help", "快速开始", "了解如何整理和启动便携工具。");
            for (i, (title, detail)) in [
                ("创建分类", "在左侧选择或创建分类。"),
                ("导入软件", "选择目标分类，再导入文件或拖入文件。"),
                ("启动工具", "点击工具卡片或列表中的运行按钮。"),
                ("管理工具", "通过工具操作菜单复制路径、定位文件、修改名称和备注。"),
                ("切换主题", "使用右上角按钮切换浅色与深色模式。"),
            ].iter().enumerate() {
                egui::Frame::group(ui.style()).fill(p.content)
                    .rounding(egui::Rounding::same(8.0))
                    .stroke(egui::Stroke::new(1.0,p.border))
                    .inner_margin(egui::Margin::same(10.0)).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(format!("{:02}", i+1)).strong().color(p.icon));
                            ui.vertical(|ui| {
                                ui.strong(*title);
                                ui.label(egui::RichText::new(*detail).size(12.0).color(p.text_secondary));
                            });
                        });
                    });
            }
        });
        dialog_footer(ui, |ui| { if dialog_done(ui) { close = true; } });
    });
    app.show_welcome = open && !close;
}

// Category names are single Windows folder components, never paths.
fn valid_category_name(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." ||
        name.ends_with('.') || name.ends_with(' ') ||
        name.chars().any(|c| c.is_control() || "<>:\"/\\|?*".contains(c)) {
        return false;
    }
    let stem = name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") {
        return false;
    }
    for prefix in ["COM", "LPT"] {
        if let Some(suffix) = stem.strip_prefix(prefix) {
            if matches!(suffix, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³") {
                return false;
            }
        }
    }
    true
}

fn category_settings_dialog(ctx: &egui::Context, app: &mut App, p: ThemePalette) {
    let mut open = true;
    let mut close = false;
    standard_dialog(ctx, "分类设置", "category_dialog_v2", &mut open, |ui| {
        dialog_body(ui, |ui| {
        ui.horizontal(|ui| {
            icon_tile(ui, "folder", p, 38.0);
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("管理工具分类").size(19.0).strong().color(p.text));
                ui.label(egui::RichText::new("按用途整理软件，创建独立存储目录。").color(p.text_secondary).size(12.0));
            });
        });
        ui.add_space(8.0);
        egui::Frame::group(ui.style()).fill(p.content)
            .stroke(egui::Stroke::new(1.0,p.border))
            .rounding(egui::Rounding::same(10.0))
            .inner_margin(egui::Margin::same(14.0)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(egui::RichText::new("新建主分类").strong().color(p.text));
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                let input_width = (ui.available_width() - 106.0 - ui.spacing().item_spacing.x).max(100.0);
                let input = ui.add_sized([input_width, 34.0],
                    egui::TextEdit::singleline(&mut app.category_input)
                        .margin(egui::Margin::symmetric(10.0, 7.0))
                        .text_color(p.text)
                        .hint_text(egui::RichText::new("例如：办公工具").color(p.text_secondary)));
                let name = app.category_input.trim().to_string();
                let duplicate = app.config.get_categories().iter().any(|c| c.to_lowercase() == name.to_lowercase());
                let valid = valid_category_name(&name) && !duplicate;
                let clicked = ui.add_enabled(valid,
                    egui::Button::new(egui::RichText::new("创建分类").color(egui::Color32::WHITE))
                        .fill(p.accent).stroke(egui::Stroke::NONE)
                        .rounding(egui::Rounding::same(8.0))
                        .min_size(egui::vec2(106.0, 34.0))).clicked();
                let enter = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if valid && (clicked || enter) {
                    let target = app.storage_path.join(&name);
                    match std::fs::create_dir_all(&target) {
                        Ok(()) => {
                            app.config.add_main_category(&name);
                            match app.config.save() {
                                Ok(()) => {
                                    app.category_input.clear();
                                    app.selected_category = Some(name.clone());
                                    app.showing_all = false;
                                    app.search_query.clear();
                                    app.type_filter = "全部".into();
                                    app.refresh_tools();
                                    app.status_msg = format!("已创建分类：{}",name);
                                }
                                Err(e) => { app.status_msg = format!("分类配置保存失败：{}",e); }
                            }
                        }
                        Err(e) => { app.status_msg = format!("无法创建分类目录：{}",e); }
                    }
                }
            });
            let name = app.category_input.trim();
            if !name.is_empty() {
                if !valid_category_name(name) {
                    ui.colored_label(ui.visuals().warn_fg_color,"请输入合法的 Windows 文件夹名称。");
                } else if app.config.get_categories().iter().any(|c| c.to_lowercase() == name.to_lowercase()) {
                    ui.colored_label(ui.visuals().warn_fg_color,"该分类已存在。");
                }
            }
        });
        ui.add_space(10.0);
        let categories = app.config.get_categories();
        ui.label(egui::RichText::new(format!("已有分类（{}）", categories.len())).size(15.0).strong().color(p.text));
        if categories.is_empty() {
            egui::Frame::group(ui.style())
                .fill(p.content)
                .stroke(egui::Stroke::new(1.0, p.border))
                .rounding(egui::Rounding::same(10.0))
                .inner_margin(egui::Margin::same(14.0))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        icon_tile(ui, "folder", p, 32.0);
                        ui.label(egui::RichText::new("暂无分类").strong().color(p.text));
                        ui.label(egui::RichText::new("在上方输入名称，即可创建第一个分类。").color(p.text_secondary).size(12.0));
                    });
                });
        } else {
        ui.scope(|ui| {
            for (i, cat) in categories.iter().enumerate() {
                ui.push_id(i, |ui| {
                    ui.horizontal(|ui| {
                        icon_tile(ui,"folder",p,27.0);
                        let label_width = (ui.available_width() - 76.0).max(60.0);
                        ui.add_sized([label_width, 28.0], egui::Label::new(cat).truncate()).on_hover_text(cat);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.menu_button("移除", |ui| {
                                ui.label("仅移除分类登记，保留磁盘中的文件。");
                                if ui.button("确认移除分类").clicked() {
                                    app.config.delete_main_category((i+1) as i64);
                                    match app.config.save() {
                                        Ok(()) => {
                                            app.showing_all = true;
                                            app.selected_category = None;
                                            app.refresh_tools();
                                            app.status_msg = format!("已移除分类登记：{}",cat);
                                        }
                                        Err(e) => { app.status_msg = format!("保存失败：{}",e); }
                                    }
                                    ui.close_menu();
                                }
                            });
                        });
                    });
                    ui.separator();
                });
            }
        });
        }
        ui.add_space(4.0);
        if !app.status_msg.is_empty() && app.status_msg != "就绪" {
            ui.label(egui::RichText::new(&app.status_msg).size(12.0).color(p.text_secondary));
        }
        });
        dialog_footer(ui, |ui| { if dialog_done(ui) { close = true; } });
    });
    app.show_category_settings = open && !close;
}

fn tools_record_dialog(ctx: &egui::Context, app: &mut App) {
    let p = theme_palette(ctx.style().visuals.dark_mode);
    let mut open = true;
    let mut close = false;
    standard_dialog(ctx, "工具使用记录", "records_dialog_v2", &mut open, |ui| {
        dialog_body(ui, |ui| {
        dialog_heading(ui, p, "clock", "工具使用记录", "查看启动次数与最近使用时间。");
        if let Some(warning) = app.tools_record.load_warning() {
            ui.colored_label(ui.visuals().warn_fg_color, "使用记录文件无法识别，已暂停自动保存以保护原始文件。");
            ui.label(warning);
            ui.label("请先备份 tools_record.json，再检查文件内容。程序不会用空记录覆盖它。");
            ui.separator();
        }
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("累计启动次数：{}", app.tools_record.records.values().map(|r| u64::from(r.usage_count)).sum::<u64>())).strong());
            if ui.button("打开记录文件夹").clicked() {
                let _ = open::that(crate::config::app_dir());
            }
        });
        if app.tools_record.records.is_empty() {
            dialog_empty(ui, p, "clock", "暂无可显示的使用记录", "通过管理箱启动工具后，可在此查看已记录的使用情况。");
        } else {
        egui::ScrollArea::horizontal().auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("usage_records").striped(true).show(ui, |ui| {
                ui.strong("工具名称"); ui.strong("分类"); ui.strong("启动次数"); ui.strong("最后启动"); ui.end_row();
                for rec in app.tools_record.records.values() {
                    ui.label(&rec.name); ui.label(&rec.category); ui.label(format!("{} 次", rec.usage_count)); ui.label(&rec.last_used); ui.end_row();
                }
            });
        });
        }
        });
        dialog_footer(ui, |ui| { if dialog_done(ui) { close = true; } });
    });
    app.show_tools_record = open && !close;
}

fn archive_manager_dialog(ctx: &egui::Context, app: &mut App) {
    let p = theme_palette(ctx.style().visuals.dark_mode);
    let mut open = true;
    let mut close = false;
    standard_dialog(ctx, "压缩包管理", "archives_dialog_v2", &mut open, |ui| {
        dialog_body(ui, |ui| {
        dialog_heading(ui, p, "archive", "压缩包管理", "查看和解压当前工具列表中的压缩包。");
        ui.label("当前列表中的压缩包");
        ui.separator();
        let archives: Vec<Tool> = app.current_tools.iter().filter(|t| t.type_category == "压缩包").cloned().collect();
        if archives.is_empty() {
            dialog_empty(ui, p, "archive", "暂无压缩包", "当前筛选结果中没有可管理的压缩包。");
        }
        for tool in archives {
            ui.horizontal(|ui| {
                let label_width = (ui.available_width() - 150.0).max(70.0);
                let label = format!("{}  ·  {}", tool.name, tool.size);
                ui.add_sized([label_width, 30.0], egui::Label::new(&label).truncate()).on_hover_text(label);
                if ui.button("解压到所在目录").clicked() {
                    let path = std::path::Path::new(&tool.path);
                    let dest = path.parent().unwrap_or(std::path::Path::new("."));
                    app.status_msg = match crate::archive::extract_archive(path, dest) {
                        Ok(_) => format!("解压完成：{}", tool.name),
                        Err(e) => format!("解压失败：{}", e),
                    };
                    app.request_duplicate_scan(false);
                    app.refresh_tools();
                }
            });
        }
        });
        dialog_footer(ui, |ui| { if dialog_done(ui) { close = true; } });
    });
    app.show_archive_manager = open && !close;
}

fn auto_record_dialog(ctx: &egui::Context, app: &mut App) {
    let p = theme_palette(ctx.style().visuals.dark_mode);
    let mut open = true;
    let mut close = false;
    standard_dialog(ctx, "自动记录设置", "auto_record_dialog_v2", &mut open, |ui| {
        dialog_body(ui, |ui| {
        dialog_heading(ui, p, "sliders", "工具使用记录", "管理启动记录的保存设置。");
        ui.label("开启后，每次通过管理箱启动工具时，自动记录启动时间和累计使用次数。");
        ui.add_space(8.0);
        if ui.checkbox(&mut app.auto_record, "启用自动记录").changed() {
            app.config.set("General", "auto_record", if app.auto_record { "1" } else { "0" });
            let _ = app.config.save();
            app.status_msg = if app.auto_record { "自动记录已开启".into() } else { "自动记录已关闭".into() };
        }
        ui.separator();
        ui.label("关闭后仍可正常启动工具，但不会新增使用记录。");
        if let Some(warning) = app.tools_record.load_warning() {
            ui.colored_label(ui.visuals().warn_fg_color, "记录文件异常，自动写入仍处于保护状态。");
            ui.label(warning);
        }
        });
        dialog_footer(ui, |ui| { if dialog_done(ui) { close = true; } });
    });
    app.show_auto_record_settings = open && !close;
}

fn edit_name_dialog(ctx: &egui::Context, app: &mut App, idx: usize) {
    let Some(tool) = app.current_tools.get(idx).cloned() else { app.edit_name_tool = None; return; };
    let mut open = true;
    standard_dialog(ctx, "修改工具名称", "edit_name_dialog_v2", &mut open, |ui| {
        dialog_body(ui, |ui| {
        ui.label("工具名称");
        ui.text_edit_singleline(&mut app.edit_name_value);
        });
        dialog_footer(ui, |ui| {
            if ui.button("保存").clicked() { let value = app.edit_name_value.clone(); app.rename_tool(&tool, &value); app.edit_name_tool = None; }
            if ui.button("取消").clicked() { app.edit_name_tool = None; }
        });
    });
    if !open { app.edit_name_tool = None; }
}

fn edit_note_dialog(ctx: &egui::Context, app: &mut App, idx: usize) {
    let Some(tool) = app.current_tools.get(idx).cloned() else { app.edit_note_tool = None; return; };
    let p = theme_palette(ctx.style().visuals.dark_mode);
    let mut open = true;
    standard_dialog(ctx, "编辑备注", "edit_note_dialog_v2", &mut open, |ui| {
        dialog_body(ui, |ui| {
            dialog_heading(ui, p, "sliders", "工具备注", &format!("为「{}」添加或修改备注。", tool.name));
            ui.label(egui::RichText::new("备注内容").strong().color(p.text));
            ui.add_sized(
                [ui.available_width(), 150.0],
                egui::TextEdit::multiline(&mut app.edit_note_value)
                    .desired_rows(5)
                    .hint_text("例如：用途、启动参数、注意事项或常用账号说明"),
            );
            ui.label(egui::RichText::new("备注保存在 ToolBox.ini，不会修改原始软件文件。")
                .size(11.0).color(p.text_secondary));
        });
        dialog_footer(ui, |ui| {
            if ui.button("取消").clicked() { app.edit_note_tool = None; }
            if primary_button(ui, "保存备注", p).clicked() {
                let value = app.edit_note_value.clone();
                match app.edit_note(&tool, &value) {
                    Ok(()) => app.edit_note_tool = None,
                    Err(error) => app.status_msg = error,
                }
            }
        });
    });
    if !open { app.edit_note_tool = None; }
}

fn edit_version_dialog(ctx: &egui::Context, app: &mut App, idx: usize) {
    let Some(tool) = app.current_tools.get(idx).cloned() else {
        app.edit_version_tool = None;
        return;
    };
    let p = theme_palette(ctx.style().visuals.dark_mode);
    let mut open = true;
    standard_dialog(ctx, "编辑版本号", "edit_version_dialog_v1", &mut open, |ui| {
        dialog_body(ui, |ui| {
            dialog_heading(ui, p, "sliders", "手动版本号", &format!("为「{}」填写版本。", tool.name));
            ui.label(egui::RichText::new("版本号").strong().color(p.text));
            ui.add_sized([ui.available_width(), 34.0],
                egui::TextEdit::singleline(&mut app.edit_version_value)
                    .hint_text("例如：1.2.3 / 2026.12 / v5.0 Beta"));
            ui.label("仅作为管理箱中的版本信息，不修改原文件。");
            ui.label("留空保存可清除手动版本；如有历史版本记录，将恢复显示历史值。");
            if let Some(error) = &app.edit_version_error {
                ui.colored_label(ui.visuals().warn_fg_color, error);
            }
        });
        dialog_footer(ui, |ui| {
            if ui.button("取消").clicked() { app.edit_version_tool = None; }
            if primary_button(ui, "保存版本", p).clicked() {
                let value = app.edit_version_value.clone();
                match app.edit_version(&tool, &value) {
                    Ok(()) => app.edit_version_tool = None,
                    Err(error) => app.edit_version_error = Some(error),
                }
            }
        });
    });
    if !open { app.edit_version_tool = None; }
}

fn smart_dialog(ctx: &egui::Context, app: &mut App, p: ThemePalette) {
    let mut open = true;
    let mut close = false;
    standard_dialog(ctx, "智能分类整理", "smart_dialog_v1", &mut open, |ui| {
        dialog_body(ui, |ui| {
            dialog_heading(ui, p, "folder", "智能分类整理", "读取本地文件信息，推荐分类，确认后复制入库。");
            ui.label("不会运行安装包、联网查询或移动源文件。文件信息并不代表真实性或安全性。");
            if app.smart_scan.is_some() {
                ui.horizontal(|ui| { ui.spinner(); ui.label("正在识别文件…"); });
            } else {
                ui.horizontal(|ui| {
                    if primary_button(ui, "选择多个文件", p).clicked() {
                        if let Some(paths) = rfd::FileDialog::new().pick_files() {
                            app.start_smart_scan(paths, None);
                        }
                    }
                    if ui.button("选择文件夹（含子文件夹）").clicked() {
                        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                            app.start_smart_scan(Vec::new(), Some(folder));
                        }
                    }
                });
                ui.label(egui::RichText::new("递归扫描所选文件夹及其所有子文件夹；仅识别工具库支持的文件类型，不跟随目录符号链接。").size(11.0).color(p.text_secondary));
            }
            let categories = app.smart_categories();
            if categories.is_empty() {
                ui.label(egui::RichText::new("尚无现有分类；确认入库时会自动创建推荐分类。无法识别的项目默认建议「待分类」。").size(11.0).color(p.text_secondary));
            } else if ui.button("管理分类").clicked() { app.show_category_settings = true; }
            if let Some(report) = &mut app.smart_report {
                ui.separator();
                if let Some(layout) = &report.source_layout {
                    ui.colored_label(p.icon, layout);
                }
                ui.strong(format!("识别结果：{} 个项目", report.candidates.len()));
                if !report.errors.is_empty() {
                    egui::CollapsingHeader::new(format!("识别异常（{}）", report.errors.len())).show(ui, |ui| {
                        for error in &report.errors { ui.label(error); }
                    });
                }
                for (i, item) in report.candidates.iter_mut().enumerate() {
                    ui.push_id(i, |ui| {
                        egui::Frame::group(ui.style()).fill(p.content).inner_margin(egui::Margin::same(10.0)).show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut item.selected, "");
                                ui.strong(&item.name);
                            });
                            ui.label(egui::RichText::new(item.kind.label()).strong().color(p.icon));
                            ui.label(egui::RichText::new(item.path.to_string_lossy().as_ref()).size(11.0).color(p.text_secondary));
                            if item.kind.is_directory() {
                                ui.label(format!("整目录保留：{} 个文件 · {}", item.file_count, crate::model::format_size(item.total_size)));
                                if let Some(launcher) = &item.primary_launcher {
                                    ui.label(format!("主启动程序：{}", launcher.strip_prefix(&item.path).unwrap_or(launcher).display()));
                                }
                                ui.label(egui::RichText::new("确认后会复制整个目录，包含 DLL、配置、插件、资源和数据文件，不会拆散。复制后参与全库重复扫描，不会在复制前拆分跳过目录组件。").size(11.0).color(p.text_secondary));
                            } else if item.kind == crate::smart::CandidateKind::Archive {
                                ui.label(format!("压缩包文件：{}", crate::model::format_size(item.total_size)));
                            } else {
                                ui.label(format!("单文件：{}", crate::model::format_size(item.total_size)));
                            }
                            ui.label(format!("名称来源：{}", item.source));
                            if !item.publisher.is_empty() { ui.label(format!("发布者字段：{}", item.publisher)); }
                            if !item.description.is_empty() { ui.label(format!("描述：{}", item.description)); }
                            if !item.version.is_empty() { ui.label(format!("版本：{}", item.version)); }
                            ui.label(format!("建议：{} · {}", if item.suggestion.is_empty() { "待分类" } else { &item.suggestion }, item.reason));
                            if !categories.contains(&item.suggestion) {
                                ui.label(egui::RichText::new("该分类尚不存在；勾选此项目并确认入库后，ToolBox 会自动创建分类。").size(11.0).color(p.icon));
                            }
                            ui.horizontal(|ui| {
                                ui.label("目标分类");
                                let preserve_form_group = item.suggestion.contains('/');
                                let form_group = item.suggestion.rsplit('/').next().unwrap_or("").to_string();
                                let target_options = if preserve_form_group {
                                    categories.iter().filter(|category| !category.contains('/'))
                                        .map(|category| format!("{}/{}", category, form_group)).collect::<Vec<_>>()
                                } else {
                                    categories.clone()
                                };
                                egui::ComboBox::from_id_salt(("smart_destination", item.path.clone()))
                                    .selected_text(if item.destination.is_empty() { "请选择" } else { &item.destination })
                                    .width(250.0)
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut item.destination, String::new(), "请选择");
                                        if !target_options.contains(&item.suggestion) {
                                            let create_label = format!("＋ 确认入库时自动创建：{}", item.suggestion);
                                            ui.selectable_value(&mut item.destination, item.suggestion.clone(), create_label);
                                        }
                                        for category in &target_options {
                                            ui.selectable_value(&mut item.destination, category.clone(), category);
                                        }
                                    });
                            });
                            if item.kind.is_directory() {
                                egui::ComboBox::from_id_salt(("bundle_kind", i))
                                    .selected_text(item.kind.label())
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut item.kind, crate::smart::CandidateKind::PortableBundle, "已解压绿色软件目录");
                                        ui.selectable_value(&mut item.kind, crate::smart::CandidateKind::InstallerBundle, "安装程序目录");
                                    });
                            } else if item.path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("exe")).unwrap_or(false) {
                                egui::ComboBox::from_id_salt(("file_kind", i))
                                    .selected_text(item.kind.label())
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut item.kind, crate::smart::CandidateKind::StandaloneExecutable, "独立 EXE · 可直接运行");
                                        ui.selectable_value(&mut item.kind, crate::smart::CandidateKind::Installer, "安装程序 EXE · 需要安装");
                                    });
                            }
                            ui.checkbox(&mut item.use_name, if item.kind.is_directory() {
                                "将识别名称用于主启动程序显示名称"
                            } else {
                                "使用下方名称作为入库显示名称"
                            });
                            if item.use_name {
                                ui.text_edit_singleline(&mut item.name);
                            }
                        });
                    });
                }
            }
            if !app.smart_results.is_empty() {
                ui.separator();
                ui.strong("整理结果");
                for result in &app.smart_results { ui.label(result); }
            }
        });
        dialog_footer(ui, |ui| {
            if dialog_done(ui) { close = true; }
            let ready = app.smart_report.as_ref().map(|r| r.candidates.iter().any(|c| c.selected)).unwrap_or(false);
            if ui.add_enabled_ui(ready && app.smart_scan.is_none(), |ui| primary_button(ui, "确认复制入库", p)).inner.clicked() {
                app.import_smart_selection();
            }
        });
    });
    app.show_smart = open && !close;
}

// Integrated library status: scanning is automatic; no separate navigation or duplicate window.
fn library_integrity_bar(ui: &mut egui::Ui, app: &mut App, ctx: &egui::Context, p: ThemePalette) {
    ui.horizontal_wrapped(|ui| {
        if ui.small_button("刷新").on_hover_text("刷新文件列表并重新核对全库重复文件").clicked() {
            crate::icons::invalidate(ctx);
            app.request_duplicate_scan(false);
            app.refresh_tools();
            ctx.request_repaint();
        }
        ui.separator();
        if app.duplicate_scan.is_some() || app.duplicate_scan_pending.is_some() {
            ui.spinner();
            ui.label(egui::RichText::new("正在检查重复文件…").color(p.text_secondary));
        } else if let Some(report) = &app.duplicate_report {
            let copies: usize = report.groups.iter().map(|g| g.paths.len().saturating_sub(1)).sum();
            let count = app.duplicate_groups_by_path.len();
            let label = format!("全库重复：{} 组 / {} 个文件 / {} 个多余副本", report.groups.len(), count, copies);
            if report.errors.is_empty() {
                ui.label(egui::RichText::new(label).color(if count > 0 { ui.visuals().warn_fg_color } else { p.text_secondary }));
            } else {
                ui.colored_label(ui.visuals().warn_fg_color, format!("{} · 检测不完整", label));
            }
            if ui.checkbox(&mut app.duplicate_only, "仅显示重复工具").on_hover_text("只筛选工具列表中的文件或主启动程序；完整重复文件组请打开检测报告").changed() {
                app.refresh_tools();
            }
        } else if let Some(error) = &app.duplicate_scan_error {
            ui.colored_label(ui.visuals().warn_fg_color, error);
        } else {
            ui.label("重复检测尚未完成");
        }
        if ui.small_button("查看报告").clicked() { app.show_duplicate_manager = true; }
        ui.menu_button("扫描选项", |ui| {
            if let Some(report) = &app.duplicate_report {
                ui.label(format!("缓存命中 {} · 实际计算 {} · 异常 {}", report.cache_hits, report.hashed, report.errors.len()));
                if let Some(warning) = &report.cache_warning { ui.colored_label(ui.visuals().warn_fg_color, warning); }
                if !report.errors.is_empty() {
                    egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                        for error in &report.errors { ui.label(error); }
                    });
                }
            }
            ui.label("扫描结果为快照；外部文件变动后请刷新。");
            if ui.button("强制重新计算指纹").clicked() {
                app.request_duplicate_scan(true);
                ctx.request_repaint();
                ui.close_menu();
            }
        });
    });
}

fn duplicate_manager_dialog(ctx: &egui::Context, app: &mut App, p: ThemePalette) {
    let mut open = true;
    let mut close = false;
    let mut request = None;
    let mut inspect = None;
    standard_dialog(ctx, "文件指纹与重复检测", "duplicate_manager_v2", &mut open, |ui| {
        dialog_body(ui, |ui| {
            dialog_heading(ui, p, "shield", "全库重复检测", "BLAKE3 指纹 · SQLite 持久缓存 · 完整字节复核");
            ui.label("扫描支持的工具文件，包括绿色软件目录内符合扫描类型的文件。文件数不等于工具卡片数；重复结论为本次扫描快照。");
            ui.horizontal_wrapped(|ui| {
                if ui.button("重新扫描（使用缓存）").clicked() { request = Some(false); }
                if ui.button("强制重新计算指纹").clicked() { request = Some(true); }
            });
            ui.separator();
            if app.duplicate_scan.is_some() || app.duplicate_scan_pending.is_some() {
                ui.horizontal(|ui| { ui.spinner(); ui.label("正在扫描全库，请勿依据旧结果删除文件。"); });
            } else if let Some(report) = &app.duplicate_report {
                let copies: usize = report.groups.iter().map(|g| g.paths.len().saturating_sub(1)).sum();
                ui.strong(format!("重复组 {} · 同组文件 {} · 多余副本 {}", report.groups.len(), app.duplicate_groups_by_path.len(), copies));
                ui.label(format!("扫描文件 {} · 缓存命中 {} · 实际计算 {} · 异常 {}", report.scanned, report.cache_hits, report.hashed, report.errors.len()));
                if let Some(warning) = &report.cache_warning {
                    ui.colored_label(ui.visuals().warn_fg_color, warning);
                }
                if !report.errors.is_empty() {
                    ui.colored_label(ui.visuals().warn_fg_color, "检测不完整；不能据此认定其他文件没有重复。");
                    egui::CollapsingHeader::new("扫描异常详情").show(ui, |ui| {
                        for error in &report.errors { ui.label(error); }
                    });
                }
                if report.groups.is_empty() && report.errors.is_empty() {
                    ui.label("本次扫描没有发现内容完全相同的受支持文件。");
                }
                for (i, group) in report.groups.iter().enumerate() {
                    ui.push_id(i, |ui| {
                        let size = crate::model::format_size(group.size);
                        egui::CollapsingHeader::new(format!("第 {} 组 · {} 个文件 · 每份 {}", i + 1, group.paths.len(), size))
                            .default_open(i == 0).show(ui, |ui| {
                                for (j, path) in group.paths.iter().enumerate() {
                                    ui.push_id(j, |ui| {
                                        ui.label(path.to_string_lossy().as_ref());
                                        ui.horizontal_wrapped(|ui| {
                                            if ui.small_button("复制路径").clicked() { ui.ctx().copy_text(path.to_string_lossy().into_owned()); }
                                            if ui.small_button("打开目录").clicked() {
                                                if let Some(parent) = path.parent() { let _ = open::that(parent); }
                                            }
                                            if ui.small_button("属性 / 指纹").clicked() { inspect = Some(path.clone()); }
                                        });
                                    });
                                }
                            });
                    });
                }
            } else if let Some(error) = &app.duplicate_scan_error {
                ui.colored_label(ui.visuals().warn_fg_color, error);
            } else {
                ui.label("尚无有效扫描结果。");
            }
            ui.add_space(4.0);
            ui.label(egui::RichText::new("本报告只读，不会删除或移动文件。完整软件目录中的配套文件请勿单独删除。").size(11.0).color(p.text_secondary));
        });
        dialog_footer(ui, |ui| { if dialog_done(ui) { close = true; } });
    });
    if let Some(force) = request { app.request_duplicate_scan(force); ctx.request_repaint(); }
    if let Some(path) = inspect { app.open_file_properties(path); ctx.request_repaint(); }
    app.show_duplicate_manager = open && !close;
}

fn file_properties_dialog(ctx: &egui::Context, app: &mut App, p: ThemePalette) {
    let mut open = true;
    let mut close = false;
    standard_dialog(ctx, "文件属性", "file_properties_v1", &mut open, |ui| {
        dialog_body(ui, |ui| {
            let Some(path) = app.checksum_path.clone() else { ui.label("未选择文件"); return; };
            // Own a snapshot so the dialog can mutably access App when starting checksum work.
            let visible_tool = app.current_tools.iter().find(|tool| std::path::Path::new(&tool.path) == path.as_path()).cloned();
            let filename = path.file_name().unwrap_or_default().to_string_lossy();
            let name = visible_tool.as_ref().map(|tool| tool.name.as_str()).unwrap_or(filename.as_ref());
            dialog_heading(ui, p, "grid", name, "文件信息、重复文件状态与完整性校验");
            ui.label(path.to_string_lossy().as_ref());
            ui.horizontal(|ui| {
                if ui.small_button("复制路径").clicked() { ui.ctx().copy_text(path.to_string_lossy().into_owned()); }
                if ui.small_button("打开所在目录").clicked() {
                    let target = visible_tool.as_ref().and_then(|tool| tool.bundle_root.as_deref().map(std::path::Path::new))
                        .or_else(|| path.parent());
                    if let Some(target) = target { let _ = open::that(target); }
                }
            });
            if let Some(tool) = visible_tool.as_ref().filter(|tool| tool.bundle_root.is_some()) {
                ui.label(format!("软件目录总大小：{}", tool.size));
            } else {
                match std::fs::metadata(&path) {
                    Ok(meta) => { ui.label(format!("文件大小：{}", crate::model::format_size(meta.len()))); }
                    Err(error) => { ui.colored_label(ui.visuals().warn_fg_color, format!("文件信息读取失败：{}", error)); }
                }
            }
            if let Some(tool) = visible_tool.as_ref() {
                if let Some(root) = &tool.bundle_root { ui.label(format!("完整软件目录：{}", root)); }
                ui.label(format!("分类：{}    版本：{}", tool.category, if tool.version.is_empty() { "—" } else { &tool.version }));
                ui.label(format!("添加时间：{}", if tool.add_time.is_empty() { "—" } else { &tool.add_time }));
                if !tool.note.is_empty() { ui.label(format!("备注：{}", tool.note)); }
            }

            ui.separator();
            ui.strong("重复文件");
            if let Some(group) = app.duplicate_group(&path.to_string_lossy()) {
                ui.colored_label(ui.visuals().warn_fg_color, format!("扫描时已确认 {} 份内容相同的文件", group.paths.len()));
                for (i, other) in group.paths.iter().enumerate() {
                    ui.push_id(i, |ui| {
                        ui.label(other.to_string_lossy().as_ref());
                        if other != &path {
                            ui.horizontal(|ui| {
                                if ui.small_button("复制路径").clicked() { ui.ctx().copy_text(other.to_string_lossy().into_owned()); }
                                if ui.small_button("打开目录").clicked() {
                                    if let Some(parent) = other.parent() { let _ = open::that(parent); }
                                }
                            });
                        }
                    });
                }
            } else if !matches!((path.canonicalize(), app.storage_path.canonicalize()), (Ok(file), Ok(root)) if file.starts_with(&root))
                || !path.extension().and_then(|e| e.to_str()).map(|e| crate::model::is_supported_ext(&format!(".{}", e))).unwrap_or(false) {
                ui.label("此文件不在当前工具库有效扫描范围内；可以计算完整性校验值。");
            } else if let Some(report) = &app.duplicate_report {
                if report.errors.is_empty() {
                    ui.label("本次扫描未发现与该文件匹配的重复项。");
                } else {
                    ui.colored_label(ui.visuals().warn_fg_color, "扫描不完整，不能确认是否存在重复项。");
                }
            } else {
                ui.label("正在检测或尚无有效扫描结果。");
            }
            ui.label(egui::RichText::new("重复状态为上次全库扫描快照，不是实时文件锁。").size(11.0).color(p.text_secondary));

            ui.separator();
            ui.strong("文件指纹与完整性");
            if let Some((job_path, _)) = &app.checksum_job {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(if job_path == &path { "正在计算当前文件…" } else { "正在计算其他文件，完成后可计算当前文件。" });
                });
            } else if primary_button(ui, "计算 / 重新计算校验值", p).clicked() {
                app.start_checksum();
                ctx.request_repaint();
            }
            if let Some(result) = &app.checksum_result {
                match result {
                    Ok(hashes) => {
                        for (name, hash) in [("BLAKE3", &hashes.blake3), ("SHA-256", &hashes.sha256), ("MD5", &hashes.md5)] {
                            ui.horizontal(|ui| {
                                ui.strong(name);
                                if ui.small_button("复制").clicked() { ui.ctx().copy_text(hash.clone()); }
                            });
                            ui.label(hash.as_str());
                        }
                        ui.label(format!("计算时文件大小：{}", crate::model::format_size(hashes.size)));
                        ui.label("与可信来源提供的校验值比较（可选）");
                        ui.add(egui::TextEdit::singleline(&mut app.checksum_expected)
                            .desired_width(ui.available_width()).hint_text("粘贴 64 位或 32 位十六进制校验值"));
                        let expected = app.checksum_expected.trim().to_ascii_lowercase();
                        if !expected.is_empty() {
                            if !expected.bytes().all(|b| b.is_ascii_hexdigit()) || !matches!(expected.len(), 32 | 64) {
                                ui.colored_label(ui.visuals().warn_fg_color, "校验值格式无效。");
                            } else if expected == hashes.sha256 {
                                ui.colored_label(p.success, "SHA-256 匹配");
                            } else if expected == hashes.blake3 {
                                ui.colored_label(p.success, "BLAKE3 匹配");
                            } else if expected == hashes.md5 {
                                ui.colored_label(p.success, "MD5 匹配（仅传统兼容校验）");
                            } else {
                                ui.colored_label(ui.visuals().warn_fg_color, "不匹配。");
                            }
                        }
                    }
                    Err(error) => { ui.colored_label(ui.visuals().warn_fg_color, error); }
                }
            }
            ui.label(egui::RichText::new(if visible_tool.as_ref().and_then(|tool| tool.bundle_root.as_ref()).is_some() { "当前指纹针对主启动程序文件；完整软件目录及其配套文件作为整体保留。" } else { "指纹实时读取文件，结果为计算时快照。匹配不代表文件安全或发布者身份已验证。" }).size(11.0).color(p.text_secondary));
        });
        dialog_footer(ui, |ui| { if dialog_done(ui) { close = true; } });
    });
    app.show_checksums = open && !close;
}

fn import_files_dialog(ctx: &egui::Context, app: &mut App, p: ThemePalette) {
    let mut open = true;
    let mut close = false;
    standard_dialog(ctx, "导入工具", "import_dialog_v2", &mut open, |ui| {
        dialog_body(ui, |ui| {
        dialog_heading(ui, p, "folder", "添加本地软件", "先选择目标分类和导入方式，再选择文件。");
        if ui.small_button("导入前查看文件属性").on_hover_text("先核对下载文件的指纹，不会导入或移动").clicked() {
            if let Some(path) = rfd::FileDialog::new().set_title("选择待核验的文件").pick_file() {
                app.open_file_properties(path);
                ctx.request_repaint();
            }
        }
        ui.add_space(10.0);
        let mut destinations = Vec::new();
        for (i,cat) in app.config.get_categories().into_iter().enumerate() {
            destinations.push(cat.clone());
            for sub in app.config.get_subcategories((i+1) as i64) {
                destinations.push(format!("{}/{}",cat,sub));
            }
        }
        if destinations.is_empty() {
            ui.label("请先创建至少一个分类。");
            if primary_button(ui,"创建分类",p).clicked() {
                app.show_category_settings = true;
                close = true;
            }
        } else {
            let mut destination = if app.showing_all { None } else {
                app.selected_category.clone().filter(|c| destinations.contains(c))
            };
            ui.horizontal(|ui| {
                ui.label("目标分类");
                egui::ComboBox::from_id_salt("import_destination")
                    .width(260.0)
                    .selected_text(destination.as_deref().unwrap_or("请选择分类"))
                    .show_ui(ui,|ui| {
                        for name in &destinations {
                            ui.selectable_value(&mut destination,Some(name.clone()),name);
                        }
                    });
            });
            if let Some(ref name) = destination {
                if app.showing_all || app.selected_category.as_ref() != Some(name) {
                    app.showing_all = false;
                    app.selected_category = Some(name.clone());
                    app.refresh_tools();
                }
                ui.label(egui::RichText::new(format!("存储位置：{}",app.current_scan_dir().display())).color(p.text_secondary));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("导入方式");
                ui.selectable_value(&mut app.drag_action,DragAction::Copy,"复制（保留原文件）");
                ui.selectable_value(&mut app.drag_action,DragAction::Move,"移动");
            });
            if app.drag_action == DragAction::Move {
                ui.colored_label(ui.visuals().warn_fg_color,"移动成功后，原位置的文件将不再保留。");
            }
            ui.add_space(8.0);
            ui.checkbox(&mut app.allow_duplicate_import, "本次允许导入重复内容");
            ui.label(egui::RichText::new("默认检测整个工具库，跳过完全相同的文件；跳过时不会移动源文件。").size(12.0).color(p.text_secondary));
            if ui.add_enabled_ui(destination.is_some(),|ui| primary_button(ui,"选择文件",p)).inner.clicked() {
                if let Some(files) = rfd::FileDialog::new().set_title("选择要导入的工具").pick_files() {
                    let allow = std::mem::take(&mut app.allow_duplicate_import);
                    app.import_tools(files.into_iter().map(|path| path.to_string_lossy().to_string()).collect(), allow);
                }
            }
            if !app.import_details.is_empty() {
                egui::CollapsingHeader::new("查看跳过及失败详情").show(ui, |ui| {
                    for detail in &app.import_details { ui.label(detail); }
                });
            }
        }
        ui.add_space(8.0);
        ui.label(egui::RichText::new(&app.status_msg).color(p.text_secondary));
        });
        dialog_footer(ui, |ui| { if dialog_done(ui) { close = true; } });
    });
    app.show_import_files = open && !close;
    if !app.show_import_files { app.allow_duplicate_import = false; }
}

#[cfg(test)]
mod ui_tests {
    use super::{valid_category_name, grid_geometry};

    #[test]
    fn grid_never_allocates_more_than_available_width() {
        for width in [80.0, 200.0, 320.0, 640.0, 940.0, 1200.0] {
            for size in [40.0, 56.0, 96.0] {
                let (cols, card, icon) = grid_geometry(width, size, 8.0);
                assert!(cols as f32 * card + (cols - 1) as f32 * 8.0 <= width + 0.01);
                assert!(icon <= card);
            }
        }
    }

    #[test]
    fn category_names_are_single_windows_path_components() {
        for invalid in ["", ".", "..", "../outside", "a/b", "a\\b", "C:drive", "CON", "NUL.txt", "COM1", "LPT9", "folder."] {
            assert!(!valid_category_name(invalid), "accepted invalid category: {}", invalid);
        }
        for valid in ["办公工具", "Development Tools", "COM10", "工具.备份"] {
            assert!(valid_category_name(valid), "rejected valid category: {}", valid);
        }
    }
}
