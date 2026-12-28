//! 主区：单块白色主面板内的“刻录内容”（待刻录 / 光盘原有列表）和底部操作条。
//!
//! 外层面板、圆角与描边由根布局统一绘制；这里只负责内容、行悬停和发丝分隔，主界面不再
//! 出现第二张浮动卡或投影。

use fui::{IconName, Style, Ui};

use super::{capsule_button, file_glyph, file_kind, status_dot};
use crate::app::FulyBurnApp;
use crate::format::format_bytes;
use crate::theme::Palette;

impl FulyBurnApp {
    pub(super) fn draw_files(&mut self, ui: &mut Ui<'_>, p: &Palette) {
        let files = self.files.clone();
        let burning = self.burning;
        let disc_files = self.disc_files().to_vec();
        let conflicts = self.conflicts();
        let total_bytes = self.total_bytes();
        let hide_existing = self.options.append && self.options.hide_existing;
        let original_limit = ((ui.window_size().1 - 128.0).max(300.0)) / 3.0;

        ui.column().w_fill().fill().gap(0).children(|ui| {
            // 卡片标题 + 项目计数（项目数与合计大小沿用旧口径）。
            ui.row()
                .w_fill()
                .items_center()
                .gap(8)
                .px(22)
                .pt(16)
                .pb(10)
                .children(|ui| {
                    ui.text("刻录内容").text_size(17.0).font_bold();
                    if !files.is_empty() {
                        ui.text(format!(
                            "{} 项 · {}",
                            files.len(),
                            format_bytes(total_bytes)
                        ))
                        .text_size(12.5)
                        .text_color(p.text_3);
                    }
                });

            // 待刻录占用剩余空间；光盘原有单独封顶在右侧面板约 1/3 内。
            // 两个列表都各自滚动，原有数据不依赖是否已添加待刻录内容。
            ui.column().w_fill().fill().gap(1).px(6).children(|ui| {
                ui.row()
                    .w_fill()
                    .items_center()
                    .gap(8)
                    .px(14)
                    .pt(4)
                    .pb(2)
                    .children(|ui| {
                        ui.text("待刻录")
                            .text_size(12.5)
                            .font_semibold()
                            .text_color(p.text_2);
                        ui.text(format!("{} 项", files.len()))
                            .text_size(12.0)
                            .text_color(p.text_3);
                        ui.spacer();
                        if ui
                            .checkbox(&mut self.archive.enabled, "日期归档")
                            .disabled(burning)
                            .tooltip("开启后，新内容会放进按日期命名的文件夹")
                            .changed()
                        {
                            let archive = self.archive.clone();
                            self.save_archive_prefs(archive);
                        }
                        if ui
                            .checkbox(&mut self.options.hide_existing, "隐藏文件")
                            .disabled(burning)
                            .tooltip("续刻时不把光盘原有内容带进新会话")
                            .changed()
                        {
                            self.persist_burn_options();
                        }
                        if ui
                            .button("清空")
                            .ghost()
                            .small()
                            .disabled(burning)
                            .clicked()
                        {
                            self.clear_files();
                        }
                    });

                if files.is_empty() {
                    // 空状态：无边框的轻量拖放区，仍为下方原有数据留出空间。
                    ui.container(
                        Style::column()
                            .w_fill()
                            .fill()
                            .items_center()
                            .justify_center()
                            .gap(8)
                            .px(24)
                            .pb(28),
                    )
                    .children(|ui| {
                        ui.container(
                            Style::row()
                                .size(60.0, 60.0)
                                .items_center()
                                .justify_center()
                                .bg(p.icon_tile)
                                .rounded(14.0),
                        )
                        .children(|ui| {
                            ui.icon(IconName::FolderPlus).size(26).text_color(p.text_3);
                        });
                        ui.text("拖入文件或文件夹").text_size(14.5).font_medium();
                        ui.text("把文件或文件夹拖进窗口即可添加")
                            .text_size(12.5)
                            .text_color(p.text_3);
                    });
                } else {
                    ui.scroll().w_fill().fill().gap(1).pb(8).children(|ui| {
                        for (index, file) in files.iter().enumerate() {
                            let (icon, kind) = file_kind(&file.name, file.is_dir);
                            ui.row()
                                .w_fill()
                                .items_center()
                                .gap(12)
                                .px(14)
                                .py(6)
                                .min_h(48.0)
                                .rounded(8.0)
                                .hover(|s| s.bg(p.row_hover))
                                .children(|ui| {
                                    file_glyph(ui, icon, p, 36.0, 20.0);
                                    ui.column().fill().gap(1).children(|ui| {
                                        ui.text(file.name.clone())
                                            .w_fill()
                                            .truncate()
                                            .text_size(14.0)
                                            .font_medium();
                                        ui.text(kind.clone()).text_size(12.0).text_color(p.text_3);
                                    });
                                    ui.text(if file.is_dir {
                                        "—".to_string()
                                    } else {
                                        format_bytes(file.size)
                                    })
                                    .text_size(12.5)
                                    .text_color(p.text_2);
                                    if ui
                                        .button("移除")
                                        .icon(IconName::Trash)
                                        .icon_only()
                                        .tooltip("移除")
                                        .ghost()
                                        .small()
                                        .disabled(burning)
                                        .clicked()
                                    {
                                        self.remove_file(index);
                                    }
                                });
                        }
                    });
                }
            });

            // ------------------------------------------------------ 光盘原有
            if !disc_files.is_empty() {
                let conflict_height = if conflicts.is_empty() { 0.0 } else { 26.0 };
                let rows_height = disc_files.len() as f32 * 49.0 + 12.0;
                let original_height = (34.0 + conflict_height + rows_height).min(original_limit);
                ui.column()
                    .w_fill()
                    .h(original_height)
                    .gap(0)
                    .px(6)
                    .children(|ui| {
                        ui.row()
                            .w_fill()
                            .items_center()
                            .gap(6)
                            .px(12)
                            .pt(12)
                            .pb(4)
                            .children(|ui| {
                                ui.icon(IconName::Archive).size(14).text_color(p.text_3);
                                ui.text("光盘原有")
                                    .text_size(12.5)
                                    .font_semibold()
                                    .text_color(p.text_2);
                                ui.text(format!("{} 项", disc_files.len()))
                                    .text_size(12.0)
                                    .text_color(p.text_3);
                                if hide_existing {
                                    ui.text("不写入新会话").text_size(12.0).text_color(p.text_3);
                                }
                            });

                        if !conflicts.is_empty() {
                            ui.row()
                                .w_fill()
                                .items_center()
                                .gap(6)
                                .px(14)
                                .pb(4)
                                .children(|ui| {
                                    ui.icon(IconName::Alert).size(14).text_color(p.warning);
                                    ui.text(format!("{} 项同名，刻录后替换原有", conflicts.len()))
                                        .text_size(12.5)
                                        .text_color(p.warning);
                                });
                        }

                        ui.scroll().w_fill().fill().gap(1).children(|ui| {
                            for name in &disc_files {
                                let display = name.trim_end_matches('/');
                                let is_dir = name.ends_with('/');
                                ui.row()
                                    .w_fill()
                                    .items_center()
                                    .gap(12)
                                    .px(14)
                                    .py(6)
                                    .min_h(48.0)
                                    .rounded(8.0)
                                    .hover(|s| s.bg(p.row_hover))
                                    .children(|ui| {
                                        file_glyph(
                                            ui,
                                            if is_dir {
                                                IconName::Folder
                                            } else {
                                                IconName::File
                                            },
                                            p,
                                            36.0,
                                            20.0,
                                        );
                                        ui.text(display.to_string())
                                            .w_fill()
                                            .truncate()
                                            .text_size(12.5)
                                            .text_color(p.text_2);
                                    });
                            }
                        });
                    });
            }
        });
    }

