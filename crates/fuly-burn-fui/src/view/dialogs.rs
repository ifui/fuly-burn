//! 四个模态弹窗：刻录设置、进度/结果、日期归档设置、关于。
//!
//! 逻辑、文案和可访问标签与旧 Vue 界面一致；这里只重新组织了视觉层次（卡片、图标、
//! 终端风日志框）。FUI 负责居中遮罩、对话框宽度和内容滚动，视图不自行定位。

use fui::{Color, IconName, Rect, Ui};

use super::info_row;
use crate::app::{Dialog, FulyBurnApp, SPEED_OPTIONS};
use crate::archive::ARCHIVE_FORMAT_PRESETS;
use crate::format::{format_bytes, state_text};
use crate::theme::Palette;

/// 小标题：图标 + 文字。
fn section_label(ui: &mut Ui<'_>, icon: IconName, text: &str, accent: Color) {
    ui.row().w_fill().items_center().gap(6).children(|ui| {
        ui.icon(icon).size(13).text_color(accent);
        ui.text(text).text_sm().font_semibold().muted();
    });
}

/// 提示行：按 `warning` 选择三角形或信息图标。
fn notice_row(ui: &mut Ui<'_>, color: Color, warning: bool, text: &str) {
    ui.row().w_fill().items_start().gap(6).children(|ui| {
        ui.icon(if warning {
            IconName::Warning
        } else {
            IconName::Info
        })
        .size(14)
        .text_color(color);
        ui.text(text).text_sm().text_color(color);
    });
}

impl FulyBurnApp {
    // ------------------------------------------------------------------ 弹窗调度

    pub(super) fn draw_dialogs(&mut self, ui: &mut Ui<'_>) {
        let p = crate::theme::palette(&ui.theme());
        match self.dialog {
            Dialog::None => {}
            Dialog::Setup => self.draw_setup(ui, &p),
            Dialog::Progress => self.draw_progress(ui, &p),
            Dialog::Settings => self.draw_settings(ui, &p),
            Dialog::About => self.draw_about(ui, &p),
        }
    }

    // ------------------------------------------------------------------ 刻录设置

