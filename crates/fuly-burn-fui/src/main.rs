//! fuly刻录的桌面入口。

// 发布版使用图形子系统，避免双击后弹出黑色控制台；调试构建保留控制台方便看日志。
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use fuly_burn_fui::{FulyBurnApp, options};

fn main() -> Result<(), fui::Error> {
    #[cfg(target_os = "linux")]
    std::thread::spawn(fuly_burn_core::linux::ensure_desktop_shortcut);
    fui::run(options(), FulyBurnApp::new())
}
