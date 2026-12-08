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
                    ui.label(egui::RichText::new("便携软件管理箱").size(20.0).strong().color(palette.text));
                    ui.label(egui::RichText::new("PORTABLE SOFTWARE MANAGER").size(9.0).color(palette.text_secondary));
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
            ui.label(egui::RichText::new("分类").size(11.0).color(palette.text_secondary).strong());
            ui.add_space(4.0);
            let categories = app.config.get_categories();
            if categories.is_empty() {
                ui.label(egui::RichText::new("暂无分类").color(palette.text_secondary).size(12.0));
                if primary_button(ui, "＋ 添加分类", palette).clicked() {
                    app.show_category_settings = true;
                }
            } else {
                for (i, cat) in categories.iter().enumerate() {
                    let selected = app.selected_category.as_deref() == Some(cat.as_str()) && !app.showing_all;
                    nav_button(ui, cat, "folder", selected, palette, || {
                        app.showing_all = false;
                        app.selected_category = Some(cat.clone());
                        app.refresh_tools();
                    });
                    for sub in app.config.get_subcategories((i + 1) as i64) {
                        let full = format!("{}/{}", cat, sub);
                        let selected = app.selected_category.as_deref() == Some(full.as_str()) && !app.showing_all;
                        nav_button(ui, &format!("  {}", sub), "folder", selected, palette, || {
                            app.showing_all = false;
                            app.selected_category = Some(full.clone());
                            app.refresh_tools();
                        });
                    }
                }
            }

            ui.add_space(14.0);
            ui.separator();
            ui.label(egui::RichText::new("管理").size(11.0).color(palette.text_secondary).strong());
            if nav_action(ui, "分类设置", "folder", false, palette).clicked() { app.show_category_settings = true; }
            if nav_action(ui, "工具记录", "clock", false, palette).clicked() { app.show_tools_record = true; }
            if nav_action(ui, "压缩包管理", "archive", false, palette).clicked() { app.show_archive_manager = true; }
            if nav_action(ui, "自动记录设置", "sliders", false, palette).clicked() { app.show_auto_record_settings = true; }
            if nav_action(ui, "使用帮助", "help", false, palette).clicked() { app.show_welcome = true; }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                ui.label(egui::RichText::new("Rust · egui").size(10.0).color(palette.text_secondary));
                ui.label(egui::RichText::new("本地便携工具管理").size(10.0).color(palette.text_secondary));
            });
        });

    egui::CentralPanel::default()
        .frame(egui::Frame::default().fill(palette.content).inner_margin(egui::Margin::same(18.0)))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(if app.showing_all { "所有工具" } else { app.current_category_name.as_str() }).size(24.0).strong().color(palette.text));
                    ui.label(egui::RichText::new("管理你的软件收藏，快速启动并整理常用工具").color(palette.text_secondary));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_button(ui, "＋ 导入文件", palette).clicked() { app.show_import_files = true; }
                    ui.selectable_value(&mut app.drag_action, DragAction::Copy, "复制导入");
                    ui.selectable_value(&mut app.drag_action, DragAction::Move, "移动导入");
                    if !app.selected_tool_paths.is_empty() {
                        ui.label(format!("已选 {}", app.selected_tool_paths.len()));
                        if ui.button("删除选中").clicked() {
                            app.pending_delete_tools = app.current_tools
                                .iter()
                                .filter(|tool| app.selected_tool_paths.contains(&tool.path))
                                .cloned()
                                .collect();
                        }
                    }
                });
            });
            ui.add_space(14.0);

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
                        for v in ["全部", "可执行文件", "脚本文件", "注册表", "快捷方式", "压缩包", "文档", "其他"] {
                            if ui.selectable_value(&mut app.type_filter, v.to_string(), v).changed() {
                                app.refresh_tools();
                            }
                        }
                    });
                ui.separator();
                ui.selectable_value(&mut app.display_mode, DisplayMode::Grid, "卡片");
                ui.selectable_value(&mut app.display_mode, DisplayMode::List, "列表");
            });
            ui.add_space(12.0);

            let total = app.current_tools.len();
            let archives = app.current_tools.iter().filter(|t| t.type_category == "压缩包").count();
            let shortcuts = app.current_tools.iter().filter(|t| t.ext.eq_ignore_ascii_case(".lnk")).count();
            let records: u64 = app.tools_record.records.values().map(|r| u64::from(r.usage_count)).sum();
            ui.columns(4, |cols| {
                metric_card(&mut cols[0], "当前工具", &total.to_string(), "当前筛选结果", "grid", palette);
                metric_card(&mut cols[1], "启动次数", &records.to_string(), "全部累计启动次数", "clock", palette);
                metric_card(&mut cols[2], "快捷方式", &shortcuts.to_string(), "当前筛选结果", "link", palette);
                metric_card(&mut cols[3], "压缩包", &archives.to_string(), "当前筛选结果", "archive", palette);
            });
            ui.add_space(14.0);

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
                            let filtering = !app.search_query.is_empty() || app.type_filter != "全部";
                            let no_categories = app.config.get_categories().is_empty();
                            let (title, description, action) = if filtering {
                                ("没有匹配的工具", "尝试其他关键词，或清除当前筛选条件。", "清除筛选")
                            } else if no_categories {
                                ("建立你的工具库", "先创建一个分类，再添加常用软件或拖入文件。", "创建分类")
                            } else if app.showing_all {
                                ("这里还没有工具", "请先在左侧选择一个分类，再导入文件。", "查看分类设置")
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
                                    app.refresh_tools();
                                } else if no_categories || app.showing_all {
                                    app.show_category_settings = true;
                                } else {
                                    app.show_import_files = true;
                                }
                            }
                            ui.add_space(12.0);
                        });
                    });
            } else {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    match app.display_mode {
                        DisplayMode::Grid => grid_view(ui, app, ctx, palette),
                        DisplayMode::List => list_view(ui, app, ctx, palette),
                    }
                });
            }
        });

    if app.show_welcome { welcome_dialog(ctx, app); }
    if app.show_category_settings { category_settings_dialog(ctx, app); }
    if app.show_tools_record { tools_record_dialog(ctx, app); }
    if app.show_archive_manager { archive_manager_dialog(ctx, app); }
    if app.show_auto_record_settings { auto_record_dialog(ctx, app); }
    if app.show_import_files { import_files_dialog(ctx, app); }
    if let Some(idx) = app.edit_name_tool.take() { edit_name_dialog(ctx, app, idx); }
    if let Some(idx) = app.edit_note_tool.take() { edit_note_dialog(ctx, app, idx); }
    if !app.pending_delete_tools.is_empty() { delete_confirmation_dialog(ctx, app); }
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

