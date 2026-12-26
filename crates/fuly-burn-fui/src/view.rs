//! 全部 FUI 绘制代码：自绘标题栏、侧栏（刻录机/光盘）、文件面板、操作栏和四个弹窗。
//!
//! 视图只读状态、只把用户动作交回 [`FulyBurnApp`] 的方法；派生规则都在 `app.rs`。视觉实现
//! 不投厚阴影、不使用渐变玻璃、彩色光晕或按扩展名着色。全部文案沿用旧 Vue 前端，便于
//! 无窗口测试按标签断言。

mod dialogs;
mod files;
mod sidebar;
mod titlebar;

use fui::{Color, IconName, Rect, Style, Ui};

use crate::app::{Dialog, FulyBurnApp};
use crate::theme::Palette;

impl FulyBurnApp {
    /// 根布局：圆角窗口底板（最大化时去掉圆角）→ 自绘标题栏 → 透明 288px 左栏 + 单块白色
    /// 主面板（文件区和操作条合成一张卡，靠发丝线分隔）→ 弹窗。
    fn draw(&mut self, ui: &mut Ui<'_>) {
        let p = crate::theme::palette(&ui.theme());
        let canvas = ui.theme().background;
        let maximized = ui.window_maximized();
        let radius = if maximized { 0.0 } else { 12.0 };

        ui.column()
            .fill()
            .rounded(radius)
            .overflow_hidden()
            .border(1, p.window_border)
            .bg(canvas)
            .children(|ui| {
                self.draw_titlebar(ui, &p);
                ui.row().fill().gap(18).px(18).pt(4).pb(16).children(|ui| {
                    self.draw_sidebar(ui, &p);
                    ui.column()
                        .fill()
                        .bg(p.card)
                        .rounded(12.0)
                        .border(1, p.line)
                        .overflow_hidden()
                        .children(|ui| {
                            self.draw_files(ui, &p);
                            ui.container(Style::row().w_fill().h(1).bg(p.line_soft))
                                .children(|_| {});
                            self.draw_action_bar(ui, &p);
                        });
                });
            });
        self.draw_dialogs(ui);
    }
}

impl fui::App for FulyBurnApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        // 设置弹窗打开时实时预览草稿主题；取消或关闭后回到已保存的偏好。
        let appearance = if self.dialog == Dialog::Settings {
            self.appearance_draft
        } else {
            self.appearance
        };
        ui.set_appearance(appearance.to_appearance());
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

/// 自绘品牌图标（遵循 `agents/ui.md` §6.1）：深色圆角底板 + 中性外环 + 品牌金内环与反光点。
/// 标题栏 16px、左栏页脚 48px、关于弹窗 56px；圆角随尺寸等比缩放。
pub(super) fn brand_mark(ui: &mut Ui<'_>, size: f32, shadow: Option<Color>) {
    let paint = move |ui: &mut Ui<'_>| {
        let bg = Color::hex(0x1e2024);
        let ring = Color::hex(0xf4f5f7);
        let gold = Color::hex(0xe9b44c);
        ui.canvas(size, size).paint(move |c| {
            let (w, h) = c.size();
            let s = w.min(h);
            let x = (w - s) * 0.5;
            let y = (h - s) * 0.5;
            let center = (x + s * 0.5, y + s * 0.5);
            c.rounded(Rect::new(x, y, s, s), s * 13.0 / 48.0, bg);
            c.circle(center, s * 15.5 / 48.0, s * 2.4 / 48.0, ring);
            c.circle(center, s * 9.5 / 48.0, s * 2.0 / 48.0, gold);
            c.circle(center, s * 3.2 / 48.0, s * 6.4 / 48.0, ring);
            c.circle(
                (x + s * 32.2 / 48.0, y + s * 15.8 / 48.0),
                s * 2.4 / 48.0,
                s * 4.8 / 48.0,
                gold,
            );
        });
    };
    match shadow {
        Some(color) => {
            ui.container(
                Style::row()
                    .size(size, size)
                    .rounded(size * 13.0 / 48.0)
                    .shadow(size * 0.39, size * 0.19, color),
            )
            .children(|ui| paint(ui));
        }
        None => paint(ui),
    }
}

/// 状态圆点：可带一圈 3px 光晕（`halo`），颜色与相邻文字配合，不单独依赖颜色表达状态。
pub(super) fn status_dot(ui: &mut Ui<'_>, diameter: f32, color: Color, halo: bool) {
    let space = diameter + if halo { 6.0 } else { 0.0 };
    ui.canvas(space, space).paint(move |c| {
        let (w, _) = c.size();
        let offset = (w - diameter) * 0.5;
        if halo {
            // `Canvas::circle` 画的是指定线宽的圆环；实心状态点必须用全圆角矩形填色，
            // 否则线宽等于直径会被裁成“小方块”。光晕同理。
            c.rounded(Rect::new(0.0, 0.0, w, w), w * 0.5, color.alpha(0.14));
        }
        c.rounded(
            Rect::new(offset, offset, diameter, diameter),
            diameter * 0.5,
            color,
        );
    });
}

