use crate::App;
use crate::model::{DisplayMode, DragAction};
use eframe::egui;

/// 主面板
pub fn main_panel(app: &mut App, ctx: &egui::Context) {
    // 标题栏
    egui::TopBottomPanel::top("title_bar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.heading("便携软件管理箱");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.colored_label(egui::Color32::from_rgb(26, 188, 156), "自动记录: 运行中");
            });
        });
    });

    // 左侧分类栏
    egui::SidePanel::left("category_panel")
        .resizable(true)
        .default_width(220.0)
        .show(ctx, |ui| {
            category_sidebar(ui, app);
        });

    // 主区域
    egui::CentralPanel::default().show(ctx, |ui| {
        let dir = app.current_scan_dir();
        if app.showing_all {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("📁 所有工具").strong());
                ui.label(format!("({} 个工具)", app.current_tools.len()));
            });
        }

        toolbar(ui, app, ctx);
        ui.separator();

        match app.display_mode {
            DisplayMode::Grid => grid_view(ui, app, ctx),
            DisplayMode::List => list_view(ui, app, ctx),
        }

        let _ = dir;
    });

    // 状态栏
    egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(&app.status_msg);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(format!("工具数量: {}", app.current_tools.len()));
            });
        });
    });

    // 对话框
    if app.show_welcome {
        welcome_dialog(ctx, app);
    }
    if app.show_category_settings {
        category_settings_dialog(ctx, app);
    }
    if app.show_tools_record {
        tools_record_dialog(ctx, app);
    }
    if app.show_archive_manager {
        archive_manager_dialog(ctx, app);
    }
    if app.show_auto_record_settings {
        auto_record_dialog(ctx, app);
    }
    if app.show_import_files {
        import_files_dialog(ctx, app);
    }
    if let Some(idx) = app.edit_name_tool.take() {
        edit_name_dialog(ctx, app, idx);
    }
    if let Some(idx) = app.edit_note_tool.take() {
        edit_note_dialog(ctx, app, idx);
    }
}

// ===== 分类侧栏 =====
fn category_sidebar(ui: &mut egui::Ui, app: &mut App) {
    ui.label(egui::RichText::new("分类导航").strong());
    ui.separator();

    // 全部工具
    let all_selected = app.showing_all;
    if ui.selectable_label(all_selected, "📁 所有工具").clicked() {
        app.showing_all = true;
        app.selected_category = None;
        app.refresh_tools();
    }

    // 主分类
    let categories = app.config.get_categories();
    for (i, cat) in categories.iter().enumerate() {
        let cat_idx = (i + 1) as i64;
        let is_selected = app.selected_category.as_deref() == Some(cat.as_str());
        if ui.selectable_label(is_selected, format!("📁 {}", cat)).clicked() {
            app.showing_all = false;
            app.selected_category = Some(cat.clone());
            app.refresh_tools();
        }

        // 子分类
        let subs = app.config.get_subcategories(cat_idx);
        for sub in subs {
            let full_name = format!("{}/{}", cat, sub);
            let sub_selected = app.selected_category.as_deref() == Some(full_name.as_str());
            let sub_resp = ui.selectable_label(sub_selected, format!("   📂 {}", sub));
            if sub_resp.clicked() {
                app.showing_all = false;
                app.selected_category = Some(full_name);
                app.refresh_tools();
            }
        }
    }

    ui.separator();
    ui.label(egui::RichText::new("功能").strong());

    if ui.button("➕ 分类设置").clicked() {
        app.show_category_settings = true;
    }
    if ui.button("📋 工具记录").clicked() {
        app.show_tools_record = true;
    }
    if ui.button("📦 压缩包管理").clicked() {
        app.show_archive_manager = true;
    }
    if ui.button("⚙️ 自动记录设置").clicked() {
        app.show_auto_record_settings = true;
    }
    if ui.button("❓ 帮助").clicked() {
        app.show_welcome = true;
    }
}

