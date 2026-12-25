//! 自绘标题栏（44px）：轻盈的品牌图标、弱化应用名和右侧系统窗口按钮。
//!
//! 整个条带是拖拽区（`drag_window` 会避开按钮等控件），双击可最大化。窗口按钮不进入
//! Tab 顺序，键盘用户走系统的窗口快捷键；每个按钮都带可访问名称和 tooltip。

use fui::{IconName, Style, Ui};

use super::brand_mark;
use crate::app::FulyBurnApp;
use crate::theme::Palette;

impl FulyBurnApp {
    pub(super) fn draw_titlebar(&mut self, ui: &mut Ui<'_>, p: &Palette) {
        let maximized = ui.window_maximized();
        ui.container(Style::row().w_fill().h(44).pl(14).gap(7).items_center())
            .drag_window()
            .children(|ui| {
                brand_mark(ui, 16.0, None);
                ui.text("Fuly刻录")
                    .text_size(12.0)
                    .font_semibold()
                    .text_color(p.text_2);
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
