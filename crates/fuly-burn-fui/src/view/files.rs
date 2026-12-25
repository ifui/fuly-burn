//! 主区：待刻录文件列表、光盘原有内容管理和底部操作栏。

use fui::{IconName, Style, Ui};

use super::{file_icon, icon_tile};
use crate::app::FulyBurnApp;
use crate::format::format_bytes;
use crate::theme::Palette;

impl FulyBurnApp {
    pub(super) fn draw_files(&mut self, ui: &mut Ui<'_>, p: &Palette) {
        let theme = ui.theme();
        let accent = theme.accent;
        let files = self.files.clone();
        let burning = self.burning;
        let archive_folder = self.archive_folder();
        let archive_renamed = self.archive_renamed();
        let archive_base = self.archive_base();
        let disc_files = self.disc_files().to_vec();
        let hidden = self.hidden.clone();
        let conflicts = self.conflicts();
        let total_bytes = self.total_bytes();

        ui.column().fill().gap(10).children(|ui| {
            // 标题行
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                ui.icon(IconName::Files).size(22).text_color(accent);
                ui.text("刻录内容").text_size(22).font_semibold();
                if !files.is_empty() {
                    ui.text(format!(
                        "{} 项 · {}",
                        files.len(),
                        format_bytes(total_bytes)
                    ))
                    .text_sm()
                    .muted();
                    ui.spacer();
                    if ui
                        .button("清空")
                        .icon(IconName::Trash)
                        .ghost()
                        .small()
                        .disabled(burning)
                        .clicked()
                    {
                        self.clear_files();
                    }
                }
            });

            // 空状态：一个大号拖放区
            if files.is_empty() {
                ui.container(
                    Style::column()
                        .fill()
                        .items_center()
                        .justify_center()
                        .gap(10)
                        .p(24)
                        .bg(p.drop_bg)
                        .rounded(14.0)
                        .border(1, p.border)
                        .border_dashed(),
                )
                .children(|ui| {
                    ui.container(
                        Style::column()
                            .size(72.0, 72.0)
                            .items_center()
                            .justify_center()
                            .bg(p.accent_soft)
                            .rounded(36.0),
                    )
                    .children(|ui| {
                        ui.icon(IconName::FolderPlus).size(30).text_color(accent);
                    });
                    ui.text("拖入文件或文件夹").font_medium();
                    ui.text("把文件或文件夹拖进窗口即可添加").text_sm().muted();
                });
                return;
            }

            // 按日期归档的文件夹名提示
            if !archive_folder.is_empty() {
                ui.column()
                    .w_fill()
                    .gap(4)
                    .p(10)
                    .bg(p.accent_soft)
                    .rounded_md()
                    .border(1, p.accent_border)
                    .children(|ui| {
                        ui.row().w_fill().items_center().gap(8).children(|ui| {
                            ui.icon(IconName::Folder).size(16).text_color(accent);
                            ui.text(format!("{archive_folder}/")).font_medium();
                            ui.badge("日期归档").primary();
                            ui.spacer();
                            if ui
                                .button("更改设置")
                                .link()
                                .small()
                                .disabled(burning)
                                .clicked()
                            {
                                self.open_settings();
                            }
                        });
                        if archive_renamed {
                            ui.text(format!("{archive_base}01 等编号已被占用，已顺延"))
                                .text_sm()
                                .muted();
                        }
                    });
            }

            // 列表
            ui.scroll().fill().gap(6).pr(2).children(|ui| {
                // 新增内容
                for (index, file) in files.iter().enumerate() {
                    ui.row()
                        .w_fill()
                        .items_center()
                        .gap(10)
                        .p(10)
                        .bg(p.row)
                        .rounded_md()
                        .border(1, p.row_border)
                        .children(|ui| {
                            icon_tile(ui, file_icon(&file.name, file.is_dir), p, 36.0);
                            ui.column().fill().gap(1).children(|ui| {
                                ui.text(file.name.clone()).font_medium();
                                ui.text(file.path.clone()).text_sm().muted();
                            });
                            ui.text(if file.is_dir {
                                "文件夹".to_string()
                            } else {
                                format_bytes(file.size)
                            })
                            .text_sm()
                            .muted();
                            if ui
                                .button("移除")
                                .icon(IconName::Trash)
                                .ghost()
                                .small()
                                .disabled(burning)
                                .clicked()
                            {
                                self.remove_file(index);
                            }
                        });
                }

                // 光盘原有内容
                if !disc_files.is_empty() {
                    let all_hidden = disc_files.iter().all(|name| hidden.contains(name));
                    let hidden_count = disc_files
                        .iter()
                        .filter(|name| hidden.contains(*name))
                        .count();
                    ui.column()
                        .w_fill()
                        .gap(6)
                        .p(10)
                        .bg(p.inner)
                        .rounded_lg()
                        .border(1, p.border)
                        .children(|ui| {
                            ui.row().w_fill().items_center().gap(8).children(|ui| {
                                ui.icon(IconName::Archive).size(16).text_color(accent);
                                ui.text("光盘原有").text_sm().font_semibold().muted();
                                if hidden_count > 0 {
                                    ui.text(format!("已隐藏 {hidden_count}")).text_sm().muted();
                                }
                                ui.spacer();
                                if ui
                                    .button(if all_hidden {
                                        "全部恢复"
                                    } else {
                                        "全部隐藏"
                                    })
                                    .ghost()
                                    .small()
                                    .disabled(burning)
                                    .clicked()
                                {
                                    self.set_all_existing_hidden(!all_hidden);
                                }
                            });
                            if !conflicts.is_empty() {
                                ui.row().w_fill().items_center().gap(6).children(|ui| {
                                    ui.icon(IconName::Alert).size(14).text_color(theme.warning);
                                    ui.text(format!("{} 项同名，刻录后替换原有", conflicts.len()))
                                        .text_sm()
                                        .text_color(theme.warning);
                                });
                            }
                            for name in &disc_files {
                                let is_hidden = hidden.contains(name);
                                let display = name.trim_end_matches('/');
                                let is_dir = name.ends_with('/');
                                ui.row()
                                    .w_fill()
                                    .items_center()
                                    .gap(8)
                                    .px(8)
                                    .py(5)
                                    .bg(p.row)
                                    .rounded_md()
                                    .children(|ui| {
                                        icon_tile(ui, file_icon(display, is_dir), p, 26.0);
                                        ui.text(if is_hidden {
                                            format!("{display}（已隐藏）")
                                        } else {
                                            display.to_string()
                                        })
                                        .w_fill()
                                        .text_sm()
                                        .muted();
                                        if ui
                                            .button(if is_hidden { "恢复" } else { "隐藏" })
                                            .icon(if is_hidden {
                                                IconName::Eye
                                            } else {
                                                IconName::EyeOff
                                            })
                                            .ghost()
                                            .small()
                                            .disabled(burning)
                                            .clicked()
                                        {
                                            self.toggle_hide(name);
                                        }
                                    });
                            }
                        });
                }
            });
        });
    }

    pub(super) fn draw_action_bar(&mut self, ui: &mut Ui<'_>, p: &Palette) {
        let theme = ui.theme();
        let burning = self.burning;
        let can_burn = self.can_burn();
        let reason = self.burn_block_reason();
        let capacity = self.capacity_text();
        let blocked_reason = if burning { String::new() } else { reason };
        let status = if burning {
            format!("{} · {}", self.progress_title(), self.phase_text())
        } else {
            "支持续刻、封盘与擦除".to_string()
        };

        ui.row()
            .w_fill()
            .items_center()
            .gap(12)
            .p(12)
            .pl(16)
            .bg(p.card)
            .rounded_lg()
            .border(1, p.border)
            .shadow(12, 3, p.shadow)
            .children(|ui| {
                ui.column().fill().gap(2).children(|ui| {
                    ui.text(capacity).font_medium();
                    if !blocked_reason.is_empty() {
                        ui.row().w_fill().items_center().gap(6).children(|ui| {
                            ui.icon(IconName::Warning).size(13).text_color(theme.danger);
                            ui.text(blocked_reason.clone())
                                .text_sm()
                                .text_color(theme.danger);
                        });
                    } else {
                        ui.text(status.clone()).text_sm().muted();
                    }
                });
                if burning {
                    if ui.button("取消").danger().icon(IconName::Stop).clicked() {
                        self.cancel_burning();
                    }
                } else if ui
                    .button("开始刻录")
                    .primary()
                    .icon(IconName::Play)
                    .disabled(!can_burn)
                    .clicked()
                {
                    self.open_setup();
                }
            });
    }
}
