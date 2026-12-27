//! 四个模态弹窗：刻录设置、进度/结果、日期归档设置、关于。
//!
//! 不再用多层白卡和重阴影堆叠。FUI 负责居中遮罩、宽度、滚动与开合过渡；本模块只维护
//! 业务弹窗状态，并在打开、切换、关闭时同步 FUI 的对话框状态，让打开与关闭都能走完动画。

use fui::{IconName, Style, Ui};

use super::{brand_mark, capsule_button, info_row};
use crate::app::{Dialog, FulyBurnApp, SPEED_OPTIONS};
use crate::archive::ARCHIVE_FORMAT_PRESETS;
use crate::format::{disc_state_text, format_bytes};
use crate::settings::AppearancePreference;
use crate::theme::Palette;

const SETUP_KEY: &str = "fuly-burn-setup";
const PROGRESS_KEY: &str = "fuly-burn-progress";
const SETTINGS_KEY: &str = "fuly-burn-settings";
const ABOUT_KEY: &str = "fuly-burn-about";

/// 分组小标题：中性线性图标 + 12.5px 半粗文字，避免表单里出现大面积蓝色图标。
fn section_label(ui: &mut Ui<'_>, p: &Palette, icon: IconName, text: &str) {
    ui.row().w_fill().items_center().gap(6).children(|ui| {
        ui.icon(icon).size(14).text_color(p.text_3);
        ui.text(text)
            .text_size(12.5)
            .font_semibold()
            .text_color(p.text_2);
    });
}

/// 语义提示条：语义色底 + 图标 + 正文，圆角与分组底保持同一档次。
fn notice_row(ui: &mut Ui<'_>, color: fui::Color, warning: bool, bg: fui::Color, text: &str) {
    ui.container(
        Style::row()
            .w_fill()
            .items_start()
            .gap(8)
            .px(10)
            .py(9)
            .bg(bg)
            .rounded(10.0),
    )
    .children(|ui| {
        ui.icon(if warning {
            IconName::Warning
        } else {
            IconName::Info
        })
        .size(14)
        .text_color(color);
        ui.text(text).w_fill().text_size(12.5).text_color(color);
    });
}

impl FulyBurnApp {
    // ------------------------------------------------------------------ 弹窗调度

    pub(super) fn draw_dialogs(&mut self, ui: &mut Ui<'_>) {
        let p = crate::theme::palette(&ui.theme());

        // 业务状态决定哪个弹窗“打开”；FUI 的关闭/打开只在状态变化时调用。四个弹窗每帧都
        // 声明一次：已关闭的弹窗没有状态，但 FUI 仍会用它的淡出进度绘制若干帧，直到归零。
        let active = [
            (SETUP_KEY, self.dialog == Dialog::Setup),
            (PROGRESS_KEY, self.dialog == Dialog::Progress),
            (SETTINGS_KEY, self.dialog == Dialog::Settings),
            (ABOUT_KEY, self.dialog == Dialog::About),
        ];
        for (key, is_active) in active {
            if is_active {
                ui.open_dialog(key);
            } else if ui.is_dialog_open(key) {
                ui.close_dialog(key);
            }
        }

        self.draw_setup(ui, &p);
        self.draw_progress(ui, &p);
        self.draw_settings(ui, &p);
        self.draw_about(ui, &p);
    }

    // ------------------------------------------------------------------ 刻录设置