fn nav_action(ui: &mut egui::Ui, label: &str, icon: &str, selected: bool, p: ThemePalette) -> egui::Response {
    let color = if selected { p.icon } else { p.text };
    let text = egui::RichText::new(format!("　　{}", label)).color(color).size(13.0);
    let width = ui.available_width();
    let response = ui.scope(|ui| {
        let style = ui.style_mut();
        style.visuals.widgets.inactive.weak_bg_fill = p.sidebar;
        style.visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
        style.visuals.widgets.hovered.bg_stroke = egui::Stroke::NONE;
        style.visuals.widgets.active.bg_stroke = egui::Stroke::NONE;
        let mut button = egui::Button::new(text).rounding(egui::Rounding::same(8.0));
        if selected {
            button = button.fill(p.tint).stroke(egui::Stroke::NONE);
        }
        ui.add_sized([width, 36.0], button)
    }).inner;
    if ui.is_rect_visible(response.rect) {
        if selected {
            let bar = egui::Rect::from_center_size(
                egui::pos2(response.rect.left() + 3.0, response.rect.center().y),
                egui::vec2(3.0, 19.0));
            ui.painter().rect_filled(bar, 1.5, p.icon);
        }
        draw_icon(ui.painter(), egui::pos2(response.rect.left() + 19.0, response.rect.center().y), 15.0, icon, color);
    }
    response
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

fn metric_card(ui: &mut egui::Ui, title: &str, value: &str, hint: &str, icon: &str, p: ThemePalette) {
    egui::Frame::group(ui.style()).fill(p.card)
        .rounding(egui::Rounding::same(12.0))
        .stroke(egui::Stroke::new(1.0,p.border))
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height(86.0);
            ui.horizontal(|ui| {
                icon_tile(ui, icon, p, 27.0);
                ui.label(egui::RichText::new(title).color(p.text_secondary).size(12.0));
            });
            ui.label(egui::RichText::new(value).size(29.0).strong().color(p.text));
            ui.label(egui::RichText::new(hint).color(p.text_secondary).size(11.0));
        });
}

