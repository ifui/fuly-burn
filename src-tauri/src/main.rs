#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod discprobe;
mod model;
mod staging;
mod sys;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "windows")]
mod windows;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tauri::{State, Window};

use model::*;

struct BurnState {
    running: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
}

/// 单实例锁句柄；`None` 表示锁文件本身不可用（不能因此阻止程序启动）。
struct InstanceGuard {
    #[allow(dead_code)]
    file: Option<std::fs::File>,
}

impl BurnState {
    fn new() -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }
}

// 所有涉及设备 I/O / 进程调用 / 文件遍历的命令都用 async + spawn_blocking
// 扔到线程池执行，避免阻塞主线程导致界面卡死。

#[tauri::command]
async fn list_devices() -> Result<Vec<DeviceInfo>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(target_os = "linux")]
        {
            linux::list_devices()
        }
        #[cfg(target_os = "windows")]
        {
            windows::list_devices()
        }
    })
    .await
    .map_err(|e| format!("后台任务失败: {e}"))?
}

#[tauri::command]
async fn probe_disc(device_id: String, device_path: String) -> Result<DiscInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(target_os = "linux")]
        {
            let _ = device_id;
            linux::probe_disc(&device_path)
        }
        #[cfg(target_os = "windows")]
        {
            let _ = device_path;
            windows::probe_disc(&device_id)
        }
    })
    .await
    .map_err(|e| format!("后台任务失败: {e}"))?
}

#[tauri::command]
async fn inspect_paths(paths: Vec<String>) -> Vec<PathInfo> {
    tauri::async_runtime::spawn_blocking(move || sys::inspect_paths(&paths))
        .await
        .unwrap_or_default()
}

#[tauri::command]
async fn get_privileges() -> PrivilegeInfo {
    let fallback = PrivilegeInfo {
        is_admin: false,
        platform: std::env::consts::OS.into(),
        detail: String::new(),
        can_elevate: false,
    };
    tauri::async_runtime::spawn_blocking(sys::privilege_info)
        .await
        .unwrap_or(fallback)
}

#[tauri::command]
async fn grant_access(device_path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(target_os = "linux")]
        {
            linux::grant_access(&device_path)
        }
        #[cfg(target_os = "windows")]
        {
            windows::grant_access(&device_path)
        }
    })
    .await
    .map_err(|e| format!("后台任务失败: {e}"))?
}

#[tauri::command]
async fn eject_disc(device_id: String, device_path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(target_os = "linux")]
        {
            let _ = device_id;
            linux::eject(&device_path)
        }
        #[cfg(target_os = "windows")]
        {
            let _ = device_path;
            windows::eject(&device_id)
        }
    })
    .await
    .map_err(|e| format!("后台任务失败: {e}"))?
}

fn run_burn(window: &Window, job: &BurnJob, cancel: &AtomicBool) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        linux::burn(window, job, cancel)
    }
    #[cfg(target_os = "windows")]
    {
        windows::burn(window, job, cancel)
    }
}

fn emit_final(window: &Window, result: &Result<(), String>) {
    let event = match result {
        Ok(()) => BurnEvent::phase("done", Some(100.0), "刻录完成，可以取出光盘了", "success"),
        Err(err) if err.as_str() == "已取消" => {
            BurnEvent::phase("cancelled", None, "刻录已取消", "warn")
        }
        Err(err) => BurnEvent::phase("error", None, err, "error"),
    };
    let _ = window.emit("burn:event", event);
}

#[tauri::command]
fn start_burn(window: Window, state: State<BurnState>, job: BurnJob) -> Result<(), String> {
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("已经在刻了，等它完成或先取消".into());
    }
    state.cancel.store(false, Ordering::SeqCst);

    let cancel = state.cancel.clone();
    let running = state.running.clone();
    let window = window.clone();

    std::thread::spawn(move || {
        let result = run_burn(&window, &job, &cancel);
        emit_final(&window, &result);
        running.store(false, Ordering::SeqCst);
    });

    Ok(())
}

