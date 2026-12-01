#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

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

fn main() {
    tauri::Builder::default()
        .manage(BurnState::new())
        .invoke_handler(tauri::generate_handler![
            list_devices,
            probe_disc,
            inspect_paths,
            get_privileges,
            grant_access,
            start_burn,
            cancel_burn
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
