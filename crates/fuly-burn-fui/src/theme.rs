//! 浅底、语义色和深色模式对应值。
//!
//! 这里是纯 CPU 绘制的桌面界面：不使用渐变玻璃、彩色光晕或按扩展名着色的大面积彩色底。
//! 主界面用近白画布、白面板和发丝描边建立层次，几乎不投阴影；阴影预算留给浮在内容之上的
//! 弹窗。常规控件与小号按钮圆角为 10px、大容器为 14px；底部操作条与弹窗页脚的操作按钮用高度一半的胶囊圆角。
//! 颜色只保留一个主蓝（浅色取参考图 `#0066CC`）。

use fui::{Color, Theme};

/// FUI 控件自身的颜色走 [`light`] / [`dark`] 返回的 [`Theme`]。
#[derive(Clone, Copy)]
pub(crate) struct Palette {
    pub(crate) window_border: Color,
    pub(crate) card: Color,
    pub(crate) line: Color,
    pub(crate) line_soft: Color,
    pub(crate) ink: Color,
    pub(crate) text_2: Color,
    pub(crate) text_3: Color,
    pub(crate) accent: Color,
    pub(crate) accent_tint: Color,
    pub(crate) success_dot: Color,
    pub(crate) danger: Color,
    pub(crate) danger_soft: Color,
    pub(crate) warning: Color,
    pub(crate) warning_soft: Color,
    pub(crate) warning_dot: Color,
    pub(crate) icon_tile: Color,
    pub(crate) row_hover: Color,
    pub(crate) track: Color,
    pub(crate) preview: Color,
    pub(crate) shadow: Color,
}

/// 浅色：接近白色的冷灰画布、白色内容面、发丝描边与参考图主蓝。
const LIGHT_PALETTE: Palette = Palette {
    window_border: Color::hex(0xe1e5ec),
    card: Color::hex(0xffffff),
    line: Color::hex(0xe8ebf0),
    line_soft: Color::hex(0xf0f2f5),
    ink: Color::hex(0x1c2028),
    text_2: Color::hex(0x5c6674),
    text_3: Color::hex(0x8791a0),
    accent: Color::hex(0x0066cc),
    accent_tint: Color::hex(0xe6f0fa),
    success_dot: Color::hex(0x18a058),
    danger: Color::hex(0xd14a43),
    danger_soft: Color::hex(0xfbeeed),
    warning: Color::hex(0x9c6b13),
    warning_soft: Color::hex(0xfbf4e6),
    warning_dot: Color::hex(0xd99a2b),
    icon_tile: Color::hex(0xf3f5f8),
    row_hover: Color::hex(0xf4f6f9),
    track: Color::hex(0xedf0f4),
    preview: Color::hex(0xf8f9fb),
    shadow: Color::hex(0x101828).alpha(0.06),
};

/// 深色模式：沿用相同的语义映射，画布近黑蓝、面板稍亮，主蓝提亮以保证对比度。
const DARK_PALETTE: Palette = Palette {
    window_border: Color::hex(0x2a3342),
    card: Color::hex(0x161b23),
    line: Color::hex(0x252e3b),
    line_soft: Color::hex(0x1e2632),
    ink: Color::hex(0xe9edf4),
    text_2: Color::hex(0xa1adbf),
    text_3: Color::hex(0x7f8c9f),
    accent: Color::hex(0x4d9fff),
    accent_tint: Color::hex(0x4d9fff).alpha(0.10),
    success_dot: Color::hex(0x3dc487),
    danger: Color::hex(0xf47068),
    danger_soft: Color::hex(0xf47068).alpha(0.14),
    warning: Color::hex(0xf0bd6a),
    warning_soft: Color::hex(0xf0bd6a).alpha(0.14),
    warning_dot: Color::hex(0xe6a84a),
    icon_tile: Color::hex(0x202836),
    row_hover: Color::hex(0x1c2430),
    track: Color::hex(0x273242),
    preview: Color::hex(0x1b222d),
    shadow: Color::hex(0x000000).alpha(0.22),
};

/// 选择当前明暗模式对应的配色。
pub(crate) fn palette(theme: &Theme) -> Palette {
    if theme.is_dark() {
        DARK_PALETTE
    } else {
        LIGHT_PALETTE
    }
}