    fn draw_setup(&mut self, ui: &mut Ui<'_>, p: &Palette) {
        let _ = ui.dialog(SETUP_KEY).title("刻录设置").children(|ui| {
            let device = self.selected_device().cloned();
            let disc = self.disc.clone();
            let append_supported = self.session_is_iso();
            let files = self.files.clone();
            let archive_folder = self.archive_folder();

            let device_line = device
                .as_ref()
                .map_or_else(|| "—".to_string(), |d| format!("{}（{}）", d.name, d.path));
            let disc_line = disc.as_ref().map_or_else(
                || "—".to_string(),
                |d| {
                    format!(
                        "{} · {}",
                        d.media_type,
                        disc_state_text(&d.state, append_supported)
                    )
                },
            );
            let content_line =
                format!("{} 项 · {}", files.len(), format_bytes(self.total_bytes()));
            let dest_line = if archive_folder.is_empty() {
                "光盘根目录".to_string()
            } else {
                format!("归档文件夹 {archive_folder}/")
            };

            let foreign = self.foreign_session_fs();
            let need_erase = self.need_erase();
            let can_erase = self.can_erase();
            let disc_files_count = self.disc_files().len();
            let mut notices: Vec<(fui::Color, bool, fui::Color, String)> = Vec::new();
            if !foreign.is_empty() {
                notices.push((
                    p.warning,
                    true,
                    p.warning_soft,
                    format!(
                        "盘上是 {foreign} 格式的数据，不是本工具写入的 ISO 会话，无法续刻；一次性盘需换空白盘，可擦写盘会先擦除后重刻。"
                    ),
                ));
            } else if need_erase && can_erase {
                notices.push((
                    p.danger,
                    true,
                    p.danger_soft,
                    "将先擦除整张盘，数据不保留。".to_string(),
                ));
            } else if need_erase {
                notices.push((
                    p.warning,
                    true,
                    p.warning_soft,
                    "盘上已有数据，一次性盘不能擦除，需勾选续刻。".to_string(),
                ));
            } else if self.options.hide_existing && disc_files_count > 0 && self.options.append {
                notices.push((
                    p.text_2,
                    false,
                    p.preview,
                    format!("{disc_files_count} 项原有内容不再显示。"),
                ));
            } else if !self.options.append {
                notices.push((
                    p.warning,
                    true,
                    p.warning_soft,
                    "全新刻录，完成即封盘。".to_string(),
                ));
            }

            let family_cd = disc.as_ref().is_some_and(|d| d.family == "cd");

            ui.column().w_fill().gap(12).children(|ui| {
                // 本批刻录的摘要：低对比分组底 + 发丝描边，标签/值左右对齐。
                ui.column()
                    .w_fill()
                    .gap(3)
                    .px(14)
                    .py(12)
                    .bg(p.preview)
                    .rounded(10.0)
                    .border(1, p.line_soft)
                    .children(|ui| {
                        info_row(ui, p, "刻录机", &device_line);
                        info_row(ui, p, "光盘", &disc_line);
                        info_row(ui, p, "内容", &content_line);
                        info_row(ui, p, "存放", &dest_line);
                    });

                for (color, warning, bg, text) in &notices {
                    notice_row(ui, *color, *warning, *bg, text);
                }

                // 写入选项
                ui.column()
                    .w_fill()
                    .gap(6)
                    .p(12)
                    .bg(p.preview)
                    .rounded(10.0)
                    .border(1, p.line_soft)
                    .children(|ui| {
                        section_label(ui, p, IconName::Settings, "写入选项");
                        ui.checkbox(&mut self.options.append, "续刻").changed();
                        if disc_files_count > 0 && self.options.append {
                            ui.checkbox(&mut self.options.hide_existing, "隐藏原有内容")
                                .changed();
                            ui.text(format!(
                                "原有 {disc_files_count} 项不在新会话中显示，数据仍保留在盘上"
                            ))
                            .text_size(12.5)
                            .text_color(p.text_3);
                        }
                        if ui
                            .checkbox(&mut self.options.close_disc, "刻完封盘")
                            .disabled(!self.options.append)
                            .changed()
                        {
                            // 选项直接写在 self.options 上，这里不需要额外状态同步。
                        }
                        ui.field("卷标").children(|ui| {
                            ui.text_input(&mut self.options.label)
                                .placeholder("FULY_DISC")
                                .max_length(32);
                        });
                    });

                // 文件系统
                ui.column()
                    .w_fill()
                    .gap(5)
                    .p(12)
                    .bg(p.preview)
                    .rounded(10.0)
                    .border(1, p.line_soft)
                    .children(|ui| {
                        section_label(ui, p, IconName::Archive, "文件系统");
                        ui.checkbox(&mut self.options.iso9660, "ISO9660").changed();
                        ui.checkbox(&mut self.options.joliet, "Joliet").changed();
                        ui.checkbox(&mut self.options.udf, "UDF")
                            .disabled(family_cd)
                            .changed();
                    });

                ui.field("速度").children(|ui| {
                    ui.select(&mut self.options.speed, &SPEED_OPTIONS).w_fill();
                });
                ui.checkbox(&mut self.options.eject, "完成后弹出").changed();

                ui.row()
                    .w_fill()
                    .justify_end()
                    .gap(8)
                    .pt(2)
                    .children(|ui| {
                        let h = ui.theme().control_height;
                        if capsule_button(ui, h, |ui| ui.button("取消").outline().clicked()) {
                            self.close_dialog();
                        }
                        if capsule_button(ui, h, |ui| {
                            ui.button("开始")
                                .icon(IconName::Play)
                                .primary()

                                .disabled(need_erase && !can_erase)
                                .clicked()
                        })
                        {
                            self.do_burn();
                        }
                    });
            });
        });
        if ui.dialog_dismissed(SETUP_KEY) && self.dialog == Dialog::Setup {
            self.dialog = Dialog::None;
        }
    }

