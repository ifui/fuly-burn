//! macOS 平台后端。
//!
//! 设备枚举与介质信息来自系统自带的 `drutil`；刻录/擦除复用 dvd+rw-tools /
//! cdrtools 提供的命令行工具（`brew install xorriso dvd+rw-tools cdrtools`）。
//! 原始光盘设备默认只有 root（或 operator 组）可写：刻录/擦除会通过系统自带的
//! osascript 弹出管理员授权框，授权后由 root 身份的包装脚本运行工具并回报进度。

use std::path::Path;
use std::sync::atomic::AtomicBool;

use crate::discprobe;
use crate::model::{DeviceInfo, DiscInfo};
use crate::sys;

fn drive_number(device_id: &str) -> Option<u32> {
    device_id.strip_prefix("drutil:")?.parse().ok()
}

fn drutil(args: &[&str]) -> Option<(String, i32)> {
    sys::run_capture("drutil", args)
}

/// 读取 `drutil -drive N status`。cmd 的退出码不作为判断依据：空光驱时
/// drutil 也可能返回非 0，只要输出能解析就按“没有盘”处理。
fn status_for(index: u32) -> Result<discprobe::DrutilStatus, String> {
    let index = index.to_string();
    let Some((text, _)) = drutil(&["-drive", index.as_str(), "status"]) else {
        return Err("无法运行系统命令 drutil，不能读取光驱状态".into());
    };
    if text.trim().is_empty() {
        return Err("读取光驱状态失败，请重新选择刻录机".into());
    }
    Ok(discprobe::parse_drutil_status(&text))
}

/// 列出内置/USB 光驱。序号从 1 开始，对应 `drutil -drive N`。
pub fn list_devices() -> Result<Vec<DeviceInfo>, String> {
    let Some((text, _)) = drutil(&["list"]) else {
        return Err("无法运行系统命令 drutil，不能读取光驱列表".into());
    };
    let mut devices = Vec::new();
    for drive in discprobe::parse_drutil_list(&text) {
        let status = status_for(drive.index).unwrap_or_default();
        let has_disk = status.disk.is_some();
        let path = if has_disk {
            status
                .disk
                .as_deref()
                .and_then(discprobe::drutil_raw_device)
                .unwrap_or_else(|| format!("光驱 {}", drive.index))
        } else {
            format!("光驱 {}", drive.index)
        };
        // 有盘时看原始设备节点是否可写；空光驱（还没有设备节点）不显示权限警告。
        let accessible = if has_disk && path.starts_with("/dev/") {
            Path::new(&path)
                .metadata()
                .map(|meta| !meta.permissions().readonly())
                .unwrap_or(true)
        } else {
            true
        };
        let model = drive.product.clone();
        let vendor = drive.vendor.clone();
        let name = format!("{vendor} {model}").trim().to_string();
        devices.push(DeviceInfo {
            id: format!("drutil:{}", drive.index),
            path,
            name: if name.is_empty() {
                format!("光驱 {}", drive.index)
            } else {
                name
            },
            vendor,
            model,
            drive_letter: None,
            accessible,
            media_present: has_disk,
        });
    }
    Ok(devices)
}

/// 按驱动器序号重新解析当前插入光盘的原始设备节点（`/dev/rdiskN`）。
/// 每次刻录前都要调用：用户可能在界面刷新前换了盘，设备号会变。
pub(crate) fn resolve_device(device_id: &str) -> Result<String, String> {
    let index = drive_number(device_id).ok_or("无法识别的刻录机，请重新选择")?;
    let status = status_for(index)?;
    let Some(disk) = status.disk.as_deref() else {
        return Err("光驱里没有盘".into());
    };
    discprobe::drutil_raw_device(disk).ok_or_else(|| "未能识别光驱设备，请重新选择刻录机".into())
}

/// 通过 `diskutil info` 读当前挂载点（自动挂载的数据盘通常在 /Volumes 下）。
fn mount_point(dev: &str) -> Option<String> {
    let whole = discprobe::drutil_whole_disk(dev)?;
    let (text, _) = sys::run_capture("diskutil", &["info", whole.as_str()])?;
    for line in text.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("mount point:") {
            let value = trimmed["mount point:".len()..].trim();
            if value.starts_with('/') {
                return Some(value.to_string());
            }
        }
    }
    None
}

/// 盘上已有的顶层条目。优先从挂载点读；未挂载或读不到时退回 xorriso。
fn disc_files(dev: &str) -> Vec<String> {
    if let Some(root) = mount_point(dev) {
        if let Ok(entries) = std::fs::read_dir(&root) {
            let mut names: Vec<String> = Vec::new();
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
                names.push(if is_dir { format!("{name}/") } else { name });
            }
            names.sort();
            return names;
        }
    }
    crate::unix::disc_files(dev)
}