/// 把操作按钮画成高度一半圆角的胶囊。
///
/// FUI 的 Button 只从 `Theme::radius_sm` 取圆角，没有单按钮覆盖；这里只在该按钮的绘制作用域
/// 内改主题，同一行里的输入框、复选框等常规控件仍保持 `theme.rs` 的 10px 圆角。
pub(super) fn capsule_button<R>(
    ui: &mut Ui<'_>,
    height: f32,
    draw: impl FnOnce(&mut Ui<'_>) -> R,
) -> R {
    let mut button_theme = ui.theme();
    button_theme.radius_sm = height * 0.5;
    ui.with_theme(button_theme, draw)
}

/// 一行“名称 —— 值”，用于刻录设置摘要与结果事实。
fn info_row(ui: &mut Ui<'_>, p: &Palette, label: &str, value: &str) {
    ui.row().w_fill().items_start().gap(8).children(|ui| {
        ui.text(label).text_size(12.0).text_color(p.text_3);
        ui.spacer();
        ui.text(value)
            .text_size(12.5)
            .font_medium()
            .text_color(p.ink);
    });
}

/// 文件类型映射（`agents/ui.md` §6.4）：返回图标与名称下方的类型文案。
pub(super) fn file_kind(name: &str, is_dir: bool) -> (IconName, String) {
    if is_dir {
        return (IconName::Folder, "文件夹".to_string());
    }
    let ext = name
        .rsplit_once('.')
        .map(|(_, extension)| extension)
        .unwrap_or_default();
    let lower = ext.to_ascii_lowercase();
    let upper = ext.to_ascii_uppercase();
    match lower.as_str() {
        "mp4" | "mkv" | "mov" | "avi" | "wmv" | "flv" | "webm" | "m4v" => {
            (IconName::FileVideo, format!("{upper} 视频"))
        }
        "mp3" | "flac" | "wav" | "aac" | "m4a" | "ogg" => {
            (IconName::FileAudio, format!("{upper} 音频"))
        }
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "heic" | "tif" | "tiff" => {
            let kind = if matches!(lower.as_str(), "tif" | "tiff") {
                "TIFF 图片".to_string()
            } else {
                format!("{upper} 图片")
            };
            (IconName::FileImage, kind)
        }
        "zip" | "rar" | "7z" | "tar" | "gz" => {
            let kind = if lower == "tar" {
                "TAR 归档".to_string()
            } else {
                format!("{upper} 压缩包")
            };
            (IconName::FileArchive, kind)
        }
        "pdf" => (IconName::FileText, "PDF 文档".to_string()),
        "doc" | "docx" => (IconName::FileText, "Word 文档".to_string()),
        "xls" | "xlsx" => (IconName::FileText, "Excel 表格".to_string()),
        "ppt" | "pptx" => (IconName::FileText, "PPT 演示".to_string()),
        "txt" | "log" => (IconName::FileText, "文本文件".to_string()),
        "md" => (IconName::FileText, "Markdown 文档".to_string()),
        "csv" => (IconName::FileText, "CSV 表格".to_string()),
        "iso" => (IconName::File, "ISO 光盘映像".to_string()),
        "img" => (IconName::File, "IMG 光盘映像".to_string()),
        "bin" => (IconName::File, "BIN 映像".to_string()),
        "cue" => (IconName::File, "CUE 索引".to_string()),
        "rs" | "ts" | "tsx" | "js" | "jsx" | "py" | "go" | "c" | "h" | "cpp" | "hpp" | "cs"
        | "java" | "kt" | "json" | "toml" | "yaml" | "yml" | "xml" | "html" | "css" | "vue"
        | "sh" | "ps1" | "bat" | "sql" => (IconName::FileCode, format!("{upper} 文件")),
        _ => {
            if upper.is_empty() {
                (IconName::File, "文件".to_string())
            } else {
                (IconName::File, format!("{upper} 文件"))
            }
        }
    }
}

///
/// `size` 保留给调用方表达行高语境；图标本身不再需要 36px 的灰色方块底座。
pub(super) fn file_glyph(ui: &mut Ui<'_>, icon: IconName, p: &Palette, _size: f32, icon_size: f32) {
    ui.icon(icon).size(icon_size).text_color(p.text_2);
}