    // ------------------------------------------------------------------ 进度 / 结果

    fn draw_progress(&mut self, ui: &mut Ui<'_>, p: &Palette) {
        let _ = ui
            .dialog(PROGRESS_KEY)
            .title(self.progress_title())
            .children(|ui| {
                let subtitle = if !self.burning && !self.result_text.is_empty() {
                    Some(self.result_text.clone())
                } else {
                    None
                };
                let percent = self.percent;
                let phase = self.phase_text();
                let logs = self.logs.clone();
                let burning = self.burning;

                ui.column().w_fill().gap(12).children(|ui| {
                    if let Some(text) = subtitle {
                        ui.container(
                            Style::row()
                                .w_fill()
                                .items_center()
                                .gap(8)
                                .px(12)
                                .py(10)
                                .bg(p.accent_tint)
                                .rounded(10.0),
                        )
                        .children(|ui| {
                            ui.icon(IconName::Check).size(16).text_color(p.accent);
                            ui.text(text)
                                .w_fill()
                                .text_size(13.5)
                                .font_medium()
                                .text_color(p.ink);
                        });
                    }
                    ui.row().w_fill().items_end().gap(10).children(|ui| {
                        let pct = percent
                            .map(|value| format!("{:.0}%", value.round()))
                            .unwrap_or_else(|| "—".to_string());
                        ui.text(pct)
                            .text_size(28.0)
                            .font_bold()
                            .text_color(p.accent);
                        ui.text(phase).text_size(12.5).text_color(p.text_2);
                    });
                    let fraction = if burning && percent.is_none() {
                        None
                    } else {
                        Some((percent.unwrap_or(0.0) / 100.0).clamp(0.0, 1.0))
                    };
                    ui.progress(fraction).w_fill();

                    ui.container(
                        Style::column()
                            .w_fill()
                            .h(180.0)
                            .gap(2)
                            .p(12)
                            .bg(p.preview)
                            .rounded(10.0)
                            .border(1, p.line_soft),
                    )
                    .children(|ui| {
                        ui.scroll().fill().gap(2).children(|ui| {
                            if logs.is_empty() {
                                ui.text("…").text_color(p.text_3);
                            }
                            for line in &logs {
                                ui.text(line.clone())
                                    .text_size(12.0)
                                    .mono()
                                    .text_color(p.text_2);
                            }
                        });
                    });

                    ui.row().w_fill().justify_end().gap(8).pt(2).children(|ui| {
                        let h = ui.theme().control_height;
                        if burning {
                            if capsule_button(ui, h, |ui| {
                                ui.button("取消").icon(IconName::Close).outline().clicked()
                            }) {
                                self.cancel_burning();
                            }
                        } else if capsule_button(ui, h, |ui| {
                            ui.button("关闭").icon(IconName::Check).primary().clicked()
                        }) {
                            self.close_progress();
                        }
                    });
                });
            });
        if ui.dialog_dismissed(PROGRESS_KEY) && self.dialog == Dialog::Progress && !self.burning {
            self.dialog = Dialog::None;
        }
    }