fn is_mounted(whole: &str) -> Option<bool> {
    let (text, _) = sys::run_capture("diskutil", &["info", whole])?;
    for line in text.lines() {
        let lower = line.trim().to_ascii_lowercase();
        if lower.starts_with("mounted:") {
            return Some(lower.contains("yes"));
        }
    }
    None
}

/// 卸载整盘。返回是否已确认不再挂载（未挂载也算成功）。
pub(crate) fn unmount(dev: &str) -> bool {
    let Some(whole) = discprobe::drutil_whole_disk(dev) else {
        return false;
    };
    if matches!(is_mounted(&whole), Some(false)) {
        return true;
    }
    if sys::run_capture("diskutil", &["unmountDisk", whole.as_str()])
        .is_some_and(|(_, code)| code == 0)
    {
        return true;
    }
    matches!(is_mounted(&whole), Some(false))
}

/// 弹出已知设备节点里的光盘（燃烧结束后可选动作）。
pub(crate) fn eject(dev: &str) -> Result<(), String> {
    let Some(whole) = discprobe::drutil_whole_disk(dev) else {
        return Err("未能弹出光盘，请手动弹出".into());
    };
    if sys::run_capture("diskutil", &["eject", whole.as_str()]).is_some_and(|(_, code)| code == 0) {
        return Ok(());
    }
    Err("未能弹出光盘，请手动弹出".into())
}

/// 用户点击“弹出”时按驱动器序号弹出（设备号可能已变化）。
pub(crate) fn eject_drive(device_id: &str) -> Result<(), String> {
    let Some(index) = drive_number(device_id) else {
        return Err("未能弹出光盘，请手动弹出".into());
    };
    let index = index.to_string();
    if sys::run_capture("drutil", &["-drive", index.as_str(), "eject"])
        .is_some_and(|(_, code)| code == 0)
    {
        return Ok(());
    }
    if let Ok(status) = status_for(index.parse().unwrap_or(0)) {
        if let Some(dev) = status
            .disk
            .as_deref()
            .and_then(discprobe::drutil_raw_device)
        {
            if eject(&dev).is_ok() {
                return Ok(());
            }
        }
    }
    Err("未能弹出光盘，请手动弹出".into())
}

/// 探测某台光驱里的光盘。
pub(crate) fn probe_disc(device_id: &str, _device_path: &str) -> Result<DiscInfo, String> {
    let Some(index) = drive_number(device_id) else {
        return Err("无法识别的刻录机，请重新选择".into());
    };
    let status = status_for(index)?;
    let Some(dev) = status
        .disk
        .as_deref()
        .and_then(discprobe::drutil_raw_device)
    else {
        return Ok(crate::unix::no_media("光驱中没有光盘"));
    };

    let mut raw = discprobe::RawProbe::default();
    raw.media = status.media_type.clone();
    raw.state = status.state.clone();
    raw.used = status.used_bytes;
    raw.capacity = status.capacity_bytes;
    raw.rewritable = raw.media.as_deref().map(discprobe::is_rewritable);

    // xorriso 是可选依赖：装了它就能读到卷标、会话数；没装也不影响用 drutil 的结果。
    crate::unix::probe_xorriso(&dev, &mut raw);
    let pvd = crate::unix::read_pvd(&dev);
    if let Some((label, used)) = &pvd {
        if raw.label.as_deref().unwrap_or("").trim().is_empty() {
            raw.label = Some(label.clone());
        }
        if raw.used.is_none() {
            raw.used = Some(*used);
        }
    }

    let lowered = raw.state.as_deref().unwrap_or("").to_ascii_lowercase();
    let state = if !lowered.is_empty() {
        if lowered.contains("blank") {
            "blank"
        } else if lowered.contains("appendable") || lowered.contains("open") {
            "appendable"
        } else if lowered.contains("closed")
            || lowered.contains("finalized")
            || lowered.contains("complete")
            || lowered.contains("not appendable")
        {
            "closed"
        } else if pvd.is_some() {
            "appendable"
        } else {
            "unknown"
        }
    } else if pvd.is_some() {
        "appendable"
    } else {
        // 没找到任何已写文件系统的迹象，按空白光盘处理。
        "blank"
    };

    // drutil 的 Space Free 给的是整盘剩余可写量；容量按 已用+可用 计。
    let read_capacity = raw.capacity.unwrap_or(0);
    let used = discprobe::resolve_used(state, &raw, read_capacity);
    let mut capacity = discprobe::choose_capacity(0, &raw, used);
    let media_type = raw
        .media
        .clone()
        .unwrap_or_else(|| discprobe::infer_media_type(capacity, raw.rewritable.unwrap_or(false)));
    if capacity == 0 {
        capacity = discprobe::nominal_capacity(&media_type);
    }
    capacity = discprobe::floor_capacity(state, capacity, used, &media_type);
    let family = discprobe::family_of(&media_type, capacity);
    let rewritable = raw
        .rewritable
        .unwrap_or_else(|| discprobe::is_rewritable(&media_type));
    let sessions = if raw.sessions > 0 {
        raw.sessions
    } else if state == "blank" {
        0
    } else {
        1
    };
    let write_protected = status.write_protected;
    let message = crate::unix::state_message(state, write_protected);
    let files = if state == "blank" {
        Vec::new()
    } else {
        disc_files(&dev)
    };
    let fs = if state == "blank" {
        String::new()
    } else if pvd.is_some() {
        "ISO9660".into()
    } else {
        "未知".into()
    };

    Ok(DiscInfo {
        present: true,
        state: state.to_string(),
        media_type,
        family,
        rewritable,
        capacity_bytes: capacity,
        used_bytes: used,
        label: raw.label.unwrap_or_default().trim().to_string(),
        sessions,
        write_protected,
        message,
        fs,
        files,
    })
}