#[tauri::command]
fn cancel_burn(state: State<BurnState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

// 前端上报视口尺寸：Linux 上 WebKitGTK 与窗口缩放系数偶发不一致，
// 导致页面挤在窗口左上角一小块，这里按比例补偿 WebKit 页面缩放。
#[tauri::command]
fn report_viewport(window: Window, width: f64, height: f64) {
    #[cfg(target_os = "linux")]
    linux::fix_viewport_scale(&window, width, height);
    #[cfg(not(target_os = "linux"))]
    let _ = (window, width, height);
}

// 单实例保护：桌面图标被重复点击时直接退出，不再起第二个进程。
// Linux 用文件锁（进程退出后内核自动释放），Windows 用命名互斥量，都不需要额外依赖。
#[cfg(target_os = "linux")]
fn acquire_single_instance() -> Option<InstanceGuard> {
    use std::os::unix::io::AsRawFd;

    extern "C" {
        fn flock(fd: i32, operation: i32) -> i32;
        fn getuid() -> u32;
    }
    const LOCK_EX: i32 = 2;
    const LOCK_NB: i32 = 4;

    // /tmp 是所有用户共享的，锁名带上 UID，避免一个用户正在运行就挡住其他用户。
    let uid = unsafe { getuid() };
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(std::env::temp_dir);
    let lock_path = dir.join(format!("fuly-burn-{uid}.lock"));
    let file = match std::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .open(&lock_path)
    {
        Ok(file) => file,
        Err(error) => {
            // 旧版本留下的锁文件可能属于其他用户；这不该让桌面点击静默无反应。
            eprintln!(
                "[fuly] 单实例锁不可用（{}）：{error}，继续启动",
                lock_path.display()
            );
            return Some(InstanceGuard { file: None });
        }
    };
    if unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) } == 0 {
        Some(InstanceGuard { file: Some(file) })
    } else {
        let error = std::io::Error::last_os_error();
        if error.kind() == std::io::ErrorKind::WouldBlock {
            None
        } else {
            // 文件系统不支持 flock 等异常情况同样放行，优先保证应用能打开。
            eprintln!("[fuly] 单实例锁不可用（{error}），继续启动");
            Some(InstanceGuard { file: None })
        }
    }
}

#[cfg(target_os = "windows")]
fn acquire_single_instance() -> Option<InstanceGuard> {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attrs: *mut c_void, owner: i32, name: *const u16) -> *mut c_void;
        fn GetLastError() -> u32;
    }
    const ERROR_ALREADY_EXISTS: u32 = 183;

    let name: Vec<u16> = "Local\\FulyBurn-single-instance\0".encode_utf16().collect();
    let handle = unsafe { CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr()) };
    // 创建失败时宁可放行，也不能让程序起不来；互斥量随进程退出自动释放
    if handle.is_null() {
        return Some(InstanceGuard { file: None });
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        None
    } else {
        Some(InstanceGuard { file: None })
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn acquire_single_instance() -> Option<InstanceGuard> {
    Some(InstanceGuard { file: None })
}

fn main() {
    #[cfg(target_os = "linux")]
    linux::prepare_launch();

    let instance_guard = acquire_single_instance();
    if instance_guard.is_none() {
        eprintln!("[fuly] 已经有一个实例在运行，本次启动退出");
        return;
    }

    tauri::Builder::default()
        .setup(|_app| {
            // 桌面快捷方式只与安装目录/用户目录有关，后台线程执行即可
            #[cfg(target_os = "linux")]
            std::thread::spawn(linux::ensure_desktop_shortcut);
            Ok(())
        })
        .manage(BurnState::new())
        .invoke_handler(tauri::generate_handler![
            list_devices,
            probe_disc,
            inspect_paths,
            get_privileges,
            grant_access,
            eject_disc,
            start_burn,
            cancel_burn,
            report_viewport
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
