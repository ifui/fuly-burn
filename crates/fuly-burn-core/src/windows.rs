use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::model::*;
use crate::staging::{resolve_archive_folder, Stage};
use crate::sys;

const IMAPI_SCRIPT: &str = include_str!("../scripts/imapi.ps1");

fn emit(report: &dyn Fn(BurnEvent), event: BurnEvent) {
    report(event);
}

fn log(report: &dyn Fn(BurnEvent), message: &str, level: &str) {
    emit(report, BurnEvent::log(message, level));
}

fn phase(report: &dyn Fn(BurnEvent), name: &str, percent: f64, message: &str, level: &str) {
    emit(
        report,
        BurnEvent::phase(name, Some(percent), message, level),
    );
}

/// 把内嵌的 IMAPI2 脚本释放到临时目录（带 UTF-8 BOM，Windows PowerShell 才能正确读中文）。
///
/// 释放只有第一次生效：并发调用（例如两个测试同时探测）拿到同一路径，不会互相读到
/// 正在被另一个调用截断重写的半截文件。
fn ensure_script() -> Result<PathBuf, String> {
    static SCRIPT: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    SCRIPT
        .get_or_init(|| {
            let dir = std::env::temp_dir().join("fuly-burn");
            fs::create_dir_all(&dir).map_err(|e| format!("创建临时目录失败：{e}"))?;
            let path = dir.join("imapi.ps1");
            let stale = fs::read_to_string(&path)
                .map(|old| old != IMAPI_SCRIPT)
                .unwrap_or(true);
            if stale {
                fs::write(&path, IMAPI_SCRIPT).map_err(|e| format!("写入 IMAPI2 脚本失败：{e}"))?;
            }
            Ok(path)
        })
        .clone()
}

fn ps_args(script: &Path, action: &str, job: Option<&Path>) -> Vec<String> {
    let mut args = vec![
        "-NoProfile".to_string(),
        "-NonInteractive".to_string(),
        "-STA".to_string(),
        "-ExecutionPolicy".to_string(),
        "Bypass".to_string(),
        "-File".to_string(),
        script.to_string_lossy().to_string(),
        "-Action".to_string(),
        action.to_string(),
    ];
    if let Some(job) = job {
        args.push("-JobFile".to_string());
        args.push(job.to_string_lossy().to_string());
    }
    args
}

fn as_refs(args: &[String]) -> Vec<&str> {
    args.iter().map(|s| s.as_str()).collect()
}

#[derive(Deserialize, Default)]
struct WinProbe {
    #[serde(default)]
    recorders: Vec<WinRecorder>,
    #[serde(default)]
    errors: Vec<WinProbeError>,
}