/// 浅色 FUI 控件主题：近白底、参考图主蓝与紧凑圆角。
pub(crate) fn light() -> Theme {
    Theme {
        background: Color::hex(0xf7f8fa),
        foreground: Color::hex(0x1c2028),
        surface: Color::hex(0xffffff),
        muted: Color::hex(0xf2f4f7),
        muted_foreground: Color::hex(0x5c6674),
        border: Color::hex(0xe8ebf0),
        border_strong: Color::hex(0xd9dfe8),
        accent: Color::hex(0x0066cc),
        accent_hover: Color::hex(0x005ab3),
        accent_active: Color::hex(0x004e99),
        accent_foreground: Color::hex(0xffffff),
        secondary: Color::hex(0xf2f4f7),
        secondary_foreground: Color::hex(0x3d4654),
        danger: Color::hex(0xd14a43),
        danger_hover: Color::hex(0xbb3c36),
        danger_active: Color::hex(0xa5332e),
        danger_foreground: Color::hex(0xffffff),
        success: Color::hex(0x17875a),
        success_foreground: Color::hex(0xffffff),
        warning: Color::hex(0x9c6b13),
        warning_foreground: Color::hex(0xffffff),
        ring: Color::hex(0x0066cc).alpha(0.26),
        shadow: Color::hex(0x101828).alpha(0.06),
        scrim: Color::hex(0x0f172a).alpha(0.24),
        tooltip: Color::hex(0x1c2028),
        tooltip_foreground: Color::hex(0xffffff),
        selection: Color::hex(0x0066cc).alpha(0.16),
        font_size: 14.0,
        font_size_sm: 12.5,
        font_size_heading: 17.0,
        font_size_title: 20.0,
        radius_sm: 10.0,
        radius: 10.0,
        radius_lg: 14.0,
        motion: 0.17,
        control_height_sm: 34.0,
        control_height: 40.0,
        control_height_lg: 44.0,
        row_height: 36.0,
        spacing: 8.0,
        disabled_opacity: 0.45,
        ..Theme::light()
    }
}

/// 深色 FUI 控件主题：保持同一套令牌结构，主蓝提亮，危险/成功/警告色保证暗底可读。
pub(crate) fn dark() -> Theme {
    Theme {
        background: Color::hex(0x0f141b),
        foreground: Color::hex(0xe9edf4),
        surface: Color::hex(0x161b23),
        muted: Color::hex(0x1c2430),
        muted_foreground: Color::hex(0xa1adbf),
        border: Color::hex(0x252e3b),
        border_strong: Color::hex(0x323d4e),
        accent: Color::hex(0x4d9fff),
        accent_hover: Color::hex(0x6bb0ff),
        accent_active: Color::hex(0x2d86eb),
        accent_foreground: Color::hex(0x0b1526),
        secondary: Color::hex(0x1c2430),
        secondary_foreground: Color::hex(0xc7d0dd),
        danger: Color::hex(0xf47068),
        danger_hover: Color::hex(0xff8c85),
        danger_active: Color::hex(0xd95b54),
        danger_foreground: Color::hex(0x2b0907),
        success: Color::hex(0x52c98f),
        success_foreground: Color::hex(0x06251a),
        warning: Color::hex(0xf0bd6a),
        warning_foreground: Color::hex(0x2a1a05),
        ring: Color::hex(0x4d9fff).alpha(0.32),
        shadow: Color::hex(0x000000).alpha(0.22),
        scrim: Color::hex(0x000000).alpha(0.46),
        tooltip: Color::hex(0xe9edf4),
        tooltip_foreground: Color::hex(0x111820),
        selection: Color::hex(0x4d9fff).alpha(0.24),
        font_size: 14.0,
        font_size_sm: 12.5,
        font_size_heading: 17.0,
        font_size_title: 20.0,
        radius_sm: 10.0,
        radius: 10.0,
        radius_lg: 14.0,
        // 与浅色一致：对话框淡入约 217ms，悬停等反馈使用更短的 130ms。
        motion: 0.17,
        control_height_sm: 34.0,
        control_height: 40.0,
        control_height_lg: 44.0,
        row_height: 36.0,
        spacing: 8.0,
        disabled_opacity: 0.45,
        ..Theme::dark()
    }
}
