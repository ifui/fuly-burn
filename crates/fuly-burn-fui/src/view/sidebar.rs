//! 左侧栏：刻录机选择、光盘信息卡、权限提示和设置/关于入口。

use fui::{Color, IconName, Rect, Ui};

use super::info_row;
use crate::app::{Dialog, FulyBurnApp};
use crate::format::{format_bytes, state_text};
use crate::theme::Palette;

impl FulyBurnApp {
    pub(super) fn draw_sidebar(&mut self, ui: &mut Ui<'_>, p: &Palette) {
        let theme = ui.theme();
        let devices = self.devices.clone();
        let selected_id = self.selected_id.clone();
        let disc = self.disc.clone();
        let disc_loading = self.disc_loading;
        let busy = self.busy;
        let privileges = self.privileges.clone();
        let device = self.selected_device().cloned();
        let accent = theme.accent;

        ui.column()
            .w(292)
            .h_fill()
            .p(12)
            .gap(10)
            .bg(p.glass_side)
            .rounded_lg()
            .border(1, p.border)
            .shadow(16, 4, p.shadow)
            .children(|ui| {
                // 刻录机标题 + 弹出/刷新
                let can_eject = disc.as_ref().is_some_and(|d| d.present) && !busy && !disc_loading;
                ui.row().w_fill().items_center().gap(4).children(|ui| {
                    ui.icon(IconName::HardDrive).size(15).text_color(accent);
                    ui.text("刻录机").text_sm().font_semibold().muted();
                    ui.spacer();
                    if ui
                        .button("弹出光盘")
                        .icon(IconName::Upload)
                        .ghost()
                        .small()
                        .disabled(!can_eject)
                        .clicked()
                    {
                        self.eject_disc();
                    }
                    if ui
                        .button("刷新")
                        .icon(IconName::Refresh)
                        .ghost()
                        .small()
                        .disabled(busy || disc_loading)
                        .clicked()
                    {
                        self.refresh_devices();
                    }
                });

                // 设备列表
                if busy && devices.is_empty() {
                    ui.row().w_fill().gap(8).items_center().children(|ui| {
                        ui.spinner().size(14);
                        ui.text("扫描中").text_sm().muted();
                    });
                } else if devices.is_empty() {
                    ui.column()
                        .w_fill()
                        .items_center()
                        .gap(6)
                        .p(14)
                        .bg(p.card)
                        .rounded_md()
                        .border(1, p.row_border)
                        .children(|ui| {
                            ui.icon(IconName::HardDrive)
                                .size(26)
                                .text_color(theme.muted_foreground);
                            ui.text("未发现刻录机").muted();
                        });
                } else {
                    for dev in &devices {
                        let selected = dev.id == selected_id;
                        let button = ui
                            .button(dev.name.clone())
                            .w_fill()
                            .small()
                            .icon(IconName::HardDrive);
                        let button = if selected {
                            button.primary()
                        } else {
                            button.outline()
                        };
                        if button.clicked() && !selected {
                            self.select_device(&dev.id);
                        }
                    }
                }

                // 光盘状态
                if disc_loading {
                    ui.row().w_fill().gap(8).items_center().children(|ui| {
                        ui.spinner().size(14);
                        ui.text("读取光盘中").text_sm().muted();
                    });
                } else if let Some(current) = &disc {
                    ui.column()
                        .w_fill()
                        .gap(8)
                        .p(12)
                        .bg(p.card)
                        .rounded_lg()
                        .border(1, p.border)
                        .shadow(10, 2, p.shadow)
                        .children(|ui| {
                            // 光盘卡头部：自绘光盘图形 + 介质类型 / 卷标 + 状态徽标
                            ui.row().w_fill().items_center().gap(10).children(|ui| {
                                disc_art(ui, p.accent_soft, accent, 42.0);
                                ui.column().fill().gap(0).children(|ui| {
                                    if !current.media_type.is_empty() {
                                        ui.text(current.media_type.clone())
                                            .text_size(15)
                                            .font_semibold();
                                    }
                                    let subtitle = if current.label.is_empty() {
                                        "未命名卷标".to_string()
                                    } else {
                                        current.label.clone()
                                    };
                                    ui.text(subtitle).text_sm().muted();
                                });
                                match current.state.as_str() {
                                    "appendable" => {
                                        ui.badge(state_text(&current.state)).success();
                                    }
                                    "closed" => {
                                        ui.badge(state_text(&current.state)).warning();
                                    }
                                    "unknown" => {
                                        ui.badge(state_text(&current.state)).danger();
                                    }
                                    _ => {
                                        ui.badge(state_text(&current.state));
                                    }
                                }
                            });

                            // 信息行
                            ui.column()
                                .w_fill()
                                .gap(3)
                                .p(10)
                                .bg(p.inner)
                                .rounded_md()
                                .children(|ui| {
                                    if !current.fs.is_empty() {
                                        info_row(ui, "格式", &current.fs);
                                    }
                                    info_row(ui, "状态", state_text(&current.state));
                                    info_row(ui, "会话", &current.sessions.to_string());
                                    info_row(
                                        ui,
                                        "卷标",
                                        if current.label.is_empty() {
                                            "—"
                                        } else {
                                            &current.label
                                        },
                                    );
                                    info_row(ui, "容量", &format_bytes(current.capacity_bytes));
                                    info_row(ui, "已用", &format_bytes(current.used_bytes));
                                    info_row(
                                        ui,
                                        "可擦写",
                                        if current.rewritable { "是" } else { "否" },
                                    );
                                    if let Some(selected) = &device {
                                        info_row(ui, "刻录机", &selected.name);
                                        info_row(ui, "设备", &selected.path);
                                    }
                                });

                            // 容量进度
                            if current.capacity_bytes > 0 {
                                let used = self.used_on_disc();
                                let percent = self.cap_used_pct();
                                ui.progress((percent / 100.0) as f64).w_fill();
                                ui.row().w_fill().justify_between().children(|ui| {
                                    ui.text(format_bytes(used)).text_sm().muted();
                                    ui.text(format_bytes(current.capacity_bytes))
                                        .text_sm()
                                        .muted();
                                });
                            }
                        });
                } else if !devices.is_empty() {
                    // 有刻录机但还没读到光盘：给一个柔和的空位提示。
                    ui.column()
                        .w_fill()
                        .items_center()
                        .gap(6)
                        .p(18)
                        .bg(p.card)
                        .rounded_lg()
                        .border(1, p.border)
                        .children(|ui| {
                            disc_art(ui, p.inner, theme.muted_foreground, 46.0);
                            ui.text("未检测到光盘").text_sm().muted();
                            ui.text("放入光盘后会自动读取信息").text_sm().muted();
                        });
                }

                // 权限提示
                if self.need_grant() {
                    ui.column()
                        .w_fill()
                        .gap(6)
                        .p(10)
                        .bg(p.warning_soft)
                        .rounded_md()
                        .border(1, theme.warning.alpha(0.36))
                        .children(|ui| {
                            ui.row().w_fill().items_center().gap(6).children(|ui| {
                                ui.icon(IconName::Warning)
                                    .size(14)
                                    .text_color(theme.warning);
                                ui.text("无设备权限").text_sm().text_color(theme.warning);
                                ui.spacer();
                                if privileges.as_ref().is_some_and(|p| p.can_elevate)
                                    && ui.button("授权").small().clicked()
                                {
                                    self.grant_permission();
                                }
                            });
                        });
                }

                ui.spacer();

                // 底部工具入口 + 版本
                ui.container(fui::Style::row().w_fill().h(1).bg(p.border))
                    .children(|_| {});
                ui.row().w_fill().items_center().gap(2).children(|ui| {
                    if ui
                        .button("设置")
                        .icon(IconName::Settings)
                        .ghost()
                        .small()
                        .clicked()
                    {
                        self.open_settings();
                    }
                    if ui
                        .button("关于")
                        .icon(IconName::Info)
                        .ghost()
                        .small()
                        .clicked()
                    {
                        self.dialog = Dialog::About;
                    }
                    ui.spacer();
                    ui.text(format!("v{}", env!("CARGO_PKG_VERSION")))
                        .text_sm()
                        .muted();
                });
            });
    }
}

/// 自绘光盘图形：圆角彩色底座上叠几圈同心环与中心孔。
fn disc_art(ui: &mut Ui<'_>, backdrop: Color, accent: Color, size: f32) {
    ui.canvas(size, size).paint(move |c| {
        let (w, h) = c.size();
        let side = w.min(h);
        let x = (w - side) * 0.5;
        let y = (h - side) * 0.5;
        c.rounded(Rect::new(x, y, side, side), side * 0.28, backdrop);
        let center = (w * 0.5, h * 0.5);
        c.circle(center, side * 0.31, side * 0.065, accent);
        c.circle(center, side * 0.215, side * 0.032, accent.alpha(0.55));
        c.circle(center, side * 0.11, side * 0.052, accent.alpha(0.85));
        c.circle(center, side * 0.038, side * 0.068, accent);
    });
}
