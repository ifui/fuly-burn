// Copyright 2014-2021 The winit contributors
// Copyright 2021-2023 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0

use gdk::Display;

use crate::{
  dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize},
  monitor::{MonitorHandle as RootMonitorHandle, VideoMode as RootVideoMode},
};

// 麒麟 V4 的系统 GTK 只有 3.18，没有 3.22 才加入的 GdkMonitor / gdk_display_get_monitor 一族；
// 这里改回 3.0 起就存在的 GdkScreen 显示器接口（3.22 中标记为 deprecated），行为等价。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MonitorHandle {
  screen: gdk::Screen,
  // We have to store the monitor number in GdkScreen despite
  // it's deprecated. Otherwise, there's no way to set it in
  // GtkWindow in Gtk3.
  pub(crate) number: i32,
}

// 这些 GdkScreen 显示器接口在 3.22 里被标记为 deprecated，但 3.18 上仍可用，
// 因此整个 impl 统一放开 deprecated 警告。
#[allow(deprecated)]
impl MonitorHandle {
  pub fn new(display: &gdk::Display, number: i32) -> Option<Self> {
    let screen = display.default_screen();
    if number < 0 || number >= screen.n_monitors() {
      return None;
    }
    Some(Self { screen, number })
  }

  #[inline]
  pub fn name(&self) -> Option<String> {
    self
      .screen
      .monitor_plug_name(self.number)
      .map(|s| s.as_str().to_string())
  }

  #[inline]
  pub fn size(&self) -> PhysicalSize<u32> {
    let rect = self.screen.monitor_geometry(self.number);
    LogicalSize {
      width: rect.width() as u32,
      height: rect.height() as u32,
    }
    .to_physical(self.scale_factor())
  }

  #[inline]
  pub fn position(&self) -> PhysicalPosition<i32> {
    let rect = self.screen.monitor_geometry(self.number);
    LogicalPosition {
      x: rect.x(),
      y: rect.y(),
    }
    .to_physical(self.scale_factor())
  }

  #[inline]
  pub fn scale_factor(&self) -> f64 {
    let scale = self.screen.monitor_scale_factor(self.number);
    scale as f64
  }

  #[inline]
  pub fn video_modes(&self) -> Box<dyn Iterator<Item = RootVideoMode>> {
    Box::new(Vec::new().into_iter())
  }
}

unsafe impl Send for MonitorHandle {}
unsafe impl Sync for MonitorHandle {}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VideoMode;

impl VideoMode {
  #[inline]
  pub fn size(&self) -> PhysicalSize<u32> {
    panic!("VideoMode is unsupported on Linux.")
  }

  #[inline]
  pub fn bit_depth(&self) -> u16 {
    panic!("VideoMode is unsupported on Linux.")
  }

  #[inline]
  pub fn refresh_rate(&self) -> u16 {
    panic!("VideoMode is unsupported on Linux.")
  }

  #[inline]
  pub fn monitor(&self) -> RootMonitorHandle {
    panic!("VideoMode is unsupported on Linux.")
  }
}

#[allow(deprecated)]
pub fn from_point(display: &Display, x: f64, y: f64) -> Option<MonitorHandle> {
  let number = display.default_screen().monitor_at_point(x as i32, y as i32);
  MonitorHandle::new(display, number)
}