    pub(super) fn draw_action_bar(&mut self, ui: &mut Ui<'_>, p: &Palette) {
        let burning = self.burning;
        let button_height = ui.theme().control_height_lg;
        let can_burn = self.can_burn();
        let reason = self.burn_block_reason();
        let capacity = self.capacity_text();
        let blocked_reason = if burning { String::new() } else { reason };
        let status = if burning {
            format!("{} · {}", self.progress_title(), self.phase_text())
        } else {
            "支持续刻、封盘与擦除".to_string()
        };
        let (dot, status_color) = if burning {
            (p.accent, p.text_2)
        } else if blocked_reason.is_empty() {
            (p.success_dot, p.text_2)
        } else {
            (p.danger, p.danger)
        };

        ui.row()
            .w_fill()
            .items_center()
            .gap(16)
            .px(24)
            .pt(14)
            .pb(18)
            .children(|ui| {
                ui.column().fill().gap(2).children(|ui| {
                    ui.text(capacity.clone()).text_size(14.0);
                    if !blocked_reason.is_empty() {
                        ui.row().w_fill().items_center().gap(6).children(|ui| {
                            status_dot(ui, 6.0, p.danger, false);
                            ui.text(blocked_reason.clone())
                                .text_size(12.5)
                                .font_medium()
                                .text_color(p.danger);
                        });
                    } else {
                        ui.row().w_fill().items_center().gap(6).children(|ui| {
                            status_dot(ui, 6.0, dot, false);
                            ui.text(status.clone())
                                .text_size(12.5)
                                .text_color(status_color);
                        });
                    }
                });
                if burning {
                    if capsule_button(ui, button_height, |ui| {
                        ui.button("取消")
                            .outline()
                            .large()
                            .icon(IconName::Close)
                            .clicked()
                    }) {
                        self.cancel_burning();
                    }
                } else {
                    let tooltip = if blocked_reason.is_empty() {
                        "开始刻录".to_string()
                    } else {
                        blocked_reason.clone()
                    };
                    let start_clicked = capsule_button(ui, button_height, |ui| {
                        ui.button("开始刻录")
                            .primary()
                            .large()
                            .icon(IconName::Play)
                            .disabled(!can_burn)
                            .tooltip(tooltip)
                            .clicked()
                    });
                    if start_clicked {
                        self.open_setup();
                    }
                }
            });
    }
}