fn drain_log<F: FnMut(String)>(
    path: &Path,
    offset: &mut u64,
    pending: &mut Vec<u8>,
    on_line: &mut F,
) {
    use std::io::{Read, Seek, SeekFrom};

    let Ok(mut file) = std::fs::File::open(path) else {
        return;
    };
    if file.seek(SeekFrom::Start(*offset)).is_err() {
        return;
    }
    let mut buf = Vec::new();
    if file.read_to_end(&mut buf).is_err() || buf.is_empty() {
        return;
    }
    *offset += buf.len() as u64;
    for byte in buf {
        // growisofs / cdrecord 用 \r 刷新进度，两种换行都要切。
        if byte == b'\n' || byte == b'\r' {
            if !pending.is_empty() {
                let line = String::from_utf8_lossy(pending).into_owned();
                pending.clear();
                on_line(line);
            }
        } else {
            pending.push(byte);
        }
    }
}

fn flush_partial<F: FnMut(String)>(pending: &mut Vec<u8>, on_line: &mut F) {
    if !pending.is_empty() {
        let line = String::from_utf8_lossy(pending).into_owned();
        pending.clear();
        on_line(line);
    }
}

fn read_status(path: &Path) -> Option<String> {
    let status = std::fs::read_to_string(path).ok()?;
    let status = status.trim();
    if status.is_empty() {
        None
    } else {
        Some(status.to_string())
    }
}

fn admin_result(status: &str, program: &str) -> Result<i32, String> {
    if status == "cancelled" {
        return Err("已取消".into());
    }
    status
        .parse::<i32>()
        .map_err(|_| format!("{program} 返回了无法识别的退出状态"))
}

/// 生成由 root 侧 `/bin/sh` 执行的包装脚本：启动工具、把合并输出写进日志、
/// 把退出码写进状态文件；随时检查取消标记，收到后结束工具。
fn admin_script(
    program: &str,
    args: &[String],
    log_path: &str,
    status_path: &str,
    cancel_path: &str,
    started_path: &str,
) -> String {
    let log_q = sys::sh_quote(log_path);
    let status_q = sys::sh_quote(status_path);
    let cancel_q = sys::sh_quote(cancel_path);
    let started_q = sys::sh_quote(started_path);
    let mut command = sys::sh_quote(program);
    for arg in args {
        command.push(' ');
        command.push_str(&sys::sh_quote(arg));
    }
    let mut script = String::from("#!/bin/sh\nexport PATH=");
    script.push_str(&sys::sh_quote(&sys::macos_tool_path()));
    script.push_str("\nexport LC_ALL=C LANG=C\n");
    script.push_str(&format!(": > {log_q}\n: > {started_q}\n"));
    script.push_str(&format!(
        "if [ -f {cancel_q} ]; then\n    printf '%s\\n' cancelled > {status_q}\n    exit 124\nfi\n{command} > {log_q} 2>&1 &\nchild=$!\nwhile kill -0 \"$child\" 2>/dev/null; do\n    if [ -f {cancel_q} ]; then\n        kill -TERM \"$child\" 2>/dev/null\n        sleep 1\n        kill -KILL \"$child\" 2>/dev/null\n        printf '%s\\n' cancelled > {status_q}\n        exit 124\n    fi\n    sleep 0.2\ndone\nwait \"$child\"\ncode=$?\nprintf '%s\\n' \"$code\" > {status_q}\nexit \"$code\"\n"
    ));
    script
}

