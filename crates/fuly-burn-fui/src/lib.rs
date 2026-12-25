//! fuly刻录的原生 FUI 界面。
//!
//! `fuly-burn-core` 负责光盘设备与刻录进程，这个 crate 只做界面与交互：
//! 侧栏的刻录机/光盘状态、文件列表、归档命名设置、刻录设置与进度窗口。
//! 公开入口是 [`FulyBurnApp`]，配合 `fui::run` 在无 GPU、无 WebView 的窗口里运行。

use fui::{Bitmap, Locale, Options};

pub mod app;
pub mod archive;
pub mod format;
pub mod settings;
mod theme;
mod view;

#[cfg(test)]
mod tests;

pub use app::FulyBurnApp;

/// 主窗口图标（PNG，512×512，随二进制内嵌，运行时不需要外部资源文件）。
const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

/// 桌面入口与测试共用的窗口选项：中文界面、980×760、最小 720×560，带应用图标。
///
/// 窗口不带系统标题栏，由界面自己画标题栏和窗口按钮（最小化/最大化/关闭），
/// 根布局用圆角裁切并通过半透明窗口呈现圆角外的透明区域。浅色和深色控件主题
/// 都来自 [`theme`]，按系统明暗模式选择。
///
/// 图标解码失败时仍会返回可用的窗口选项（只是没有图标），不会让程序启动失败。
pub fn options() -> Options {
    let options = Options::new("fuly刻录")
        .app_id("com.fu.fuly-burn")
        .size(980, 760)
        .min_size(720, 560)
        .decorations(false)
        .transparent(true)
        .themes(theme::light(), theme::dark())
        .locale(Locale::zh_cn());
    match Bitmap::from_png(ICON_PNG) {
        Ok(icon) => options.icon(icon),
        Err(_) => options,
    }
}