// ===== 工具栏 =====
fn toolbar(ui: &mut egui::Ui, app: &mut App, ctx: &egui::Context) {
    ui.horizontal(|ui| {
        // 显示模式
        ui.label("模式:");
        ui.selectable_value(&mut app.display_mode, DisplayMode::Grid, "图标");
        ui.selectable_value(&mut app.display_mode, DisplayMode::List, "列表");

        ui.separator();

        // 搜索
        ui.label("搜索:");
        let search = ui.add(egui::TextEdit::singleline(&mut app.search_query).desired_width(150.0));
        if search.lost_focus() && !app.search_query.is_empty() {
            app.refresh_tools();
        }
        if ui.button("🔍").clicked() {
            app.refresh_tools();
        }

        ui.separator();

        // 类型筛选
        ui.label("类型:");
        let type_options = ["全部", "可执行文件", "脚本文件", "注册表", "快捷方式", "压缩包", "文档", "其他"];
        ui.menu_button("类型 ▾", |ui| {
            for option in &type_options {
                if ui.selectable_label(app.type_filter == *option, option.to_string()).clicked() {
                    app.type_filter = option.to_string();
                    app.refresh_tools();
                    ui.close_menu();
                }
            }
        });

        ui.separator();

        // 拖放操作
        ui.label("拖放:");
        ui.selectable_value(&mut app.drag_action, DragAction::Copy, "复制");
        ui.selectable_value(&mut app.drag_action, DragAction::Move, "移动");

        ui.separator();

        ui.horizontal(|ui| {
            if ui.button("📂 导入文件").clicked() {
                app.show_import_files = true;
            }
            if ui.button("🗑️ 删除选中").clicked() {
                if !app.current_tools.is_empty() {
                    let tool = app.current_tools[0].clone();
                    app.delete_tool(&tool);
                }
            }
        });
    });
}

// ===== 网格视图 =====
fn grid_view(ui: &mut egui::Ui, app: &mut App, ctx: &egui::Context) {
    if app.current_tools.is_empty() {
        ui.horizontal_centered(|ui| {
            ui.label(egui::RichText::new("暂无工具").weak());
        });
        return;
    }

    let avail_width = ui.available_width();
    let item_width = 130.0;
    let cols = ((avail_width / (item_width + 10.0)).floor() as usize).max(1);

    let mut row: Vec<usize> = Vec::new();
    for i in 0..app.current_tools.len() {
        row.push(i);
        if row.len() >= cols {
            render_grid_row(ui, app, ctx, &row);
            row.clear();
        }
    }
    if !row.is_empty() {
        render_grid_row(ui, app, ctx, &row);
    }
}

fn render_grid_row(ui: &mut egui::Ui, app: &mut App, ctx: &egui::Context, indices: &[usize]) {
    ui.horizontal(|ui| {
        ui.add_space(0.0);
        for &idx in indices {
            let tool = app.current_tools[idx].clone();
            let icon = crate::icons::get_tool_icon(&tool.path, &tool.name, &tool.type_category, &tool.ext);

            let item_resp = ui.horizontal(|ui| {
                ui.set_min_width(120.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new(&icon)
                            .size(32.0)
                            .color(egui::Color32::from_rgb(52, 62, 80)),
                    );
                    ui.label(egui::RichText::new(&tool.name).strong());
                    ui.label(egui::RichText::new(format!("{} {}", tool.size, tool.ext)).weak());
                });
            });

            if item_resp.response.double_clicked() {
                app.run_tool(&tool);
            }
            if item_resp.response.secondary_clicked() {
                app.context_menu_tool = Some(idx);
            }

            // 操作按钮（简化版）
            if app.context_menu_tool == Some(idx) {
                let t = tool.clone();
                ui.horizontal(|ui| {
                    if ui.small_button("▶").clicked() {
                        app.run_tool(&t);
                        app.context_menu_tool = None;
                    }
                    if ui.small_button("📋").clicked() {
                        app.copy_path(&t, ctx);
                        app.context_menu_tool = None;
                    }
                    if ui.small_button("✏️").clicked() {
                        app.edit_name_tool = Some(idx);
                        app.edit_name_value = t.name.clone();
                        app.context_menu_tool = None;
                    }
                    if ui.small_button("📝").clicked() {
                        app.edit_note_tool = Some(idx);
                        app.edit_note_value = t.note.clone();
                        app.context_menu_tool = None;
                    }
                    if ui.small_button("🗑️").clicked() {
                        app.delete_tool(&t);
                        app.context_menu_tool = None;
                    }
                });
            }
        }
    });
}

