//! 自绘标题栏：品牌标识、窗口标题和最小化/最大化/关闭按钮。
//!
//! 整个条带是拖拽区（`drag_window` 会避开按钮等控件），双击可最大化。窗口按钮不进入
//! Tab 顺序，键盘用户走系统的窗口快捷键；每个按钮都带可访问名称。

use fui::{Color, IconName, Rect, Style, Ui};

use crate::app::FulyBurnApp;
use crate::theme::Palette;

impl FulyBurnApp {
    pub(super) fn draw_titlebar(&mut self, ui: &mut Ui<'_>, _p: &Palette) {
        let maximized = ui.window_maximized();
        let accent = ui.theme().accent;
        ui.container(
            Style::row()
                .w_fill()
                .h(46)
                .px(14)
                .gap(8)
                .items_center()
                .pr(10),
        )
        .drag_window()
        .children(|ui| {
            // 品牌标：圆角方块里放一枚简化的光盘环。
            let light = Color::hex(0xffffff);
            ui.canvas(26.0, 26.0).paint(move |c| {
                let (w, h) = c.size();
                let side = w.min(h);
                let x = (w - side) * 0.5;
                let y = (h - side) * 0.5;
                c.rounded(Rect::new(x, y, side, side), side * 0.30, accent);
                let center = (w * 0.5, h * 0.5);
                c.circle(center, side * 0.30, side * 0.075, light.alpha(0.92));
                c.circle(center, side * 0.105, side * 0.065, light.alpha(0.70));
                c.circle(center, side * 0.035, side * 0.07, light);
            });
            ui.column().gap(0).children(|ui| {
                ui.text("fuly刻录").text_size(15).font_semibold();
            });
            ui.text("· 光盘刻录").text_sm().muted();
            ui.spacer();

            if ui
                .button("最小化窗口")
                .icon(IconName::Minus)
                .icon_only()
                .tooltip("最小化窗口")
                .ghost()
                .small()
                .tab_stop(false)
                .clicked()
            {
                ui.minimize_window();
            }
            let (max_icon, max_label) = if maximized {
                (IconName::WindowRestore, "还原窗口")
            } else {
                (IconName::WindowMaximize, "最大化窗口")
            };
            if ui
                .button(max_label)
                .icon(max_icon)
                .icon_only()
                .tooltip(max_label)
                .ghost()
                .small()
                .maximize_button()
                .tab_stop(false)
                .clicked()
            {
                ui.set_window_maximized(!maximized);
            }
            if ui
                .button("关闭窗口")
                .icon(IconName::Close)
                .icon_only()
                .tooltip("关闭窗口")
                .ghost()
                .small()
                .tab_stop(false)
                .clicked()
            {
                ui.request_close();
            }
        });
    }
}
