//! 自绘标题栏（44px）：轻盈的品牌图标、弱化应用名和右侧系统窗口按钮。
//!
//! 整个条带是拖拽区（`drag_window` 会避开按钮等控件），双击可最大化。窗口按钮不进入
//! Tab 顺序，键盘用户走系统的窗口快捷键；每个按钮都带可访问名称和 tooltip。

use fui::{Align, IconName, Style, Ui};

use super::brand_mark;
use crate::app::FulyBurnApp;
use crate::theme::Palette;

impl FulyBurnApp {
    pub(super) fn draw_titlebar(&mut self, ui: &mut Ui<'_>, p: &Palette) {
        let maximized = ui.window_maximized();
        // 右侧保留少量呼吸空间，让窗口按钮组靠近但不贴住圆角描边。
        ui.container(
            Style::row()
                .w_fill()
                .h(44)
                .pl(14)
                .pr(12)
                .gap(7)
                .items_center(),
        )
        .drag_window()
        .children(|ui| {
            brand_mark(ui, 16.0, None);
            ui.text("Fuly刻录")
                .text_size(12.0)
                .font_semibold()
                .text_color(p.text_2);
            ui.spacer();

            // FUI 的 `icon_only()` 只接受默认左对齐提示；标题栏按钮贴近右边缘，
            // 因此用空的可视文字 + `aria_label` 保留相同的图标按钮外观与可访问名称，
            // 再用 `tooltip_with` 把气泡右对齐到按钮右侧。
            let minimize = ui
                .button("")
                .aria_label("最小化窗口")
                .icon(IconName::Minus)
                .ghost()
                .small()
                .w(44)
                .tab_stop(false)
                .response();
            ui.tooltip_with(&minimize, "最小化窗口").align(Align::End);
            if minimize.clicked() {
                ui.minimize_window();
            }
            let (max_icon, max_label) = if maximized {
                (IconName::WindowRestore, "还原窗口")
            } else {
                (IconName::WindowMaximize, "最大化窗口")
            };
            let maximize = ui
                .button("")
                .aria_label(max_label)
                .icon(max_icon)
                .ghost()
                .small()
                .w(44)
                .maximize_button()
                .tab_stop(false)
                .response();
            ui.tooltip_with(&maximize, max_label).align(Align::End);
            if maximize.clicked() {
                ui.set_window_maximized(!maximized);
            }
            let close = ui
                .button("")
                .aria_label("关闭窗口")
                .icon(IconName::Close)
                .ghost()
                .small()
                .w(44)
                .tab_stop(false)
                .response();
            ui.tooltip_with(&close, "关闭窗口").align(Align::End);
            if close.clicked() {
                ui.request_close();
            }
        });
    }
}