    fn draw_setup(&mut self, ui: &mut Ui<'_>, p: &Palette) {
        const KEY: &str = "fuly-burn-setup";
        let theme = ui.theme();
        let accent = theme.accent;
        let device = self.selected_device().cloned();
        let disc = self.disc.clone();
        let files = self.files.clone();
        let archive_folder = self.archive_folder();

        let device_line = device
            .as_ref()
            .map_or_else(|| "—".to_string(), |d| format!("{}（{}）", d.name, d.path));
        let disc_line = disc.as_ref().map_or_else(
            || "—".to_string(),
            |d| format!("{} · {}", d.media_type, state_text(&d.state)),
        );
        let content_line = format!("{} 项 · {}", files.len(), format_bytes(self.total_bytes()));
        let dest_line = if archive_folder.is_empty() {
            "光盘根目录".to_string()
        } else {
            format!("归档文件夹 {archive_folder}/")
        };

        let foreign = self.foreign_session_fs();
        let need_erase = self.need_erase();
        let can_erase = self.can_erase();
        let hidden_count = self.hidden.len();
        let mut notices: Vec<(Color, bool, String)> = Vec::new();
        if !foreign.is_empty() {
            notices.push((
                theme.warning,
                true,
                format!(
                    "盘上是 {foreign} 格式的数据，不是本工具写入的 ISO 会话，无法续刻；一次性盘需换空白盘，可擦写盘会先擦除后重刻。"
                ),
            ));
        } else if need_erase && can_erase {
            notices.push((
                theme.danger,
                true,
                "将先擦除整张盘，数据不保留。".to_string(),
            ));
        } else if need_erase {
            notices.push((
                theme.warning,
                true,
                "盘上已有数据，一次性盘不能擦除，需勾选续刻。".to_string(),
            ));
        } else if hidden_count > 0 && self.options.append {
            notices.push((
                theme.muted_foreground,
                false,
                format!("{hidden_count} 项原有内容不再显示。"),
            ));
        } else if !self.options.append {
            notices.push((theme.warning, true, "全新刻录，完成即封盘。".to_string()));
        }

        let mut hide_all = self.all_existing_hidden();
        let disc_files_count = self.disc_files().len();
        let family_cd = disc.as_ref().is_some_and(|d| d.family == "cd");

        ui.open_dialog(KEY);
        let _ = ui.dialog(KEY).title("刻录设置").children(|ui| {
            ui.column().w_fill().gap(10).children(|ui| {
                // 本批刻录的摘要
                ui.column()
                    .w_fill()
                    .gap(4)
                    .p(12)
                    .bg(p.inner)
                    .rounded_lg()
                    .border(1, p.border)
                    .children(|ui| {
                        info_row(ui, "刻录机", &device_line);
                        info_row(ui, "光盘", &disc_line);
                        info_row(ui, "内容", &content_line);
                        info_row(ui, "存放", &dest_line);
                    });

                for (color, warning, text) in &notices {
                    notice_row(ui, *color, *warning, text);
                }

                // 写入选项
                ui.column()
                    .w_fill()
                    .gap(8)
                    .p(12)
                    .bg(p.card)
                    .rounded_lg()
                    .border(1, p.row_border)
                    .children(|ui| {
                        section_label(ui, IconName::Settings, "写入选项", accent);
                        ui.checkbox(&mut self.options.append, "续刻").changed();
                        if disc_files_count > 0 && self.options.append {
                            if ui.checkbox(&mut hide_all, "隐藏原有内容").changed() {
                                self.set_all_existing_hidden(hide_all);
                            }
                            ui.text(format!(
                                "原有 {disc_files_count} 项不在新会话中显示，数据仍保留在盘上"
                            ))
                            .text_sm()
                            .muted();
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
                    .gap(6)
                    .p(12)
                    .bg(p.card)
                    .rounded_lg()
                    .border(1, p.row_border)
                    .children(|ui| {
                        section_label(ui, IconName::Archive, "文件系统", accent);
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

                ui.row().w_fill().justify_end().gap(8).children(|ui| {
                    if ui.button("取消").icon(IconName::Close).outline().clicked() {
                        self.close_dialog();
                    }
                    if ui
                        .button("开始")
                        .icon(IconName::Play)
                        .primary()
                        .disabled(need_erase && !can_erase)
                        .clicked()
                    {
                        self.do_burn();
                    }
                });
            });
        });
        if ui.dialog_dismissed(KEY) {
            self.dialog = Dialog::None;
        }
    }

    // ------------------------------------------------------------------ 进度 / 结果

    fn draw_progress(&mut self, ui: &mut Ui<'_>, p: &Palette) {
        const KEY: &str = "fuly-burn-progress";
        let accent = ui.theme().accent;
        let title = self.progress_title();
        let subtitle = if !self.burning && !self.result_text.is_empty() {
            Some(self.result_text.clone())
        } else {
            None
        };
        let percent = self.percent;
        let phase = self.phase_text();
        let logs = self.logs.clone();
        let burning = self.burning;
        let log_text = p.log_text;
        let log_bg = p.log_bg;
        let log_border = p.log_border;

        ui.open_dialog(KEY);
        let _ = ui.dialog(KEY).title(title).children(|ui| {
            ui.column().w_fill().gap(10).children(|ui| {
                if let Some(text) = subtitle {
                    ui.container(
                        fui::Style::column()
                            .w_fill()
                            .p(10)
                            .bg(p.accent_soft)
                            .rounded(10.0)
                            .border(1, p.accent_border),
                    )
                    .children(|ui| {
                        ui.text(text);
                    });
                }
                ui.row().w_fill().items_end().gap(10).children(|ui| {
                    let pct = percent
                        .map(|value| format!("{:.0}%", value.round()))
                        .unwrap_or_else(|| "—".to_string());
                    ui.text(pct)
                        .text_size(32)
                        .font_semibold()
                        .text_color(accent);
                    ui.text(phase).text_sm().muted();
                });
                let fraction = if burning && percent.is_none() {
                    None
                } else {
                    Some((percent.unwrap_or(0.0) / 100.0).clamp(0.0, 1.0))
                };
                ui.progress(fraction).w_fill();

                ui.container(
                    fui::Style::column()
                        .w_fill()
                        .h(190)
                        .gap(2)
                        .p(10)
                        .bg(log_bg)
                        .rounded(12.0)
                        .border(1, log_border),
                )
                .children(|ui| {
                    ui.scroll().fill().gap(2).children(|ui| {
                        if logs.is_empty() {
                            ui.text("…").text_color(log_text.alpha(0.55));
                        }
                        for line in &logs {
                            ui.text(line.clone()).text_sm().mono().text_color(log_text);
                        }
                    });
                });

                ui.row().w_fill().justify_end().gap(8).children(|ui| {
                    if burning {
                        if ui.button("取消").icon(IconName::Stop).danger().clicked() {
                            self.cancel_burning();
                        }
                    } else if ui.button("关闭").icon(IconName::Check).primary().clicked() {
                        self.close_progress();
                    }
                });
            });
        });
        if ui.dialog_dismissed(KEY) && !burning {
            self.dialog = Dialog::None;
        }
    }

    // ------------------------------------------------------------------ 设置

    fn draw_settings(&mut self, ui: &mut Ui<'_>, p: &Palette) {
        const KEY: &str = "fuly-burn-settings";
        let theme = ui.theme();
        let accent = theme.accent;
        ui.open_dialog(KEY);
        let _ = ui.dialog(KEY).title("设置").children(|ui| {
            ui.column().w_fill().gap(10).children(|ui| {
                ui.row().w_fill().items_start().gap(8).children(|ui| {
                    ui.icon(IconName::Info).size(15).text_color(accent);
                    ui.text("归档文件夹把每次刻录的内容按日期分组，光盘上再多文件也不容易乱。")
                        .text_sm()
                        .muted();
                });

                ui.column()
                    .w_fill()
                    .gap(10)
                    .p(12)
                    .bg(p.card)
                    .rounded_lg()
                    .border(1, p.row_border)
                    .children(|ui| {
                        ui.checkbox(&mut self.settings_draft.enabled, "按日期自动建文件夹").changed();
                        ui.text("每次刻录把全部内容放进一个日期文件夹；按日期和两位编号命名，如 122301、122302…")
                            .text_sm()
                            .muted();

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
                            ui.text("可用 YYYY 年、YY 两位年、MM 月、DD 日，其他文字原样保留。")
                                .text_sm()
                                .muted();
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
                                    .p(12)
                                    .bg(p.inner)
                                    .rounded_lg()
                                    .border(1, p.border)
                                    .children(|ui| {
                                        ui.row().w_fill().items_center().gap(6).children(|ui| {
                                            ui.icon(IconName::Calendar)
                                                .size(13)
                                                .text_color(accent);
                                            ui.text("今天生成").text_sm().muted();
                                        });
                                        ui.text(format!("{}/", choice.name))
                                            .text_size(16)
                                            .font_semibold();
                                        if choice.renamed {
                                            ui.text(format!(
                                                "{base}01 等编号已被占用，已自动顺延"
                                            ))
                                            .text_sm()
                                            .text_color(theme.warning);
                                        } else {
                                            ui.text(format!(
                                                "默认从 {base}01 开始，后续依次为 {base}02…"
                                            ))
                                            .text_sm()
                                            .muted();
                                        }
                                    });
                            }
                        } else {
                            ui.text("关闭后，内容仍像现在一样直接放在光盘根目录。")
                                .text_sm()
                                .muted();
                        }
                    });

                ui.row().w_fill().items_center().justify_between().children(|ui| {
                    if ui
                        .button("恢复默认")
                        .icon(IconName::RotateCcw)
                        .ghost()
                        .clicked()
                    {
                        self.reset_settings_draft();
                    }
                    ui.row().gap(8).children(|ui| {
                        if ui.button("取消").outline().clicked() {
                            self.close_dialog();
                        }
                        let has_error = !self.draft_error().is_empty();
                        if ui.button("保存").primary().disabled(has_error).clicked() {
                            self.save_settings_draft();
                        }
                    });
                });
            });
        });
        if ui.dialog_dismissed(KEY) {
            self.dialog = Dialog::None;
        }
    }

    // ------------------------------------------------------------------ 关于

    fn draw_about(&mut self, ui: &mut Ui<'_>, p: &Palette) {
        const KEY: &str = "fuly-burn-about";
        let accent = ui.theme().accent;
        ui.open_dialog(KEY);
        let _ = ui.dialog(KEY).title("fuly刻录").children(|ui| {
            ui.column().w_fill().gap(8).children(|ui| {
                ui.column().w_fill().items_center().gap(8).children(|ui| {
                    brand_art(ui, accent);
                    ui.text(format!("v{} · CD / DVD / Blu-ray", env!("CARGO_PKG_VERSION")))
                        .muted();
                    ui.text("为 Windows 与 Linux 打造的轻量光盘刻录工具，支持国产系统（X86、ARM64）。跨平台续刻、封盘、擦除，一步到位。");
                    ui.row().items_center().gap(6).children(|ui| {
                        ui.icon(IconName::Mail)
                            .size(13)
                            .text_color(accent);
                        ui.text("联系我们：ifui@foxmail.com").text_sm().muted();
                    });
                    ui.badge("CPU 自绘 · 无 WebView · 不收集数据").primary();
                });
                ui.row().w_fill().justify_end().children(|ui| {
                    if ui.button("关闭").primary().clicked() {
                        self.close_dialog();
                    }
                });
            });
        });
        if ui.dialog_dismissed(KEY) {
            self.dialog = Dialog::None;
        }
        let _ = p;
    }
}

/// 关于页的圆角品牌标（与标题栏的小标记同一套形状）。
fn brand_art(ui: &mut Ui<'_>, accent: Color) {
    let light = Color::hex(0xffffff);
    ui.canvas(64.0, 64.0).paint(move |c| {
        let (w, h) = c.size();
        let side = w.min(h);
        let x = (w - side) * 0.5;
        let y = (h - side) * 0.5;
        c.rounded(Rect::new(x, y, side, side), side * 0.30, accent);
        let center = (w * 0.5, h * 0.5);
        c.circle(center, side * 0.31, side * 0.075, light.alpha(0.92));
        c.circle(center, side * 0.215, side * 0.032, light.alpha(0.60));
        c.circle(center, side * 0.11, side * 0.065, light.alpha(0.80));
        c.circle(center, side * 0.036, side * 0.07, light);
    });
}