#[derive(Deserialize, Default)]
struct WinProbeError {
    #[serde(default)]
    message: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct WinRecorder {
    #[serde(default)]
    id: String,
    #[serde(default)]
    vendor: String,
    #[serde(default)]
    product: String,
    #[serde(default)]
    revision: String,
    #[serde(default)]
    drive: String,
    #[serde(default)]
    media: WinMedia,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct WinMedia {
    #[serde(default)]
    present: bool,
    #[serde(default)]
    supported: bool,
    #[serde(default)]
    blank: bool,
    #[serde(default)]
    appendable: bool,
    #[serde(default)]
    finalized: bool,
    #[serde(default)]
    rewritable: bool,
    #[serde(default)]
    write_protected: bool,
    #[serde(default)]
    physical_type: i64,
    #[serde(default)]
    status: i64,
    #[serde(default)]
    total_sectors: i64,
    #[serde(default)]
    free_sectors: i64,
    #[serde(default)]
    media_type: String,
    #[serde(default)]
    label: String,
    #[serde(default)]
    used_bytes: i64,
    #[serde(default)]
    error: String,
    #[serde(default)]
    fs: String,
    #[serde(default)]
    files: Vec<String>,
}

fn probe_all(action: &str) -> Result<WinProbe, String> {
    let script = ensure_script()?;
    let args = ps_args(&script, action, None);
    let (text, code) =
        sys::run_capture("powershell.exe", &as_refs(&args)).ok_or("没法启动 PowerShell")?;
    if code != 0 {
        return Err(format!("IMAPI2 探测失败：{}", text.trim()));
    }
    let line = text
        .lines()
        .find(|line| line.starts_with("@@XF@@"))
        .ok_or_else(|| format!("无法解析 IMAPI2 输出：{}", text.trim()))?;
    serde_json::from_str::<WinProbe>(&line[6..]).map_err(|e| format!("解析 IMAPI2 输出失败：{e}"))
}

fn is_access_denied(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("0x80070005") || lower.contains("e_access_denied")
}

/// 把 IMAPI 逐个设备初始化失败的原因变成可操作提示，避免把“无权限/设备不可用”误报为没有刻录机。
fn probe_error_message(errors: &[WinProbeError]) -> Option<String> {
    if errors.is_empty() {
        return None;
    }
    let messages: Vec<&str> = errors
        .iter()
        .map(|error| error.message.trim())
        .filter(|message| !message.is_empty())
        .collect();
    if messages.is_empty() {
        return Some(format!(
            "检测到 {} 个刻录设备，但 Windows 没有提供失败原因。请尝试以管理员身份运行，或重新插拔刻录机后刷新。",
            errors.len()
        ));
    }
    Some(
        if messages.iter().any(|message| is_access_denied(message)) {
            format!(
            "检测到 {} 个刻录设备，但 Windows 拒绝访问（0x80070005）。请尝试以管理员身份运行，或重新插拔刻录机后刷新。",
            errors.len()
        )
        } else {
            format!(
                "检测到 {} 个刻录设备，但无法访问：{}",
                errors.len(),
                messages[0]
            )
        },
    )
}

pub fn list_devices() -> Result<Vec<DeviceInfo>, String> {
    // 轻量动作：只取设备身份与有无盘片，读盘目录（慢）留给 probe_disc
    let probe = probe_all("devices")?;
    if probe.recorders.is_empty() {
        if let Some(message) = probe_error_message(&probe.errors) {
            return Err(message);
        }
    }
    Ok(probe
        .recorders
        .iter()
        .map(|recorder| {
            let vendor = recorder.vendor.trim().to_string();
            let model = recorder.product.trim().to_string();
            let name = format!("{vendor} {model}").trim().to_string();
            let drive = recorder.drive.trim().to_string();
            DeviceInfo {
                id: recorder.id.clone(),
                path: if drive.is_empty() {
                    "刻录机".into()
                } else {
                    drive.clone()
                },
                name: if name.is_empty() {
                    "光盘刻录机".into()
                } else {
                    name
                },
                vendor,
                model,
                drive_letter: if drive.is_empty() { None } else { Some(drive) },
                accessible: true,
                media_present: recorder.media.present,
            }
        })
        .collect())
}

pub fn probe_disc(device_id: &str) -> Result<DiscInfo, String> {
    let probe = probe_all("probe")?;
    let Some(recorder) = probe.recorders.iter().find(|r| r.id == device_id) else {
        if let Some(message) = probe_error_message(&probe.errors) {
            return Err(message);
        }
        return Ok(no_media("没有找到该刻录机，请点击刷新"));
    };
    let media = &recorder.media;
    if !media.present || !media.supported {
        let message = if media.error.trim().is_empty() {
            "光驱中没有光盘"
        } else {
            media.error.trim()
        };
        return Ok(no_media(message));
    }

    let state = if media.blank {
        "blank"
    } else if media.finalized {
        "closed"
    } else if media.appendable {
        "appendable"
    } else {
        "unknown"
    };
    let capacity = if media.total_sectors > 0 {
        media.total_sectors as u64 * 2048
    } else {
        0
    };
    // 已用空间优先用“整盘扇区 - 剩余扇区”计算：IMAPI 的 UsedBlocks 对多会话/UDF
    // 盘只反映当前文件系统镜像，会明显偏小或偏大。
    // freeSectors=0 是读取失败/介质未就绪，不能按“整盘已用”计算；
    // 空白盘已用一律 0，状态位比扇区差值更可靠。
    let sector_used = if !media.blank
        && media.total_sectors > 0
        && media.free_sectors > 0
        && media.free_sectors < media.total_sectors
    {
        Some((media.total_sectors - media.free_sectors) as u64 * 2048)
    } else {
        None
    };
    let used = sector_used
        .filter(|value| *value > 0)
        .or_else(|| (media.used_bytes > 0).then_some(media.used_bytes as u64))
        .unwrap_or(0);
    let used = if capacity > 0 {
        used.min(capacity)
    } else {
        used
    };
    // 空白盘的定义就是没有已写数据，任何来源的已用值都不可信
    let used = if media.blank { 0 } else { used };
    let media_type = if media.media_type.trim().is_empty() {
        "未知媒体".to_string()
    } else {
        media.media_type.clone()
    };
    let family = family_of(&media_type, media.physical_type, capacity);
    let rewritable = media.rewritable || media_type.to_lowercase().contains("rw");

    Ok(DiscInfo {
        present: true,
        state: state.to_string(),
        media_type: media_type.clone(),
        family,
        rewritable,
        capacity_bytes: capacity,
        used_bytes: used,
        label: media.label.trim().to_string(),
        sessions: if media.blank { 0 } else { 1 },
        write_protected: media.write_protected,
        message: state_message(state, media.write_protected),
        fs: media.fs.trim().to_string(),
        files: mark_directories(&media.files, |name| {
            is_mounted_directory(&recorder.drive, name)
        }),
    })
}

/// IMAPI 的 PowerShell COM 根目录条目把目录也报告为普通文件项；挂载后的 Windows 文件系统
/// 才保留目录属性。用已挂载盘符补齐目录标记，保留 IMAPI 已经给出的 `/`，不重复追加。
fn mark_directories(files: &[String], mut is_dir: impl FnMut(&str) -> bool) -> Vec<String> {
    files
        .iter()
        .map(|name| {
            if name.ends_with('/') || !is_dir(name) {
                name.clone()
            } else {
                format!("{name}/")
            }
        })
        .collect()
}

fn is_mounted_directory(drive: &str, name: &str) -> bool {
    if drive.is_empty() {
        return false;
    }
    let path = format!(
        "{}\\{}",
        drive.trim_end_matches('\\'),
        name.trim_end_matches('/')
    );
    fs::metadata(path).is_ok_and(|meta| meta.is_dir())
}

fn no_media(message: &str) -> DiscInfo {
    DiscInfo {
        present: false,
        state: "no-media".into(),
        media_type: "未检测到光盘".into(),
        family: "unknown".into(),
        rewritable: false,
        capacity_bytes: 0,
        used_bytes: 0,
        label: String::new(),
        sessions: 0,
        write_protected: false,
        message: message.into(),
        fs: String::new(),
        files: Vec::new(),
    }
}

fn state_message(state: &str, write_protected: bool) -> String {
    let base = match state {
        "blank" => "空白盘，直接刻",
        "appendable" => "有数据，可以续刻",
        "closed" => "已封盘，不能再写",
        "unknown" => "内容识别不了，多半不是数据盘",
        _ => "没有可刻录的光盘",
    };
    if write_protected {
        format!("{base}（已写保护）")
    } else {
        base.to_string()
    }
}

fn family_of(media_type: &str, physical_type: i64, capacity: u64) -> String {
    if (1..=3).contains(&physical_type) {
        return "cd".into();
    }
    if (4..=14).contains(&physical_type) {
        return "dvd".into();
    }
    if (19..=24).contains(&physical_type) {
        return "bd".into();
    }
    let lower = media_type.to_lowercase();
    if lower.contains("bd") || lower.contains("blu") {
        "bd".into()
    } else if lower.contains("cd") {
        "cd".into()
    } else if lower.contains("dvd") {
        "dvd".into()
    } else if capacity > 0 && capacity < 1_000_000_000 {
        "cd".into()
    } else if capacity >= 30_000_000_000 {
        "bd".into()
    } else if capacity > 0 {
        "dvd".into()
    } else {
        "unknown".into()
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct PsJob<'a> {
    device_id: &'a str,
    stage_dir: &'a str,
    hide: &'a [String],
    append: bool,
    close_disc: bool,
    label: &'a str,
    iso9660: bool,
    joliet: bool,
    udf: bool,
    speed: u32,
    eject: bool,
}

pub fn burn(report: &dyn Fn(BurnEvent), job: &BurnJob, cancel: &AtomicBool) -> Result<(), String> {
    if job.paths.is_empty() {
        return Err("先添加要刻的内容".into());
    }
    for path in &job.paths {
        if !Path::new(path).exists() {
            return Err(format!("路径不存在：{path}"));
        }
    }

    // 先确认真的有盘，避免把几个 GB 的数据整理完才发现光驱是空的。
    let disc = probe_disc(&job.device_id)?;
    if !disc.present {
        return Err(disc.message);
    }

    let archive_folder = match job.archive_folder.as_deref() {
        Some(base) => {
            // 不续刻或空白盘不占位；续刻已有数据的盘才须避开仍保留的原项
            let existing: &[String] = if job.append && disc.state != "blank" {
                &disc.files
            } else {
                &[]
            };
            Some(resolve_archive_folder(base, existing)?)
        }
        None => None,
    };
    let stage = Stage::build(&job.paths, archive_folder.as_deref())?;
    if let Some(folder) = &archive_folder {
        log(report, &format!("本次内容放入文件夹：{folder}/"), "info");
    }
    let stage_dir = stage.tree.to_string_lossy().to_string();

    let script = ensure_script()?;
    let job_file = std::env::temp_dir().join(format!("fuly-burn-job-{}.json", std::process::id()));
    let payload = PsJob {
        device_id: &job.device_id,
        stage_dir: &stage_dir,
        hide: &job.hide,
        append: job.append,
        close_disc: job.close_disc,
        label: &job.label,
        iso9660: job.iso9660,
        joliet: job.joliet,
        udf: job.udf,
        speed: job.speed,
        eject: job.eject,
    };
    let json = serde_json::to_string(&payload).map_err(|e| format!("序列化刻录任务失败：{e}"))?;
    fs::write(&job_file, json).map_err(|e| format!("写入刻录任务失败：{e}"))?;

    let args = ps_args(&script, "burn", Some(&job_file));
    let mut last_error = String::new();

    phase(report, "preparing", 2.0, "准备中…", "info");
    let code = sys::run_stream("powershell.exe", &args, cancel, |line| {
        let line = line.trim();
        if line.is_empty() {
            return;
        }
        if let Some(message) = line.strip_prefix("LOG ") {
            log(report, message, "info");
            return;
        }
        if let Some(value) = line.strip_prefix("PROGRESS ") {
            if let Ok(percent) = value.trim().parse::<f64>() {
                phase(
                    report,
                    "writing",
                    percent,
                    &format!("写入 {percent:.0}%"),
                    "info",
                );
            }
            return;
        }
        if let Some(message) = line.strip_prefix("ERROR ") {
            last_error = message.to_string();
            log(report, message, "error");
            return;
        }
        log(report, line, "info");
    });

    let _ = fs::remove_file(&job_file);
    let code = code?;
    if code != 0 {
        return Err(if last_error.is_empty() {
            format!("IMAPI2 刻录失败（退出码 {code}）")
        } else {
            last_error
        });
    }
    Ok(())
}

pub fn eject(device_id: &str) -> Result<(), String> {
    let script = ensure_script()?;
    let mut args = ps_args(&script, "eject", None);
    args.push("-DeviceId".to_string());
    args.push(device_id.to_string());
    let (text, code) =
        sys::run_capture("powershell.exe", &as_refs(&args)).ok_or("没法启动 PowerShell")?;
    if code != 0 {
        let message = text
            .lines()
            .find_map(|line| line.trim().strip_prefix("ERROR "))
            .unwrap_or("弹出光盘失败");
        return Err(message.to_string());
    }
    Ok(())
}

pub fn grant_access(_device_path: &str) -> Result<String, String> {
    Ok("Windows 下通过 IMAPI2 直接访问刻录机，无需额外授权。".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn releases_script_with_utf8_bom() {
        let path = ensure_script().expect("释放脚本失败");
        let bytes = fs::read(&path).expect("读取脚本失败");
        assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF]);
    }

    #[test]
    fn probe_reports_devices_or_an_actionable_error() {
        match list_devices() {
            Ok(devices) => println!("detected devices: {devices:?}"),
            Err(error) => {
                assert!(
                    error.contains("拒绝访问") || error.contains("无法访问"),
                    "unexpected probe error: {error}"
                );
                println!("probe unavailable on this machine: {error}");
            }
        }
    }

    #[test]
    fn reports_device_access_denied_instead_of_an_empty_list() {
        let probe: WinProbe = serde_json::from_str(
            r#"{"recorders":[],"errors":[{"id":"one","message":"Access is denied. (0x80070005)"},{"id":"two","message":"Access is denied. (0x80070005)"}]}"#,
        )
        .expect("解析探测 JSON 失败");
        assert!(probe.recorders.is_empty());
        let message = probe_error_message(&probe.errors).expect("应返回设备访问错误");
        assert!(message.contains("2 个刻录设备"));
        assert!(message.contains("拒绝访问"));
        assert!(message.contains("0x80070005"));
    }

    #[test]
    fn reports_other_device_errors_with_their_detail() {
        let errors = vec![WinProbeError {
            message: "设备尚未就绪 (0x80070015)".into(),
        }];
        let message = probe_error_message(&errors).expect("应返回设备错误");
        assert!(message.contains("无法访问"));
        assert!(message.contains("设备尚未就绪"));
    }

    #[test]
    fn no_device_errors_is_not_an_error() {
        assert_eq!(probe_error_message(&[]), None);
    }

    #[test]
    fn marks_mounted_directories_without_duplicating_suffixes() {
        let files = vec![
            "120802".to_string(),
            "OLD.TXT".to_string(),
            "DIR/".to_string(),
        ];
        let marked = mark_directories(&files, |name| name == "120802" || name == "DIR");
        assert_eq!(marked, vec!["120802/", "OLD.TXT", "DIR/"]);
    }

    #[test]
    fn marks_files_and_directories_from_the_mounted_filesystem() {
        let root =
            std::env::temp_dir().join(format!("fuly-burn-mark-directory-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("folder")).expect("创建测试目录失败");
        fs::write(root.join("file.txt"), b"x").expect("写入测试文件失败");
        let drive = root.to_string_lossy();
        let files = vec![
            "file.txt".to_string(),
            "folder".to_string(),
            "folder/".to_string(),
        ];
        let marked = mark_directories(&files, |name| is_mounted_directory(&drive, name));
        let _ = fs::remove_dir_all(&root);
        assert_eq!(marked, vec!["file.txt", "folder/", "folder/"]);
    }
}
