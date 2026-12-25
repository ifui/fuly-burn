//! fuly刻录的桌面入口。

use fuly_burn_fui::{FulyBurnApp, options};

fn main() -> Result<(), fui::Error> {
    fui::run(options(), FulyBurnApp::new())
}
