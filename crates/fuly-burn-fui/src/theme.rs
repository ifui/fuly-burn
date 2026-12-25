//! 视觉主题：给 FUI 控件一套更接近桌面原生气质的配色，并派生界面用到的半透明玻璃色。
//!
//! 控件颜色来自 [`Theme`]，本模块只负责挑选；窗口的渐变、光晕、玻璃卡片颜色放在
//! [`Palette`]，由视图按明暗模式取用。它们只是 FUI 自带的 `Color`/`Gradient`，不会
//! 引入系统模糊或第三方依赖。

use fui::{Color, Gradient, Theme};

/// 侧栏 + 主区面板、卡片与装饰光晕的配色。
///
/// 浅色以偏蓝的淡灰紫为底，深色用低饱和蓝黑；面板用半透明填充叠在渐变上，形成
/// “磨砂玻璃”的观感（FUI 目前没有原生背景模糊，这里的透明度和光晕是纯 CPU 合成）。
#[derive(Clone, Copy)]
pub(crate) struct Palette {
    pub(crate) window_from: Color,
    pub(crate) window_via: Color,
    pub(crate) window_to: Color,
    pub(crate) window_border: Color,
    pub(crate) glass: Color,
    pub(crate) glass_side: Color,
    pub(crate) card: Color,
    pub(crate) inner: Color,
    pub(crate) row: Color,
    pub(crate) border: Color,
    pub(crate) row_border: Color,
    pub(crate) accent_soft: Color,
    pub(crate) accent_border: Color,
    pub(crate) glow_a: Color,
    pub(crate) glow_b: Color,
    pub(crate) glow_c: Color,
    pub(crate) shadow: Color,
    pub(crate) drop_bg: Color,
    pub(crate) warning_soft: Color,
    pub(crate) log_bg: Color,
    pub(crate) log_border: Color,
    pub(crate) log_text: Color,
}

impl Palette {
    /// 窗口底色：三段线性渐变，整体保持很低的饱和度，不抢文字。
    pub(crate) fn window_gradient(&self) -> Gradient {
        Gradient::linear(135.0, self.window_from, self.window_to).via(self.window_via)
    }
}

/// 浅色配色（“晴空”）。数值参考 Winc 的浅色主题，但由 FUI 自己绘制。
const LIGHT_PALETTE: Palette = Palette {
    window_from: Color::hex(0xe7effc),
    window_via: Color::hex(0xf1eefb),
    window_to: Color::hex(0xe6f3f2),
    window_border: Color::hex(0xffffff).alpha(0.78),
    glass: Color::hex(0xffffff).alpha(0.70),
    glass_side: Color::hex(0xffffff).alpha(0.62),
    card: Color::hex(0xffffff).alpha(0.72),
    inner: Color::hex(0xeef3fb).alpha(0.78),
    row: Color::hex(0xffffff).alpha(0.72),
    border: Color::hex(0xd7dfed).alpha(0.86),
    row_border: Color::hex(0xdde5f1).alpha(0.72),
    accent_soft: Color::hex(0x3478f6).alpha(0.10),
    accent_border: Color::hex(0x3478f6).alpha(0.26),
    glow_a: Color::hex(0x86b6ff).alpha(0.61),
    glow_b: Color::hex(0xc7b2ff).alpha(0.48),
    glow_c: Color::hex(0x92e2d8).alpha(0.40),
    shadow: Color::hex(0x1d3158).alpha(0.10),
    drop_bg: Color::hex(0xeaf1fc).alpha(0.46),
    warning_soft: Color::hex(0xfff2df).alpha(0.92),
    log_bg: Color::hex(0x101620),
    log_border: Color::hex(0x243246),
    log_text: Color::hex(0xc7d5e8),
};

