//! 左侧栏（288px）：透明底上的刻录机列表、光盘摘要与容量，以及贴底的品牌/设置入口。
//!
//! 44px 列表行，当前项只用浅蓝底标出；只有内容之间的发丝线，不画 2px 胶囊描边。

use fui::{CursorIcon, IconName, Rect, Sizing, Style, Ui};

use super::{brand_mark, status_dot};
use crate::app::{Dialog, FulyBurnApp};
use crate::format::{disc_state_text, format_bytes, state_text};
use crate::theme::Palette;

impl FulyBurnApp {
    pub(super) fn draw_sidebar(&mut self, ui: &mut Ui<'_>, p: &Palette) {
        let devices = self.devices.clone();
        let selected_id = self.selected_id.clone();
        let disc = self.disc.clone();
        let append_supported = self.session_is_iso();
        let disc_loading = self.disc_loading;
        let busy = self.busy;
        let device_error = self.device_error.clone();
        let privileges = self.privileges.clone();
        let device = self.selected_device().cloned();

        ui.column().w(288).h_fill().gap(10).pt(8).children(|ui| {
            // ---------------------------------------------------------- 刻录机列表
            ui.column().w_fill().gap(4).children(|ui| {
                let can_eject = disc.as_ref().is_some_and(|d| d.present) && !busy && !disc_loading;
                ui.row()
                    .w_fill()
                    .items_center()
                    .gap(4)
                    .pl(6)
                    .children(|ui| {
                        ui.icon(IconName::HardDrive).size(16).text_color(p.text_2);
                        ui.text("刻录机")
                            .text_size(13.5)
                            .font_semibold()
                            .text_color(p.text_2);
                        ui.spacer();
                        // 44px 触控区，大号图标让刷新/弹出的轮廓在 1x 屏幕上也清楚可辨。
                        if ui
                            .button("弹出光盘")
                            .icon(IconName::Upload)
                            .icon_only()
                            .tooltip("弹出光盘")
                            .ghost()
                            .large()
                            .disabled(!can_eject)
                            .clicked()
                        {
                            self.eject_disc();
                        }
                        if ui
                            .button("刷新")
                            .icon(IconName::Refresh)
                            .icon_only()
                            .tooltip("刷新")
                            .ghost()
                            .large()
                            .disabled(busy || disc_loading)
                            .clicked()
                        {
                            self.refresh_devices();
                        }
                    });

                if busy && devices.is_empty() {
                    ui.row()
                        .w_fill()
                        .h(44)
                        .items_center()
                        .gap(9)
                        .pl(14)
                        .pr(12)
                        .children(|ui| {
                            status_dot(ui, 6.0, p.warning_dot, false);
                            ui.text("正在检测刻录机…")
                                .text_size(13.5)
                                .font_medium()
                                .text_color(p.text_2);
                        });
                } else if let Some(error) = &device_error {
                    ui.container(
                        Style::column()
                            .w_fill()
                            .gap(5)
                            .p(12)
                            .bg(p.danger_soft)
                            .rounded(10.0)
                            .border(1.0, p.danger.alpha(0.18)),
                    )
                    .children(|ui| {
                        ui.row().w_fill().items_center().gap(6).children(|ui| {
                            ui.icon(IconName::Warning).size(15).text_color(p.danger);
                            ui.text("无法检测刻录机")
                                .text_size(13.5)
                                .font_semibold()
                                .text_color(p.danger);
                        });
                        ui.text(error).w_fill().text_size(12.5).text_color(p.text_2);
                        ui.text("请检查连接与权限后点击刷新")
                            .text_size(11.5)
                            .text_color(p.text_3);
                    });
                } else if devices.is_empty() {
                    ui.row()
                        .w_fill()
                        .h(44)
                        .items_center()
                        .gap(9)
                        .pl(14)
                        .pr(12)
                        .children(|ui| {
                            status_dot(ui, 6.0, p.text_3, false);
                            ui.text("未发现刻录机")
                                .text_size(13.5)
                                .font_medium()
                                .text_color(p.text_2);
                        });
                } else {
                    for dev in &devices {
                        let selected = dev.id == selected_id;
                        let style = Style::row()
                            .w_fill()
                            .h(44)
                            .pl(13)
                            .pr(12)
                            .gap(9)
                            .items_center()
                            .rounded(10.0);
                        let style = if selected {
                            style.bg(p.accent_tint)
                        } else {
                            style
                        };
                        let (button_clicked, row) = ui
                            .container(style)
                            .hover(move |s| {
                                if selected {
                                    s.bg(p.accent_tint)
                                } else {
                                    s.bg(p.row_hover)
                                }
                            })
                            .children_with_response(|ui| {
                                // 绿色小圆点表示刻录机可用；状态同时由设备名和相邻信息表达。
                                status_dot(ui, 6.0, p.success_dot, false);
                                // 选中的设备行已有浅蓝底；选中项改用无悬停底色的链接按钮，
                                // 避免鼠标停留在按钮上时叠加一层与选中态不协调的灰色胶囊。
                                // Link 的左右内边距比 Ghost 小 8px，用同宽前距保持文字不跳动。
                                if selected {
                                    ui.container(Style::row().pl(8))
                                        .children_with_response(|ui| {
                                            ui.button(dev.name.clone()).link().small().clicked()
                                        })
                                        .0
                                } else {
                                    ui.button(dev.name.clone()).ghost().small().clicked()
                                }
                            });
                        if row.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if (button_clicked || row.clicked()) && !selected {
                            self.select_device(&dev.id);
                        }
                    }
                }
            });

            // ---------------------------------------------------------- 光盘信息
            ui.container(Style::row().w_fill().h(1).bg(p.line))
                .children(|_| {});

            ui.column().w_fill().gap(8).px(6).children(|ui| {
                if disc_loading {
                    ui.row()
                        .w_fill()
                        .gap(8)
                        .items_center()
                        .justify_center()
                        .children(|ui| {
                            ui.spinner().size(14);
                            ui.text("读取光盘中").text_sm().muted();
                        });
                } else if let Some(current) = &disc {
                    // 标签行：可擦写徽标 + 卷标。
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        if current.rewritable {
                            ui.badge("可擦写").primary();
                        }
                        ui.icon(IconName::Tag).size(14).text_color(p.text_2);
                        let label = if current.label.is_empty() {
                            "未命名卷标".to_string()
                        } else {
                            current.label.clone()
                        };
                        ui.text(label).text_size(12.5).text_color(p.text_2);
                    });
                    ui.container(Style::row().w_fill().h(1).bg(p.line_soft))
                        .children(|_| {});

                    // 介质类型 + 状态徽标。
                    ui.row().w_fill().items_center().gap(6).children(|ui| {
                        let has_type = !current.media_type.is_empty();
                        ui.text(if has_type {
                            current.media_type.clone()
                        } else {
                            "未知介质".to_string()
                        })
                        .text_size(20.0)
                        .font_bold()
                        .text_color(if has_type {
                            p.ink
                        } else {
                            p.text_2
                        });
                        ui.spacer();
                        match current.state.as_str() {
                            "appendable" if append_supported => {
                                ui.badge(state_text(&current.state)).success();
                            }
                            "appendable" => {
                                ui.badge(disc_state_text(&current.state, false)).warning();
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

                    // 记录设备名称与路径的一行弱元信息（可读标签，便于核验来源设备）。
                    if let Some(selected) = &device {
                        ui.row().w_fill().items_center().gap(6).children(|ui| {
                            ui.icon(IconName::HardDrive).size(12).text_color(p.text_3);
                            ui.text(selected.name.clone())
                                .text_size(12.0)
                                .text_color(p.text_3);
                            ui.text(format!("· {}", selected.path))
                                .text_size(12.0)
                                .text_color(p.text_3);
                        });
                    }

                    // 容量数字 + 6px 容量条。
                    if current.capacity_bytes > 0 {
                        let used = self.used_on_disc();
                        let capacity = current.capacity_bytes;
                        let over = used > capacity;
                        let pending = self.total_bytes();
                        let projected = self.projected_disc_bytes();
                        let projected_over = projected > capacity;
                        let projected_percent = ((projected as f64 / capacity as f64) * 100.0)
                            .round()
                            .max(1.0) as u64;
                        ui.column().w_fill().gap(5).pt(6).children(|ui| {
                            ui.row()
                                .w_fill()
                                .justify_between()
                                .items_center()
                                .children(|ui| {
                                    ui.text(format_bytes(used))
                                        .text_size(13.0)
                                        .font_semibold()
                                        .text_color(if over { p.danger } else { p.ink });
                                    ui.text(format_bytes(capacity))
                                        .text_size(13.0)
                                        .text_color(p.text_2);
                                });
                            capacity_bar(ui, used, pending, capacity, over, projected_over, p);
                            if pending > 0 {
                                ui.row().w_fill().items_center().gap(5).children(|ui| {
                                    status_dot(
                                        ui,
                                        5.0,
                                        if projected_over { p.danger } else { p.warning },
                                        false,
                                    );
                                    ui.text(format!("刻录后预计占 {projected_percent}%"))
                                        .text_size(11.5)
                                        .text_color(if projected_over {
                                            p.danger
                                        } else {
                                            p.text_2
                                        });
                                });
                            }
                        });
                    }

                    // 格式 / 会话数。
                    let mut meta = Vec::new();
                    if !current.fs.is_empty() {
                        meta.push(current.fs.clone());
                    }
                    meta.push(format!("{} 个会话", current.sessions));
                    ui.text(meta.join(" · "))
                        .text_size(12.0)
                        .text_color(p.text_3);
                } else if !devices.is_empty() {
                    // 有刻录机但未读到光盘：中性空态。
                    ui.column()
                        .w_fill()
                        .items_center()
                        .gap(6)
                        .pt(8)
                        .children(|ui| {
                            disc_art(ui, p, 46.0);
                            ui.text("未检测到光盘")
                                .text_size(14.0)
                                .font_medium()
                                .text_color(p.text_2);
                            ui.text("放入光盘后会自动读取信息")
                                .text_size(12.5)
                                .text_color(p.text_3);
                        });
                }
            });

            // ---------------------------------------------------------- 权限提示
            if self.need_grant() {
                let can_elevate = privileges.as_ref().is_some_and(|p| p.can_elevate);
                ui.column()
                    .w_fill()
                    .p(12)
                    .gap(6)
                    .bg(p.warning_soft)
                    .rounded(10.0)
                    .border(1, p.warning.alpha(0.18))
                    .children(|ui| {
                        ui.row().w_fill().items_center().gap(6).children(|ui| {
                            ui.icon(IconName::Warning).size(14).text_color(p.warning);
                            ui.text("无设备权限")
                                .text_size(13.0)
                                .font_semibold()
                                .text_color(p.warning);
                            ui.spacer();
                            if can_elevate && ui.button("授权").small().clicked() {
                                self.grant_permission();
                            }
                        });
                    });
            }

            ui.spacer();

            // ---------------------------------------------------------- 品牌与入口
            ui.row()
                .w_fill()
                .items_end()
                .gap(10)
                .px(4)
                .pb(2)
                .children(|ui| {
                    ui.column().w_fill().gap(8).children(|ui| {
                        brand_mark(ui, 48.0, Some(p.shadow));
                        ui.text("Fuly刻录").text_size(16.0).font_bold();
                        ui.text(format!("v{} · CD / DVD", env!("CARGO_PKG_VERSION")))
                            .text_size(11.5)
                            .text_color(p.text_3);
                    });
                    ui.row().items_end().gap(3).children(|ui| {
                        if ui.button("设置").ghost().small().clicked() {
                            self.open_settings();
                        }
                        if ui.button("关于").ghost().small().clicked() {
                            self.dialog = Dialog::About;
                        }
                    });
                });
        });
    }
}

/// 6px 容量条：主蓝表示盘上原有，琥珀色表示本次新增；计入新增后超容量时，新增部分转红。
fn capacity_bar(
    ui: &mut Ui<'_>,
    used: u64,
    pending: u64,
    capacity: u64,
    over: bool,
    projected_over: bool,
    p: &Palette,
) {
    let ratio = |bytes: u64| (bytes as f64 / capacity as f64).clamp(0.0, 1.0) as f32;
    let used_ratio = ratio(used);
    let projected_ratio = ratio(used.saturating_add(pending));
    let track = p.track;
    let used_color = if over { p.danger } else { p.accent };
    let pending_color = if projected_over { p.danger } else { p.warning };
    let used_text = format_bytes(used);
    let pending_text = format_bytes(pending);
    let projected_text = format_bytes(used.saturating_add(pending));
    let projected_bytes = used.saturating_add(pending);
    let projected_percent = ((projected_bytes as f64 / capacity as f64) * 100.0)
        .round()
        .max(1.0) as u64;
    ui.canvas(Sizing::FILL, 6.0)
        .aria_label("光盘已用容量")
        .aria_value(format!(
            "原有 {used_text}，待刻录 {pending_text}，刻录后预计占 {projected_percent}%（{projected_text}）"
        ))
        .paint(move |c| {
            let (w, h) = c.size();
            let radius = h * 0.5;
            c.rounded(Rect::new(0.0, 0.0, w, h), radius, track);
            if pending > 0 {
                let width = (w * projected_ratio).max(h).min(w);
                c.rounded(Rect::new(0.0, 0.0, width, h), radius, pending_color);
            }
            if used > 0 {
                let width = (w * used_ratio).max(h).min(w);
                c.rounded(Rect::new(0.0, 0.0, width, h), radius, used_color);
            }
        });
}

/// 中性光盘示意：浅灰圆角底座 + 辅助色同心环，仅用于“未检测到光盘”空态。
fn disc_art(ui: &mut Ui<'_>, p: &Palette, size: f32) {
    let backdrop = p.icon_tile;
    let ring = p.text_2;
    ui.canvas(size, size).paint(move |c| {
        let (w, h) = c.size();
        let side = w.min(h);
        let x = (w - side) * 0.5;
        let y = (h - side) * 0.5;
        c.rounded(Rect::new(x, y, side, side), side * 10.0 / 48.0, backdrop);
        let center = (x + side * 0.5, y + side * 0.5);
        c.circle(center, side * 0.335, side * 0.06, ring);
        c.circle(center, side * 0.215, side * 0.04, ring.alpha(0.55));
        c.circle(center, side * 0.075, side * 0.15, ring);
    });
}
