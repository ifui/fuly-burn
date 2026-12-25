//! 全部 FUI 绘制代码：自绘标题栏、侧栏（刻录机/光盘）、文件面板、操作栏和四个弹窗。
//!
//! 视图只读状态、只把用户动作交回 [`FulyBurnApp`] 的方法；派生规则都在 `app.rs`。
//! 视觉上采用低饱和渐变背景、半透明“玻璃”面板和细边框卡片；FUI 没有原生背景模糊，
//! 所以毛玻璃观感由半透明层和径向光晕合成。全部文案沿用旧 Vue 前端，便于无窗口
//! 测试按标签断言。

mod dialogs;
mod files;
mod sidebar;
mod titlebar;

use fui::{Color, Gradient, IconName, Style, Ui};

use crate::app::FulyBurnApp;
use crate::theme::Palette;

impl FulyBurnApp {
    /// 根布局：圆角窗口底板 → 自绘标题栏 → 侧栏 + 右侧玻璃面板 → 弹窗。
    fn draw(&mut self, ui: &mut Ui<'_>) {
        let theme = ui.theme();
        let p = crate::theme::palette(&theme);
        let maximized = ui.window_maximized();
        let radius = if maximized { 0.0 } else { 16.0 };

        ui.column()
            .fill()
            .rounded(radius)
            .overflow_hidden()
            .border(1, p.window_border)
            .bg_gradient(p.window_gradient())
            .children(|ui| {
                ambient(ui, &p);
                self.draw_titlebar(ui, &p);
                ui.row().fill().gap(12).px(12).pb(12).children(|ui| {
                    self.draw_sidebar(ui, &p);
                    ui.column()
                        .fill()
                        .p(20)
                        .gap(14)
                        .bg(p.glass)
                        .rounded_lg()
                        .border(1, p.border)
                        .shadow(24, 8, p.shadow)
                        .children(|ui| {
                            self.draw_files(ui, &p);
                            self.draw_action_bar(ui, &p);
                        });
                });
            });
        self.draw_dialogs(ui);
    }
}

impl fui::App for FulyBurnApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.ensure_started(ui);
        self.pump();
        let dropped: Vec<String> = ui
            .dropped_files()
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect();
        if !dropped.is_empty() {
            self.add_paths(&dropped);
        }
        self.draw(ui);
        self.flush_toasts(ui);
    }
}

/// 一行“名称 —— 值”，用于光盘信息卡和刻录设置摘要。
fn info_row(ui: &mut Ui<'_>, label: &str, value: &str) {
    ui.row().w_fill().items_start().gap(8).children(|ui| {
        ui.text(label).text_sm().muted();
        ui.spacer();
        ui.text(value).text_sm();
    });
}

/// 面板底层的大块径向光晕：从颜色淡出到完全透明，给半透明卡片提供一点色彩流动感。
struct Glow {
    color: Color,
    size: f32,
    left: Option<f32>,
    right: Option<f32>,
    top: Option<f32>,
    bottom: Option<f32>,
}

fn ambient(ui: &mut Ui<'_>, p: &Palette) {
    let orbs = [
        Glow {
            color: p.glow_a,
            size: 540.0,
            left: None,
            right: Some(-190.0),
            top: Some(-230.0),
            bottom: None,
        },
        Glow {
            color: p.glow_b,
            size: 430.0,
            left: Some(-180.0),
            right: None,
            top: Some(140.0),
            bottom: None,
        },
        Glow {
            color: p.glow_c,
            size: 480.0,
            left: None,
            right: Some(40.0),
            top: None,
            bottom: Some(-250.0),
        },
    ];
    for orb in orbs {
        let fade = orb.color.alpha(0.0);
        let mut style = Style::column()
            .size(orb.size, orb.size)
            .absolute()
            .rounded(orb.size * 0.5)
            .bg_gradient(Gradient::radial(orb.color, fade));
        if let Some(value) = orb.left {
            style = style.left(value);
        }
        if let Some(value) = orb.right {
            style = style.right(value);
        }
        if let Some(value) = orb.top {
            style = style.top(value);
        }
        if let Some(value) = orb.bottom {
            style = style.bottom(value);
        }
        ui.container(style).children(|_| {});
    }
}

/// 按类型给文件挑一个线条图标；文件夹单独传 `is_dir`。
fn file_icon(name: &str, is_dir: bool) -> IconName {
    if is_dir {
        return IconName::Folder;
    }
    let ext = name
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "zst" => IconName::FileArchive,
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" | "ico" | "tif" | "tiff" => {
            IconName::FileImage
        }
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" => IconName::FileVideo,
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" => IconName::FileAudio,
        "rs" | "ts" | "tsx" | "js" | "jsx" | "py" | "go" | "c" | "h" | "cpp" | "hpp" | "cs"
        | "java" | "kt" | "json" | "toml" | "yaml" | "yml" | "xml" | "html" | "css" | "vue"
        | "sh" | "ps1" | "bat" | "sql" => IconName::FileCode,
        "txt" | "md" | "rst" | "pdf" | "doc" | "docx" | "odt" | "xls" | "xlsx" | "csv" | "ppt"
        | "pptx" | "iso" | "img" | "log" => IconName::FileText,
        _ => IconName::File,
    }
}

/// 彩色的圆角图标底座，用于文件行与品牌区。
fn icon_tile(ui: &mut Ui<'_>, icon: IconName, p: &Palette, size: f32) {
    let accent = ui.theme().accent;
    ui.container(
        Style::row()
            .size(size, size)
            .items_center()
            .justify_center()
            .bg(p.accent_soft)
            .rounded(size * 0.30),
    )
    .children(|ui| {
        ui.icon(icon).size(size * 0.50).text_color(accent);
    });
}