// ===== 列表视图 =====
fn list_view(ui: &mut egui::Ui, app: &mut App, ctx: &egui::Context) {
    if app.current_tools.is_empty() {
        ui.horizontal_centered(|ui| {
            ui.label(egui::RichText::new("暂无工具").weak());
        });
        return;
    }

    // 表头
    ui.horizontal(|ui| {
        ui.monospace("#");
        ui.monospace("名称");
        ui.monospace("分类");
        ui.monospace("版本");
        ui.monospace("添加时间");
        ui.monospace("类型");
        ui.monospace("备注");
    });
    ui.separator();

    for i in 0..app.current_tools.len() {
        let tool = app.current_tools[i].clone();
        let row_resp = ui.horizontal(|ui| {
            ui.monospace(format!("{:>3}", i + 1));
            ui.monospace(&tool.name);
            ui.monospace(&tool.category);
            ui.monospace(&tool.version);
            ui.monospace(&tool.add_time);
            ui.monospace(&tool.type_category);
            ui.monospace(&tool.note);
        });

        if row_resp.response.double_clicked() {
            let t = tool.clone();
            app.run_tool(&t);
        }

        if row_resp.response.hovered() {
            let t = tool.clone();
            ui.horizontal(|ui| {
                if ui.small_button("▶").clicked() {
                    app.run_tool(&t);
                }
                if ui.small_button("📋").clicked() {
                    app.copy_path(&t, ctx);
                }
                if ui.small_button("✏️").clicked() {
                    app.edit_name_tool = Some(i);
                    app.edit_name_value = t.name.clone();
                }
                if ui.small_button("📝").clicked() {
                    app.edit_note_tool = Some(i);
                    app.edit_note_value = t.note.clone();
                }
                if ui.small_button("🗑️").clicked() {
                    app.delete_tool(&t);
                }
            });
        }
    }
}

// ===== 对话框 =====
fn welcome_dialog(ctx: &egui::Context, app: &mut App) {
    egui::Window::new("欢迎使用便携软件管理箱")
        .default_size([400.0, 300.0])
        .collapsible(false)
        .show(ctx, |ui| {
            ui.label(
                "【快速开始】\n\
                 1. 左侧创建/选择分类\n\
                 2. 将软件文件拖拽到右侧工具面板\n\
                 3. 双击工具可运行\n\
                 4. 右键工具可复制路径/修改标题/编辑备注/删除\n\
                 5. 顶部可切换图标/列表模式",
            );
            ui.horizontal(|ui| {
                if ui.button("关闭").clicked() {
                    app.show_welcome = false;
                }
            });
        });
}

fn category_settings_dialog(ctx: &egui::Context, app: &mut App) {
    let mut new_cat = String::new();
    egui::Window::new("分类设置")
        .default_size([400.0, 350.0])
        .show(ctx, |ui| {
            ui.label(egui::RichText::new("主分类").strong());
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut new_cat);
                if ui.button("添加").clicked() {
                    if !new_cat.is_empty() {
                        app.config.add_main_category(&new_cat);
                        let _ = app.config.save();
                        app.refresh_tools();
                        new_cat.clear();
                    }
                }
            });

            let categories = app.config.get_categories();
            for (i, cat) in categories.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("{}. {}", i + 1, cat));
                    if ui.button("删除").clicked() {
                        app.config.delete_main_category((i + 1) as i64);
                        let _ = app.config.save();
                        app.refresh_tools();
                    }
                });
            }

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("关闭").clicked() {
                    app.show_category_settings = false;
                }
            });
        });
}

fn tools_record_dialog(ctx: &egui::Context, app: &mut App) {
    egui::Window::new("工具添加记录")
        .default_size([600.0, 400.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.monospace("#");
                ui.monospace("名称");
                ui.monospace("分类");
                ui.monospace("版本");
                ui.monospace("添加时间");
                ui.monospace("类型");
                ui.monospace("备注");
            });
            ui.separator();

            let mut idx = 0;
            for (_key, entry) in app.added_record.entries.iter() {
                idx += 1;
                ui.horizontal(|ui| {
                    ui.monospace(format!("{:>3}", idx));
                    ui.monospace(&entry.name);
                    ui.monospace(&entry.category);
                    ui.monospace(&entry.version);
                    ui.monospace(&entry.add_time);
                    ui.monospace(&entry.tool_type);
                    ui.monospace(&entry.note);
                });
            }

            if app.added_record.entries.is_empty() {
                ui.horizontal_centered(|ui| {
                    ui.label(egui::RichText::new("暂无记录").weak());
                });
            }

            ui.horizontal(|ui| {
                if ui.button("关闭").clicked() {
                    app.show_tools_record = false;
                }
            });
        });
}