fn grid_view(ui: &mut egui::Ui, app: &mut App, ctx: &egui::Context, palette: ThemePalette) {
    let width = ui.available_width();
    let gap = ui.spacing().item_spacing.x;
    let cols = (((width + gap) / (225.0 + gap)).floor() as usize).max(1);
    let card_width = ((width - gap * (cols.saturating_sub(1) as f32)) / cols as f32 - 26.0).max(150.0);
    let mut i = 0;
    while i < app.current_tools.len() {
        ui.horizontal(|ui| {
            for _ in 0..cols {
                if i >= app.current_tools.len() { break; }
                let tool = app.current_tools[i].clone();
                ui.push_id(&tool.path, |ui| { tool_card(ui, app, ctx, &tool, i, palette, card_width); });
                i += 1;
            }
        });
        ui.add_space(8.0);
    }
}

fn tool_card(ui: &mut egui::Ui, app: &mut App, ctx: &egui::Context, tool: &Tool, idx: usize, palette: ThemePalette, card_width: f32) {
    egui::Frame::group(ui.style())
        .fill(palette.card)
        .rounding(egui::Rounding::same(12.0))
        .stroke(egui::Stroke::new(1.0, palette.border))
        .inner_margin(egui::Margin::same(12.0))
        .show(ui, |ui| {
        ui.set_width(card_width);
        ui.set_min_height(112.0);
        ui.horizontal(|ui| {
            let mut selected = app.selected_tool_paths.contains(&tool.path);
            if ui.checkbox(&mut selected, "").changed() {
                if selected { app.selected_tool_paths.insert(tool.path.clone()); }
                else { app.selected_tool_paths.remove(&tool.path); }
            }
            icon_tile(ui, if tool.type_category == "压缩包" { "archive" } else if tool.type_category == "快捷方式" { "link" } else { "grid" }, palette, 34.0);
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(&tool.name).strong());
                ui.label(egui::RichText::new(format!("{} · {}", tool.category, tool.type_category)).color(palette.text_secondary).size(10.0));
            });
        });
        ui.add_space(4.0);
        if !tool.note.is_empty() {
            ui.label(egui::RichText::new(&tool.note).color(palette.text_secondary).small());
        }
        let version_line = if tool.version.is_empty() {
            tool.size.clone()
        } else {
            format!("{} · {}", tool.version, tool.size)
        };
        ui.label(egui::RichText::new(version_line).color(palette.text_secondary).small());
        ui.add(egui::Label::new(egui::RichText::new(&tool.path).color(palette.text_secondary).small()).truncate());
        ui.separator();
        ui.horizontal(|ui| {
            if ui.small_button("运行").clicked() { app.run_tool(tool); }
            if ui.small_button("⋯").clicked() { app.context_menu_tool = if app.context_menu_tool == Some(idx) { None } else { Some(idx) }; }
        });
        if app.context_menu_tool == Some(idx) {
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("复制路径").clicked() { app.copy_path(tool, ctx); }
                if ui.small_button("改名称").clicked() {
                    app.edit_name_tool = Some(idx);
                    app.edit_name_value = tool.name.clone();
                    app.context_menu_tool = None;
                }
                if ui.small_button("备注").clicked() {
                    app.edit_note_tool = Some(idx);
                    app.edit_note_value = tool.note.clone();
                    app.context_menu_tool = None;
                }
                if ui.small_button("定位").clicked() {
                    let _ = open::that(std::path::Path::new(&tool.path).parent().unwrap_or(std::path::Path::new(".")));
                }
                if ui.small_button("删除文件…").clicked() {
                    app.pending_delete_tools = vec![tool.clone()];
                    app.context_menu_tool = None;
                }
            });
        }
    });
}

