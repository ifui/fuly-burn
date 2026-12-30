//! fuly刻录的核心业务层。
//!
//! 这里只放与界面无关的光盘业务：设备与光盘探测、待刻内容的暂存与日期归档、
//! 刻录/擦除/取消、权限查询。它不依赖任何 GUI 框架（旧 Tauri 壳与新的 FUI 壳
//! 共用同一份实现）。
//!
//! 刻录进度通过一个调用方提供的报告函数回传：每次调用都是同步的，可能在后台
//! 线程里发生。界面壳负责把事件放进自己的队列并唤醒重绘（FUI 版用 [`Waker`]）。
//!
//! [`Waker`]: https://docs.rs/fui

mod discprobe;
pub mod model;
pub mod staging;
pub mod sys;

#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod unix;
#[cfg(target_os = "windows")]
pub mod windows;

use std::sync::atomic::AtomicBool;

pub use model::{BurnEvent, BurnJob, DeviceInfo, DiscInfo, PathInfo, PrivilegeInfo};

/// 列出可用的刻录机。
///
/// 在 Linux 上每次调用都会扫描 `/sys/class/...` 等系统信息；在 Windows 上会
/// 启动一次 PowerShell 查询 IMAPI2。调用方应放到后台线程执行。
///
/// # Errors
///
/// 系统探测工具不可用或返回无法解析的输出时返回中文错误文本。
pub fn list_devices() -> Result<Vec<DeviceInfo>, String> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        unix::list_devices()
    }
    #[cfg(target_os = "windows")]
    {
        windows::list_devices()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        Err("当前系统暂不支持光盘操作".into())
    }
}

/// 探测一张光盘的状态与根目录内容。
///
/// `device_id` 是 [`DeviceInfo::id`]，`device_path` 是 [`DeviceInfo::path`]；
/// 两个平台各用其中一个。
///
/// # Errors
///
/// 光驱打不开、或者系统探测工具失败时返回中文错误文本。
pub fn probe_disc(device_id: &str, device_path: &str) -> Result<DiscInfo, String> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        unix::probe_disc(device_id, device_path)
    }
    #[cfg(target_os = "windows")]
    {
        let _ = device_path;
        windows::probe_disc(device_id)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        let _ = (device_id, device_path);
        Err("当前系统暂不支持光盘操作".into())
    }
}

/// 读取每个路径的名称、大小与是否存在（拖入的文件/文件夹）。
#[must_use]
pub fn inspect_paths(paths: &[String]) -> Vec<PathInfo> {
    sys::inspect_paths(paths)
}

/// 查询当前进程的权限状态（是否管理员、能否提权授权设备）。
#[must_use]
pub fn privilege_info() -> PrivilegeInfo {
    sys::privilege_info()
}

/// 为当前用户授予设备访问权限（Linux 上走 pkexec/sudo 安装 udev 规则；
/// macOS 没有单独的设备授权步骤，刻录/擦除时会弹出系统管理员授权框）。
///
/// # Errors
///
/// 授权程序不可用或用户取消时返回中文错误文本。
pub fn grant_access(device_path: &str) -> Result<String, String> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        unix::grant_access(device_path)
    }
    #[cfg(target_os = "windows")]
    {
        let _ = device_path;
        windows::grant_access(device_path)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        let _ = device_path;
        Err("当前系统暂不支持光盘操作".into())
    }
}

/// 弹出光盘。
///
/// # Errors
///
/// 设备忙或系统弹盘命令失败时返回中文错误文本。
pub fn eject(device_id: &str, device_path: &str) -> Result<(), String> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        unix::eject(device_id, device_path)
    }
    #[cfg(target_os = "windows")]
    {
        let _ = device_path;
        windows::eject(device_id)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        let _ = (device_id, device_path);
        Err("当前系统暂不支持光盘操作".into())
    }
}

/// 执行一次刻录任务，直到成功、取消或失败。
///
/// `report` 会在后台线程中被同步调用，参数是一条 [`BurnEvent`]：日志行、
/// 阶段与百分比。它必须是 `Send + Sync` 的（`&dyn Fn` 默认要求 `Sync`），
/// 里面只做入队和唤醒，不要碰 UI。
///
/// # Errors
///
/// 任务本身返回中文错误文本；用户取消时返回 `"已取消"`。调用方负责把
/// `Err("已取消")` 映射成“已取消”阶段而不是错误。
pub fn burn(report: &dyn Fn(BurnEvent), job: &BurnJob, cancel: &AtomicBool) -> Result<(), String> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        unix::burn(report, job, cancel)
    }
    #[cfg(target_os = "windows")]
    {
        windows::burn(report, job, cancel)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        let _ = (report, job, cancel);
        Err("当前系统暂不支持光盘操作".into())
    }
}