/// 深色配色（“暮蓝”）。半透明层用白色低透明度提亮，光晕更收敛。
const DARK_PALETTE: Palette = Palette {
    window_from: Color::hex(0x0e1220),
    window_via: Color::hex(0x151225),
    window_to: Color::hex(0x0c1720),
    window_border: Color::hex(0xffffff).alpha(0.11),
    glass: Color::hex(0xffffff).alpha(0.055),
    glass_side: Color::hex(0xffffff).alpha(0.045),
    card: Color::hex(0xffffff).alpha(0.055),
    inner: Color::hex(0x000000).alpha(0.20),
    row: Color::hex(0xffffff).alpha(0.045),
    border: Color::hex(0xffffff).alpha(0.10),
    row_border: Color::hex(0xffffff).alpha(0.06),
    accent_soft: Color::hex(0x6ea8ff).alpha(0.16),
    accent_border: Color::hex(0x6ea8ff).alpha(0.30),
    glow_a: Color::hex(0x3f7ae8).alpha(0.42),
    glow_b: Color::hex(0x8a63e8).alpha(0.30),
    glow_c: Color::hex(0x1a8f8a).alpha(0.26),
    shadow: Color::hex(0x000000).alpha(0.35),
    drop_bg: Color::hex(0xffffff).alpha(0.025),
    warning_soft: Color::hex(0xffb347).alpha(0.12),
    log_bg: Color::hex(0x080b12),
    log_border: Color::hex(0x1c2636),
    log_text: Color::hex(0xb5c6dc),
};

/// 选择当前明暗模式对应的配色。
pub(crate) fn palette(theme: &Theme) -> Palette {
    if theme.is_dark() {
        DARK_PALETTE
    } else {
        LIGHT_PALETTE
    }
}

/// 浅色 FUI 控件主题：蓝色主色、柔和的边框和低饱和中性色。
pub(crate) fn light() -> Theme {
    Theme {
        background: Color::hex(0xedf2fa),
        foreground: Color::hex(0x1c2030),
        surface: Color::hex(0xffffff),
        muted: Color::hex(0xeef1f7),
        muted_foreground: Color::hex(0x6b7387),
        border: Color::hex(0xdbe2ef),
        border_strong: Color::hex(0xbfc9dc),
        accent: Color::hex(0x3478f6),
        accent_hover: Color::hex(0x2b6ae4),
        accent_active: Color::hex(0x255bc8),
        accent_foreground: Color::hex(0xffffff),
        secondary: Color::hex(0xe7ecf6),
        secondary_foreground: Color::hex(0x1c2030),
        danger: Color::hex(0xdc3d43),
        danger_hover: Color::hex(0xc33339),
        danger_active: Color::hex(0xa92b31),
        danger_foreground: Color::hex(0xffffff),
        success: Color::hex(0x1f9d63),
        success_foreground: Color::hex(0xffffff),
        warning: Color::hex(0xb56b10),
        warning_foreground: Color::hex(0xffffff),
        ring: Color::hex(0x3478f6).alpha(0.28),
        shadow: Color::hex(0x1d3158).alpha(0.12),
        selection: Color::hex(0x3478f6).alpha(0.18),
        ..Theme::light()
    }
}

/// 深色 FUI 控件主题：稍亮的蓝色主色、足够的文字对比度。
pub(crate) fn dark() -> Theme {
    Theme {
        background: Color::hex(0x11141d),
        foreground: Color::hex(0xe4e9f4),
        surface: Color::hex(0x1b2030),
        muted: Color::hex(0x1b2030),
        muted_foreground: Color::hex(0x98a3b9),
        border: Color::hex(0x2c3448),
        border_strong: Color::hex(0x44506a),
        accent: Color::hex(0x6ea8ff),
        accent_hover: Color::hex(0x89baff),
        accent_active: Color::hex(0x4f91f0),
        accent_foreground: Color::hex(0xffffff),
        secondary: Color::hex(0x252d42),
        secondary_foreground: Color::hex(0xe4e9f4),
        danger: Color::hex(0xf06a70),
        danger_hover: Color::hex(0xff8a8f),
        danger_active: Color::hex(0xd45a60),
        danger_foreground: Color::hex(0x2a0a0c),
        success: Color::hex(0x5fc997),
        success_foreground: Color::hex(0x06251a),
        warning: Color::hex(0xf0bd6a),
        warning_foreground: Color::hex(0x2a1a05),
        ring: Color::hex(0x6ea8ff).alpha(0.32),
        shadow: Color::hex(0x000000).alpha(0.45),
        selection: Color::hex(0x6ea8ff).alpha(0.26),
        ..Theme::dark()
    }
}