    // ------------------------------------------------------------------ 设置

    fn draw_settings(&mut self, ui: &mut Ui<'_>, p: &Palette) {
        let _ = ui.dialog(SETTINGS_KEY).title("设置").children(|ui| {
            ui.column().w_fill().gap(12).children(|ui| {
                ui.row().w_fill().items_start().gap(8).children(|ui| {
                    ui.icon(IconName::Info).size(15).text_color(p.accent);
                    ui.text("归档文件夹把每次刻录的内容按日期分组，光盘上再多文件也不容易乱。")
                        .w_fill()
                        .text_size(13.0)
                        .text_color(p.text_2);
                });

                ui.column()
                    .w_fill()
                    .gap(8)
                    .p(12)
                    .bg(p.preview)
                    .rounded(10.0)
                    .border(1, p.line_soft)
                    .children(|ui| {
                        ui.checkbox(&mut self.settings_draft.enabled, "按日期自动建文件夹")
                            .changed();
                        ui.text("每次刻录自动把内容放进一个日期文件夹")
                            .text_size(12.5)
                            .text_color(p.text_3);

                        if self.settings_draft.enabled {
                            let error = self.draft_error();
                            let field = ui.field("文件夹名格式");
                            // `.error("")` 仍会画出错误边框，因此只有真实错误时才设置。
                            let field = if error.is_empty() {
                                field
                            } else {
                                field.error(error)
                            };
                            field.children(|ui| {
                                ui.text_input(&mut self.settings_draft.format)
                                    .placeholder("MMDD")
                                    .max_length(32);
                            });
                            ui.text("可用 YYYY 年、YY 两位年、MM 月、DD 日")
                                .text_size(12.5)
                                .text_color(p.text_3);
                            ui.row().w_fill().gap(6).children(|ui| {
                                let current = self.settings_draft.format.trim().to_string();
                                for preset in ARCHIVE_FORMAT_PRESETS {
                                    let active = current == preset;
                                    let button = ui.button(preset).small();
                                    let button = if active {
                                        button.primary()
                                    } else {
                                        button.outline()
                                    };
                                    if button.clicked() {
                                        self.apply_preset(preset);
                                    }
                                }
                            });
                            if let Some((base, choice)) = self.draft_preview() {
                                ui.column()
                                    .w_fill()
                                    .gap(2)
                                    .px(12)
                                    .py(10)
                                    .bg(p.card)
                                    .rounded(10.0)
                                    .border(1, p.line_soft)
                                    .children(|ui| {
                                        ui.row().w_fill().items_center().gap(6).children(|ui| {
                                            ui.icon(IconName::Calendar)
                                                .size(13)
                                                .text_color(p.text_3);
                                            ui.text("今天生成")
                                                .text_size(12.0)
                                                .text_color(p.text_3);
                                        });
                                        ui.text(format!("{}/", choice.name))
                                            .text_size(16.0)
                                            .font_semibold();
                                        if choice.renamed {
                                            ui.text(format!("{base}01 等编号已被占用，已自动顺延"))
                                                .text_size(12.5)
                                                .text_color(p.warning);
                                        } else {
                                            ui.text(format!(
                                                "默认从 {base}01 开始，后续依次为 {base}02…"
                                            ))
                                            .text_size(12.5)
                                            .text_color(p.text_3);
                                        }
                                    });
                            }
                        } else {
                            ui.text("关闭后，内容仍像现在一样直接放在光盘根目录。")
                                .text_size(12.5)
                                .text_color(p.text_3);
                        }
                    });

                ui.column()
                    .w_fill()
                    .gap(8)
                    .p(12)
                    .bg(p.preview)
                    .rounded(10.0)
                    .border(1, p.line_soft)
                    .children(|ui| {
                        ui.row().w_fill().items_center().gap(8).children(|ui| {
                            ui.text("界面主题")
                                .w(64.0)
                                .text_size(13.0)
                                .font_semibold()
                                .text_color(p.ink);
                            ui.text("自动跟随系统，也可固定亮色或暗色")
                                .w_fill()
                                .text_size(12.0)
                                .text_color(p.text_3);
                        });
                        ui.segmented(&mut self.appearance_draft)
                            .large()
                            .w_fill()
                            .aria_label("界面主题")
                            .children(|group| {
                                for (value, label) in [
                                    (AppearancePreference::System, "自动跟随"),
                                    (AppearancePreference::Light, "亮色"),
                                    (AppearancePreference::Dark, "暗色"),
                                ] {
                                    group.item(value, label);
                                }
                            });
                    });

                ui.row()
                    .w_fill()
                    .items_center()
                    .justify_between()
                    .pt(2)
                    .children(|ui| {
                        let h = ui.theme().control_height;
                        if capsule_button(ui, h, |ui| {
                            ui.button("恢复默认")
                                .icon(IconName::RotateCcw)
                                .ghost()
                                .clicked()
                        }) {
                            self.reset_settings_draft();
                        }
                        ui.row().gap(8).children(|ui| {
                            if capsule_button(ui, h, |ui| ui.button("取消").outline().clicked()) {
                                self.close_dialog();
                            }
                            let has_error = !self.draft_error().is_empty();
                            if capsule_button(ui, h, |ui| {
                                ui.button("保存").primary().disabled(has_error).clicked()
                            }) {
                                self.save_settings_draft();
                            }
                        });
                    });
            });
        });
        if ui.dialog_dismissed(SETTINGS_KEY) && self.dialog == Dialog::Settings {
            self.dialog = Dialog::None;
        }
    }