fn list_view(ui: &mut egui::Ui, app: &mut App, ctx: &egui::Context, palette: ThemePalette) {
    egui::Grid::new("tool_list_grid").striped(true).min_col_width(65.0).show(ui, |ui| {
        ui.label("选择"); ui.strong("名称"); ui.strong("分类"); ui.strong("类型"); ui.strong("大小"); ui.strong("路径"); ui.strong("操作"); ui.end_row();
        for i in 0..app.current_tools.len() {
            let tool = app.current_tools[i].clone();
            let mut selected = app.selected_tool_paths.contains(&tool.path);
            if ui.checkbox(&mut selected, "").changed() {
                if selected { app.selected_tool_paths.insert(tool.path.clone()); }
                else { app.selected_tool_paths.remove(&tool.path); }
            }
            ui.horizontal(|ui| {
                icon_tile(ui, if tool.type_category == "压缩包" { "archive" } else if tool.type_category == "快捷方式" { "link" } else { "grid" }, palette, 24.0);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(&tool.name).strong());
                    if !tool.note.is_empty() { ui.label(egui::RichText::new(&tool.note).color(palette.text_secondary).small()); }
                });
            });
            ui.label(&tool.category);
            ui.label(&tool.type_category);
            ui.label(&tool.size);
            ui.add(egui::Label::new(egui::RichText::new(&tool.path).small()).truncate());
            ui.horizontal(|ui| {
                if ui.small_button("运行").clicked() { app.run_tool(&tool); }
                if ui.small_button("复制").clicked() { app.copy_path(&tool, ctx); }
                if ui.small_button("编辑").clicked() {
                    app.edit_name_tool = Some(i);
                    app.edit_name_value = tool.name.clone();
                }
                if ui.small_button("定位").clicked() {
                    let _ = open::that(std::path::Path::new(&tool.path).parent().unwrap_or(std::path::Path::new(".")));
                }
                if ui.small_button("删除…").clicked() {
                    app.pending_delete_tools = vec![tool.clone()];
                }
            });
            ui.end_row();
        }
    });
}


fn delete_confirmation_dialog(ctx: &egui::Context, app: &mut App) {
    let count = app.pending_delete_tools.len();
    egui::Window::new("确认删除工具文件")
        .collapsible(false)
        .resizable(false)
        .default_width(430.0)
        .show(ctx, |ui| {
            ui.colored_label(
                egui::Color32::from_rgb(210, 105, 65),
                "危险操作：这会从磁盘删除实际文件，而不只是从列表隐藏。",
            );
            ui.label(format!("即将删除 {} 个工具文件及其关联的自定义图标和记录。", count));
            ui.label("此操作不可撤销。请确认已备份或不再需要这些文件。");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("取消").clicked() {
                    app.pending_delete_tools.clear();
                }
                if ui.button("确认删除文件").clicked() {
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
}

fn welcome_dialog(ctx: &egui::Context, app: &mut App) {
    egui::Window::new("使用帮助").default_size([420.0, 280.0]).collapsible(false).show(ctx, |ui| {
        ui.heading("快速开始");
        ui.label("1. 在左侧选择或创建分类。\n2. 点击“导入文件”添加软件。\n3. 双击或点击“运行”启动工具。\n4. 使用卡片菜单复制路径、定位文件、修改名称和备注。\n5. 通过右上角按钮切换浅色与深色主题。");
        if ui.button("关闭").clicked() { app.show_welcome = false; }
    });
}

fn category_settings_dialog(ctx: &egui::Context, app: &mut App) {
    egui::Window::new("分类设置").default_size([420.0, 360.0]).show(ctx, |ui| {
        ui.heading("新建分类");
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut app.category_input);
            if ui.button("添加").clicked() && !app.category_input.trim().is_empty() {
                let name = app.category_input.trim().to_string();
                app.config.add_main_category(&name);
                let _ = app.config.save();
                app.category_input.clear();
                app.refresh_tools();
            }
        });
        ui.separator();
        for (i, cat) in app.config.get_categories().iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("{}  {}", i + 1, cat));
                if ui.button("删除分类").clicked() {
                    app.config.delete_main_category((i + 1) as i64);
                    let _ = app.config.save();
                    app.refresh_tools();
                }
            });
        }
        if ui.button("关闭").clicked() { app.show_category_settings = false; }
    });
}

fn tools_record_dialog(ctx: &egui::Context, app: &mut App) {
    egui::Window::new("工具使用记录").default_size([700.0, 420.0]).show(ctx, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("usage_records").striped(true).show(ui, |ui| {
                for rec in app.tools_record.records.values() {
                    ui.label(&rec.name); ui.label(&rec.category); ui.label(format!("{} 次", rec.usage_count)); ui.label(&rec.last_used); ui.end_row();
                }
            });
        });
        if ui.button("关闭").clicked() { app.show_tools_record = false; }
    });
}