/// 以管理员身份运行刻录/擦除工具。
///
/// macOS 的原始光盘设备 `/dev/rdiskN` 默认只有 root（或 operator 组）可写，
/// 所以向光驱写数据、擦除光盘要通过系统授权框拿到管理员权限。授权后由一个
/// root 身份的 `/bin/sh` 包装脚本启动工具并把合并输出写进临时日志；我们一边
/// 轮询日志回报进度，一边通过取消标记文件让包装脚本结束工具（不能只杀掉
/// osascript，那样以 root 运行的刻录进程会留在后台继续写盘）。
pub(crate) fn run_with_admin<F>(
    program: &str,
    args: &[String],
    cancel: &AtomicBool,
    mut on_line: F,
) -> Result<i32, String>
where
    F: FnMut(String),
{
    use std::os::unix::fs::DirBuilderExt;
    use std::process::{Command, Stdio};
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("fuly-burn-admin-{}-{stamp}", std::process::id()));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&dir)
        .map_err(|e| format!("无法创建临时目录：{e}"))?;
    let log_path = dir.join("tool.log");
    let status_path = dir.join("status");
    let cancel_path = dir.join("cancel");
    let started_path = dir.join("started");
    let err_path = dir.join("osascript.err");
    let script_path = dir.join("run.sh");

    let result = (|| -> Result<i32, String> {
        let script = admin_script(
            program,
            args,
            &log_path.to_string_lossy(),
            &status_path.to_string_lossy(),
            &cancel_path.to_string_lossy(),
            &started_path.to_string_lossy(),
        );
        std::fs::write(&script_path, script).map_err(|e| format!("无法写入临时脚本：{e}"))?;
        let command = format!("/bin/sh {}", sys::sh_quote(&script_path.to_string_lossy()));
        let source = format!(
            "do shell script \"{}\" with administrator privileges",
            sys::applescript_string(&command)
        );
        let err =
            std::fs::File::create(&err_path).map_err(|e| format!("无法创建管理员授权日志：{e}"))?;
        let mut child = Command::new("/usr/bin/osascript")
            .arg("-e")
            .arg(&source)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::from(err))
            .spawn()
            .map_err(|e| format!("无法启动管理员授权：{e}"))?;

        let mut offset: u64 = 0;
        let mut pending: Vec<u8> = Vec::new();
        let mut cancel_sent = false;
        let mut probed_exit = false;
        let mut waiting_since: Option<Instant> = None;
        loop {
            drain_log(&log_path, &mut offset, &mut pending, &mut on_line);
            if let Some(status) = read_status(&status_path) {
                // 状态文件在工具退出后才写入；再读一次日志收尾。
                drain_log(&log_path, &mut offset, &mut pending, &mut on_line);
                flush_partial(&mut pending, &mut on_line);
                if !probed_exit {
                    let _ = child.wait();
                }
                return admin_result(&status, program);
            }
            if !probed_exit && matches!(child.try_wait(), Ok(Some(_))) {
                probed_exit = true;
                waiting_since = Some(Instant::now());
            }
            if probed_exit {
                // osascript 已经退出：要么授权被取消/失败（不会出现状态文件），
                // 要么包装脚本刚启动还没写状态（给一点收尾时间）。
                if let Some(status) = read_status(&status_path) {
                    drain_log(&log_path, &mut offset, &mut pending, &mut on_line);
                    flush_partial(&mut pending, &mut on_line);
                    return admin_result(&status, program);
                }
                if waiting_since.is_some_and(|t| t.elapsed() > Duration::from_millis(800)) {
                    flush_partial(&mut pending, &mut on_line);
                    if cancel_sent {
                        return Err("已取消".into());
                    }
                    let detail = std::fs::read_to_string(&err_path).unwrap_or_default();
                    let lower = detail.to_ascii_lowercase();
                    if lower.contains("-128") || lower.contains("user canceled") {
                        return Err("未获得管理员授权，尚未开始刻录或擦除".into());
                    }
                    return Err(
                        "无法取得管理员权限运行刻录工具，请重试并在系统弹窗中输入管理员密码".into(),
                    );
                }
            }
            if cancel.load(Ordering::Relaxed) && !cancel_sent {
                let _ = std::fs::write(&cancel_path, b"1");
                cancel_sent = true;
                if !started_path.exists() && child.try_wait().ok().flatten().is_none() {
                    // 授权框还没确认：结束 osascript。若包装脚本恰好已启动，它会先
                    // 看到上面写入的取消标记，不再启动刻录工具。
                    let _ = child.kill();
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}