    // ------------------------------------------------------------------ 关于

    fn draw_about(&mut self, ui: &mut Ui<'_>, p: &Palette) {
        let _ = ui.dialog(ABOUT_KEY).title("Fuly刻录").children(|ui| {
            ui.column().w_fill().gap(12).children(|ui| {
                ui.column().w_fill().items_center().gap(20).children(|ui| {
                    brand_mark(ui, 56.0, None);
                    ui.text("Fuly刻录")
                        .text_size(20.0)
                        .font_bold()
                        .text_color(p.ink);
                    ui.text(format!(
                        "v{} · CD / DVD / Blu-ray",
                        env!("CARGO_PKG_VERSION")
                    ))
                    .text_size(13.0)
                    .text_color(p.text_2);
                    ui.text("一款轻量光盘刻录工具，支持国产系统（X86、ARM64）")
                        .text_size(13.0)
                        .text_color(p.text_2);
                    ui.text("跨平台续刻、封盘、擦除，一步到位")
                        .text_size(13.0)
                        .text_color(p.text_2);
                    ui.text("软件基于自研开源项目Fui+Rust开发")
                        .text_size(13.0)
                        .text_color(p.text_2);
                    ui.row().items_center().gap(6).children(|ui| {
                        ui.icon(IconName::Mail).size(14).text_color(p.accent);
                        ui.text("联系方式：ifui@foxmail.com")
                            .text_size(13.0)
                            .text_color(p.accent);
                    });
                });
                ui.row().w_fill().justify_end().pt(2).children(|ui| {
                    let h = ui.theme().control_height;
                    if capsule_button(ui, h, |ui| ui.button("关闭").primary().clicked()) {
                        self.close_dialog();
                    }
                });
            });
        });
        if ui.dialog_dismissed(ABOUT_KEY) && self.dialog == Dialog::About {
            self.dialog = Dialog::None;
        }
    }
}