fn archive_manager_dialog(ctx: &egui::Context, app: &mut App) {
    egui::Window::new("压缩包管理").default_size([720.0, 420.0]).show(ctx, |ui| {
        ui.label("当前列表中的压缩包");
        ui.separator();
        let archives: Vec<Tool> = app.current_tools.iter().filter(|t| t.type_category == "压缩包").cloned().collect();
        if archives.is_empty() { ui.label("当前分类没有压缩包"); }
        for tool in archives {
            ui.horizontal(|ui| {
                ui.label(format!("{}  ·  {}", tool.name, tool.size));
                if ui.button("解压到所在目录").clicked() {
                    let path = std::path::Path::new(&tool.path);
                    let dest = path.parent().unwrap_or(std::path::Path::new("."));
                    app.status_msg = match crate::archive::extract_archive(path, dest) {
                        Ok(_) => format!("解压完成：{}", tool.name),
                        Err(e) => format!("解压失败：{}", e),
                    };
                }
            });
        }
        if ui.button("关闭").clicked() { app.show_archive_manager = false; }
    });
}

fn auto_record_dialog(ctx: &egui::Context, app: &mut App) {
    egui::Window::new("自动记录设置").default_size([440.0, 250.0]).show(ctx, |ui| {
        ui.heading("工具使用记录");
        ui.label("开启后，每次通过管理箱启动工具时，自动记录启动时间和累计使用次数。");
        ui.add_space(8.0);
        if ui.checkbox(&mut app.auto_record, "启用自动记录").changed() {
            app.config.set("General", "auto_record", if app.auto_record { "1" } else { "0" });
            let _ = app.config.save();
            app.status_msg = if app.auto_record { "自动记录已开启".into() } else { "自动记录已关闭".into() };
        }
        ui.separator();
        ui.label("关闭后仍可正常启动工具，但不会新增使用记录。");
        if ui.button("关闭").clicked() { app.show_auto_record_settings = false; }
    });
}

fn edit_name_dialog(ctx: &egui::Context, app: &mut App, idx: usize) {
    let Some(tool) = app.current_tools.get(idx).cloned() else { app.edit_name_tool = None; return; };
    egui::Window::new("修改工具名称").collapsible(false).show(ctx, |ui| {
        ui.label("工具名称");
        ui.text_edit_singleline(&mut app.edit_name_value);
        ui.horizontal(|ui| {
            if ui.button("保存").clicked() { let value = app.edit_name_value.clone(); app.rename_tool(&tool, &value); app.edit_name_tool = None; }
            if ui.button("取消").clicked() { app.edit_name_tool = None; }
        });
    });
}

fn edit_note_dialog(ctx: &egui::Context, app: &mut App, idx: usize) {
    let Some(tool) = app.current_tools.get(idx).cloned() else { app.edit_note_tool = None; return; };
    egui::Window::new("编辑备注").collapsible(false).show(ctx, |ui| {
        ui.label("备注");
        ui.text_edit_singleline(&mut app.edit_note_value);
        ui.horizontal(|ui| {
            if ui.button("保存").clicked() { let value = app.edit_note_value.clone(); app.edit_note(&tool, &value); app.edit_note_tool = None; }
            if ui.button("取消").clicked() { app.edit_note_tool = None; }
        });
    });
}

fn import_files_dialog(ctx: &egui::Context, app: &mut App) {
    egui::Window::new("导入工具").default_size([500.0, 260.0]).show(ctx, |ui| {
        ui.label("选择需要加入工具库的文件。导入会按当前选择的分类执行复制或移动。");
        if app.showing_all { ui.colored_label(egui::Color32::from_rgb(210, 130, 40), "请先在左侧选择一个分类，再导入文件。"); }
        if ui.button("选择文件").clicked() {
            if let Some(files) = rfd::FileDialog::new().set_title("选择要导入的工具").pick_files() {
                app.handle_drop(files.into_iter().map(|p| p.to_string_lossy().to_string()).collect());
            }
        }
        if ui.button("关闭").clicked() { app.show_import_files = false; }
    });
}