fn archive_manager_dialog(ctx: &egui::Context, app: &mut App) {
    egui::Window::new("压缩包管理")
        .default_size([800.0, 400.0])
        .show(ctx, |ui| {
            ui.label("扫描所有分类中的压缩包文件");
            ui.separator();

            let archives: Vec<_> = app
                .current_tools
                .iter()
                .filter(|t| t.type_category == "压缩包")
                .collect();

            if archives.is_empty() {
                ui.horizontal_centered(|ui| {
                    ui.label(egui::RichText::new("暂无压缩包").weak());
                });
            } else {
                for tool in archives {
                    ui.horizontal(|ui| {
                        ui.label(format!("{}  ({})", tool.name, tool.size));
                        if ui.button("解压").clicked() {
                            let archive_path = std::path::Path::new(&tool.path);
                            let extract_to = archive_path.parent().unwrap_or(std::path::Path::new("."));
                            match crate::archive::extract_archive(archive_path, extract_to) {
                                Ok(_) => {
                                    app.status_msg = format!("解压完成: {}", tool.name);
                                }
                                Err(e) => {
                                    app.status_msg = format!("解压失败: {}", e);
                                }
                            }
                        }
                    });
                }
            }

            ui.horizontal(|ui| {
                if ui.button("关闭").clicked() {
                    app.show_archive_manager = false;
                }
            });
        });
}

fn auto_record_dialog(ctx: &egui::Context, app: &mut App) {
    egui::Window::new("自动记录设置")
        .default_size([400.0, 250.0])
        .show(ctx, |ui| {
            ui.checkbox(&mut app.auto_record, "启用自动记录");
            let interval = app.config.get_int("General", "scan_interval", 30);
            ui.horizontal(|ui| {
                ui.label(format!("扫描间隔（秒）: {}", interval));
                if ui.button("-").clicked() {
                    let new = (interval - 5).max(5);
                    app.config.set("General", "scan_interval", &new.to_string());
                    let _ = app.config.save();
                }
                if ui.button("+").clicked() {
                    let new = interval + 5;
                    app.config.set("General", "scan_interval", &new.to_string());
                    let _ = app.config.save();
                }
            });

            ui.horizontal(|ui| {
                if ui.button("关闭").clicked() {
                    app.show_auto_record_settings = false;
                }
            });
        });
}

fn edit_name_dialog(ctx: &egui::Context, app: &mut App, tool_idx: usize) {
    let tool_name = if tool_idx < app.current_tools.len() {
        app.current_tools[tool_idx].clone()
    } else {
        return;
    };

    egui::Window::new("修改工具名称")
        .default_size([350.0, 150.0])
        .collapsible(false)
        .show(ctx, |ui| {
            ui.label("输入新名称:");
            ui.text_edit_singleline(&mut app.edit_name_value);
            ui.horizontal(|ui| {
                if ui.button("确定").clicked() {
                    let new_name = app.edit_name_value.clone();
                    app.rename_tool(&tool_name, &new_name);
                    app.edit_name_tool = None;
                }
                if ui.button("取消").clicked() {
                    app.edit_name_tool = None;
                }
            });
        });
}

fn edit_note_dialog(ctx: &egui::Context, app: &mut App, tool_idx: usize) {
    let tool = if tool_idx < app.current_tools.len() {
        app.current_tools[tool_idx].clone()
    } else {
        return;
    };

    egui::Window::new("编辑备注")
        .default_size([400.0, 150.0])
        .collapsible(false)
        .show(ctx, |ui| {
            ui.label("备注:");
            ui.text_edit_singleline(&mut app.edit_note_value);
            ui.horizontal(|ui| {
                if ui.button("确定").clicked() {
                    let new_note = app.edit_note_value.clone();
                    app.edit_note(&tool, &new_note);
                    app.edit_note_tool = None;
                }
                if ui.button("取消").clicked() {
                    app.edit_note_tool = None;
                }
            });
        });
}

/// 文件导入对话框
fn import_files_dialog(ctx: &egui::Context, app: &mut App) {
    egui::Window::new("导入文件")
        .default_size([500.0, 300.0])
        .show(ctx, |ui| {
            ui.label("选择要导入的文件（支持 .exe .zip .rar .7z 等）");
            ui.separator();

            if ui.button("📂 选择文件").clicked() {
                // 使用系统文件对话框
                let files = rfd::FileDialog::new()
                    .set_title("选择文件")
                    .pick_files();

                if let Some(files) = files {
                    let files: Vec<String> = files
                        .into_iter()
                        .map(|p| p.to_string_lossy().to_string())
                        .collect();
                    app.handle_drop(files);
                }
            }

            if ui.button("关闭").clicked() {
                app.show_import_files = false;
            }
        });
}
