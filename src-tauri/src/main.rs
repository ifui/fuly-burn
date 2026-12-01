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

#[tauri::command]
fn list_devices() -> Result<Vec<DeviceInfo>, String> {
    #[cfg(target_os = "linux")]
    {
        linux::list_devices()
    }
    #[cfg(target_os = "windows")]
    {
        windows::list_devices()
    }
}

#[tauri::command]
fn probe_disc(device_id: String, device_path: String) -> Result<DiscInfo, String> {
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
}

#[tauri::command]
fn inspect_paths(paths: Vec<String>) -> Vec<PathInfo> {
    sys::inspect_paths(&paths)
}

#[tauri::command]
fn get_privileges() -> PrivilegeInfo {
    sys::privilege_info()
}

#[tauri::command]
fn grant_access(device_path: String) -> Result<String, String> {
    #[cfg(target_os = "linux")]
    {
        linux::grant_access(&device_path)
    }
    #[cfg(target_os = "windows")]
    {
        windows::grant_access(&device_path)
    }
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
