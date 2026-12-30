use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::discprobe::{
    choose_capacity, count_toc_tracks, family_of, first_number, floor_capacity, infer_media_type,
    is_rewritable, merge_probe, nominal_capacity, parse_cdrecord_atip, parse_dvd_rw,
    parse_udev_properties, probe_output_usable, resolve_used, RawProbe,
};
use crate::model::*;
use crate::staging::{reserve_hidden_names, resolve_archive_folder, Stage};
use crate::sys;

/// UOS / Deepin 的 WebKitGTK 在部分机器上会因合成器或 WebKit 沙箱初始化失败而
/// 在创建窗口前退出，桌面点击表现为“没反应”。仅在这些发行版上关闭相关选项。
fn is_uos_or_deepin() -> bool {
    for path in ["/etc/os-release", "/etc/lsb-release", "/etc/deepin-version"] {
        if let Ok(text) = fs::read_to_string(path) {
            let lower = text.to_ascii_lowercase();
            if lower.contains("uos") || lower.contains("deepin") || lower.contains("uniontech") {
                return true;
            }
        }
    }
    false
}

/// 从桌面图标启动时没有终端可见的 stderr。把错误落到用户目录的 launch.log，
/// 启动失败时才有可排查的线索；终端启动保持原样，不吞掉输出。
fn redirect_desktop_launch_log() {
    use std::os::unix::io::AsRawFd;

    extern "C" {
        fn dup2(oldfd: i32, newfd: i32) -> i32;
        fn isatty(fd: i32) -> i32;
    }
    if unsafe { isatty(2) } == 1 {
        return;
    }
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return;
    };
    let dir = home.join(".local/share/fuly-burn");
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let Ok(file) = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(dir.join("launch.log"))
    else {
        return;
    };
    if unsafe { dup2(file.as_raw_fd(), 2) } < 0 {
        return;
    }
    let started = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    eprintln!("[fuly] 启动（unix {started}）");
}

pub fn prepare_launch() {
    redirect_desktop_launch_log();
    if !is_uos_or_deepin() {
        return;
    }
    for (key, value) in [
        ("WEBKIT_DISABLE_COMPOSITING_MODE", "1"),
        ("WEBKIT_FORCE_SANDBOX", "0"),
        ("WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS", "1"),
    ] {
        if std::env::var_os(key).is_none() {
            std::env::set_var(key, value);
        }
    }
}

fn emit(report: &dyn Fn(BurnEvent), event: BurnEvent) {
    report(event);
}

fn info(report: &dyn Fn(BurnEvent), message: &str) {
    emit(report, BurnEvent::log(message, "info"));
}

fn phase(report: &dyn Fn(BurnEvent), name: &str, percent: f64, message: &str, level: &str) {
    emit(
        report,
        BurnEvent::phase(name, Some(percent), message, level),
    );
}

fn read_trim(path: &Path) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn read_u64(path: &Path) -> Option<u64> {
    read_trim(path)?.parse::<u64>().ok()
}

/// 列出光驱。Linux 走 /dev/sr* + sysfs；macOS 走系统自带的 `drutil`。
pub fn list_devices() -> Result<Vec<DeviceInfo>, String> {
    #[cfg(target_os = "macos")]
    {
        crate::macos::list_devices()
    }
    #[cfg(target_os = "linux")]
    {
        list_devices_linux()
    }
}

/// 列出 /dev/sr* 光驱。刚开机/刚插拔时 udev 可能还没建好节点，空结果会短暂重试。
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn list_devices_linux() -> Result<Vec<DeviceInfo>, String> {
    for attempt in 0..3 {
        match scan_devices() {
            Ok(devices) if !devices.is_empty() => return Ok(devices),
            Ok(devices) => {
                if attempt == 2 {
                    return Ok(devices);
                }
            }
            Err(err) => {
                if attempt == 2 {
                    return Err(err);
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    scan_devices()
}

fn scan_devices() -> Result<Vec<DeviceInfo>, String> {
    let block_dir = Path::new("/sys/block");
    let mut names: Vec<String> = fs::read_dir(block_dir)
        .map_err(|e| format!("无法读取 /sys/block：{e}"))?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.starts_with("sr"))
        .collect();
    names.sort();

    let mut devices = Vec::new();
    for name in names {
        let base = block_dir.join(&name);
        let path = format!("/dev/{name}");
        if !Path::new(&path).exists() {
            continue;
        }
        // 设备类型 5 表示光驱；没有该属性时（部分 USB 光驱）仍然接受 sr*。
        if let Some(kind) = read_trim(&base.join("device").join("type")) {
            if kind != "5" {
                continue;
            }
        }
        let vendor = read_trim(&base.join("device").join("vendor")).unwrap_or_default();
        let model = read_trim(&base.join("device").join("model")).unwrap_or_default();
        let size = read_u64(&base.join("size")).unwrap_or(0);
        // sysfs 的 size 在弹盘后不清零，必须用驱动状态判断是否有盘
        let media_present = disc_present(&path).unwrap_or(size > 0);
        // 只有明确的权限不足才算“无设备权限”；换盘瞬间的忙/无介质不应触发授权提示
        let accessible = match OpenOptions::new().read(true).open(&path) {
            Ok(_) => true,
            Err(err) => err.kind() != std::io::ErrorKind::PermissionDenied,
        };
        let label = format!("{} {}", vendor, model).trim().to_string();
        devices.push(DeviceInfo {
            id: path.clone(),
            path: path.clone(),
            name: if label.is_empty() {
                name.clone()
            } else {
                label
            },
            vendor,
            model,
            drive_letter: None,
            accessible,
            media_present,
        });
    }
    Ok(devices)
}

/// 用 CDROM_DRIVE_STATUS 判断托盘里是否真的有盘。
/// /sys/block/srX/size 在弹盘后仍是上一张盘的大小，不能用来判断“有没有盘”。
fn disc_present(dev: &str) -> Option<bool> {
    use std::os::unix::fs::OpenOptionsExt;
    use std::os::unix::io::AsRawFd;

    extern "C" {
        fn ioctl(
            fd: std::os::raw::c_int,
            request: std::os::raw::c_ulong,
            ...
        ) -> std::os::raw::c_int;
    }
    const O_NONBLOCK: i32 = 0x800;
    const ENOMEDIUM: i32 = 123;
    const CDROM_DRIVE_STATUS: std::os::raw::c_ulong = 0x5326;

    let file = match std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(O_NONBLOCK)
        .open(dev)
    {
        Ok(file) => file,
        // 空光驱在部分内核上直接以 ENOMEDIUM 打开失败
        Err(err) if err.raw_os_error() == Some(ENOMEDIUM) => return Some(false),
        Err(_) => return None,
    };
    let status = unsafe {
        ioctl(
            file.as_raw_fd(),
            CDROM_DRIVE_STATUS,
            0 as std::os::raw::c_int,
        )
    };
    match status {
        4 => Some(true),      // CDS_DISC_OK
        1 | 2 => Some(false), // CDS_NO_DISC / CDS_TRAY_OPEN
        _ => None,
    }
}

/// 探测指定光驱里的光盘。Linux 以设备路径为准；macOS 通过 `drutil` 的驱动器序号
/// 重新解析当前盘符（用户可能在列表刷新后换了盘）。
pub fn probe_disc(device_id: &str, device_path: &str) -> Result<DiscInfo, String> {
    #[cfg(target_os = "macos")]
    {
        crate::macos::probe_disc(device_id, device_path)
    }
    #[cfg(target_os = "linux")]
    {
        let _ = device_id;
        probe_disc_linux(device_path)
    }
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
fn probe_disc_linux(device_path: &str) -> Result<DiscInfo, String> {
    let file_name = Path::new(device_path)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let base = Path::new("/sys/block").join(&file_name);
    let sectors = read_u64(&base.join("size")).unwrap_or(0);
    let write_protected = read_trim(&base.join("ro")).unwrap_or_else(|| "0".into()) == "1";

    // /sys/block/srX/size 在弹盘后仍是上一张盘的大小，不能据此判断“有没有盘”。
    // 直接问驱动：只读打开 + CDROM_DRIVE_STATUS，不需要 root。
    if disc_present(device_path) == Some(false) {
        return Ok(no_media("光驱中没有光盘"));
    }

    let mut raw = RawProbe::default();
    // udev 的介质信息来自内核 cdrom_id，不需要 root，也比 SG_IO 探测可靠；
    // 它同时能准确回答“有没有盘”（sr0 空盘时 ID_CDROM_MEDIA 不存在）
    if probe_udev(device_path, &mut raw) == Some(false) {
        return Ok(no_media("光驱中没有光盘"));
    }
    probe_xorriso(device_path, &mut raw);
    probe_dvd_rw(device_path, &mut raw);
    probe_cdrecord(device_path, &mut raw);

    let pvd = read_pvd(device_path);
    if let Some((label, used)) = &pvd {
        if raw.label.as_deref().unwrap_or("").trim().is_empty() {
            raw.label = Some(label.clone());
        }
        if raw.used.is_none() {
            raw.used = Some(*used);
        }
    }
    let blkid = probe_blkid(device_path);
    if let Some((fs_type, fs_label)) = &blkid {
        if raw.label.as_deref().unwrap_or("").trim().is_empty() {
            raw.label = Some(fs_label.clone());
        }
        if raw.state.is_none() {
            raw.state = Some(format!("written ({fs_type})"));
        }
    }

    // 空白 DVD-R / CD-R 的 /sys/block/*/size 常为 0（没有 TOC），不能据此判定无盘；
    // 以探测工具是否识别到介质为准。
    if sectors == 0
        && raw.media.is_none()
        && raw.state.is_none()
        && pvd.is_none()
        && blkid.is_none()
    {
        return Ok(no_media("光驱中没有光盘"));
    }

    let lowered = raw.state.as_deref().unwrap_or("").to_lowercase();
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
        } else if pvd.is_some() || blkid.is_some() {
            "appendable"
        } else {
            "unknown"
        }
    } else if pvd.is_some() || blkid.is_some() {
        "appendable"
    } else {
        // 没有找到任何已写入文件系统的迹象，按空白光盘处理。
        "blank"
    };

    // 多会话盘上 PVD 只能读到第一会话，取轨道结束位置与 PVD 的较大值
    let read_capacity = raw.capacity.unwrap_or(0);
    let used = resolve_used(state, &raw, read_capacity);
    // 多会话盘上各来源都只反映“可见会话”（READ CAPACITY 常等于已用），
    // 取所有来源的最大值最接近整盘容量。
    let mut capacity = choose_capacity(sectors, &raw, used);
    let media_type = raw
        .media
        .clone()
        .unwrap_or_else(|| infer_media_type(capacity, raw.rewritable.unwrap_or(false)));
    // 空白 CD/DVD 常常没有任何容量来源，按介质规格给一个标称值，
    // 免得界面上显示 0 B（写入时仍以实际写入量为准）
    if capacity == 0 {
        capacity = nominal_capacity(&media_type);
    }
    // appendable 盘上 READ CAPACITY 只有已用量：整盘容量没探测到时
    // 按介质规格兜底，避免把“已用 842MB”当整盘容量导致误报放不下。
    capacity = floor_capacity(state, capacity, used, &media_type);
    let family = family_of(&media_type, capacity);
    let rewritable = raw.rewritable.unwrap_or_else(|| is_rewritable(&media_type));
    let sessions = if raw.sessions > 0 {
        raw.sessions
    } else if state == "blank" {
        0
    } else {
        1
    };
    let message = state_message(state, write_protected);
    let files = if state == "blank" {
        Vec::new()
    } else {
        disc_files(device_path)
    };

    // 汇总盘上原有文件系统
    let mut fs_parts: Vec<String> = Vec::new();
    if pvd.is_some() {
        fs_parts.push("ISO9660".into());
    }
    if let Some((fs_type, _)) = &blkid {
        match fs_type.to_lowercase().as_str() {
            "iso9660" => {
                if pvd.is_none() {
                    fs_parts.push("ISO9660".into());
                }
            }
            "udf" => fs_parts.push("UDF".into()),
            other => {
                if fs_parts.is_empty() && !other.is_empty() {
                    fs_parts.push(other.to_uppercase());
                }
            }
        }
    }
    let fs = if state == "blank" {
        String::new()
    } else if fs_parts.is_empty() {
        "未知".into()
    } else {
        fs_parts.join("+")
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

pub(crate) fn no_media(message: &str) -> DiscInfo {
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

/// 用 xorriso 列出光盘根目录已有内容（目录以 / 结尾）；xorriso 不在就返回空。
/// 从 /proc/mounts 找设备的挂载点。
fn mount_point_of(dev: &str) -> Option<String> {
    let mounts = fs::read_to_string("/proc/mounts").ok()?;
    mounts.lines().find_map(|line| {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 && parts[0] == dev {
            Some(parts[1].replace("\\040", " "))
        } else {
            None
        }
    })
}

pub(crate) fn disc_files(dev: &str) -> Vec<String> {
    // xorriso 需要独占打开设备：挂载中的盘读不了，未挂载时普通用户又可能没有
    // 设备节点权限。优先从挂载点直接读（必要时先尝试 udisksctl 挂载，桌面
    // 环境一般免密授权），读不到再用 xorriso 兜底。
    let root = mount_point_of(dev).or_else(|| {
        sys::which("udisksctl")?;
        let _ = sys::run_capture("udisksctl", &["mount", "--no-user-interaction", "-b", dev]);
        mount_point_of(dev)
    });
    if let Some(mp) = root {
        if let Ok(entries) = fs::read_dir(&mp) {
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

    let Some((files, _)) =
        sys::run_capture("xorriso", &["-indev", dev, "-find", "/", "-type", "f"])
    else {
        return Vec::new();
    };
    let dirs = sys::run_capture("xorriso", &["-indev", dev, "-find", "/", "-type", "d"])
        .map(|(t, _)| t)
        .unwrap_or_default();
    parse_xorriso_tree(&files, &dirs).0
}

/// xorriso 的 `-find` 会把路径按 shell 单引号规则打印，例如 `'/a b.txt'`、
/// `'/a'"'"'b.txt'`。解出原始路径；程序自己的启动提示等非路径行返回 None。
fn decode_xorriso_path(line: &str) -> Option<String> {
    let line = line.trim();
    if line.len() < 2 || !line.starts_with('\'') || !line.ends_with('\'') {
        return None;
    }
    Some(line[1..line.len() - 1].replace("'\"'\"'", "'"))
}

fn parse_xorriso_paths(text: &str) -> Vec<String> {
    let mut paths: Vec<String> = text
        .lines()
        .filter_map(decode_xorriso_path)
        .filter(|path| path.starts_with('/') && path != "/")
        .collect();
    paths.sort();
    paths.dedup();
    paths
}

/// 把 xorriso 的 `-type f` 与 `-type d` 输出整理成：
/// - 光盘根目录条目（目录以 `/` 结尾，包含空目录）；
/// - 整张盘上所有没有任何子项的空目录（相对根目录的路径）。
///
/// 旧实现只遍历 `-type f` 输出，而且直接拿带引号的输出和 `/路径` 比较，
/// 导致未挂载光盘退回 xorriso 时列表为空，空目录更是一个都看不到。
fn parse_xorriso_tree(files_output: &str, dirs_output: &str) -> (Vec<String>, Vec<String>) {
    let files = parse_xorriso_paths(files_output);
    let dirs = parse_xorriso_paths(dirs_output);
    summarize_disc_tree(files, dirs)
}

/// 输入路径都带根斜线（`/a/b`）。返回根目录条目与所有空目录。
fn summarize_disc_tree(files: Vec<String>, dirs: Vec<String>) -> (Vec<String>, Vec<String>) {
    let mut entries: Vec<String> = Vec::new();
    for dir in &dirs {
        let relative = dir.trim_start_matches('/');
        if let Some(top) = relative.split('/').next() {
            entries.push(format!("{top}/"));
        }
    }
    for file in &files {
        let relative = file.trim_start_matches('/');
        if !relative.contains('/') {
            entries.push(relative.to_string());
        }
    }
    entries.sort();
    entries.dedup();

    let mut empty_dirs = Vec::new();
    for dir in &dirs {
        let prefix = format!("{dir}/");
        let has_child = files
            .iter()
            .chain(dirs.iter())
            .any(|path| path.starts_with(&prefix));
        if !has_child {
            empty_dirs.push(dir.trim_start_matches('/').to_string());
        }
    }
    empty_dirs.sort();
    empty_dirs.dedup();
    (entries, empty_dirs)
}

/// `fuly-helper udf-tree` 按 `类型\0相对路径\0` 输出 GNU find 的结果。
/// 只看完整的“单字符类型 + 路径”记录；`run_capture` 会把 sudo 警告等 stderr
/// 接在 stdout 后面，不完整的尾项直接忽略。符号链接等非目录项也记为“子项”，
/// 避免把只含链接/特殊文件的目录误判为空目录。
fn parse_helper_udf_tree(text: &str) -> (Vec<String>, Vec<String>) {
    let mut tokens = text.split('\0');
    let mut files: Vec<String> = Vec::new();
    let mut dirs: Vec<String> = Vec::new();
    while let Some(kind) = tokens.next() {
        if kind.len() != 1 {
            continue;
        }
        let Some(path) = tokens.next() else {
            break;
        };
        let path = path.trim_start_matches('/');
        if path.is_empty() {
            continue;
        }
        let absolute = format!("/{path}");
        if kind == "d" {
            dirs.push(absolute);
        } else {
            files.push(absolute);
        }
    }
    summarize_disc_tree(files, dirs)
}

/// 通过已安装的免密助手只读挂载 UDF 视图并列出完整目录树。ISO9660 视图会
/// 看不到被 `-hide` 的旧占位项，但它们仍在 UDF 里参与合并；助手的子命令不存在
/// 或挂载失败时返回 None，沿用原有探测结果。
fn disc_udf_tree(dev: &str) -> Option<(Vec<String>, Vec<String>)> {
    let (text, code) = run_helper(&["udf-tree", dev])?;
    if code != 0 {
        return None;
    }
    Some(parse_helper_udf_tree(&text))
}

/// 读出盘上所有空目录。用于续刻前避开“旧空目录与新目录同名”的
/// 麒麟版 genisoimage UDF 合并崩溃；读不到时返回空列表，不阻断刻录。
fn disc_empty_dirs(dev: &str) -> Vec<String> {
    if let Some(point) = mount_point_of(dev) {
        return mounted_empty_dirs(Path::new(&point));
    }
    let Some((files, _)) =
        sys::run_capture("xorriso", &["-indev", dev, "-find", "/", "-type", "f"])
    else {
        return Vec::new();
    };
    let dirs = sys::run_capture("xorriso", &["-indev", dev, "-find", "/", "-type", "d"])
        .map(|(text, _)| text)
        .unwrap_or_default();
    parse_xorriso_tree(&files, &dirs).1
}

fn mounted_empty_dirs(root: &Path) -> Vec<String> {
    fn walk(dir: &Path, relative: &str, empty: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let children: Vec<(PathBuf, String, bool)> = entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    return None;
                }
                let is_dir = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
                Some((entry.path(), name, is_dir))
            })
            .collect();
        if children.is_empty() {
            if !relative.is_empty() {
                empty.push(relative.to_string());
            }
            return;
        }
        for (path, name, is_dir) in children {
            if is_dir {
                let child = if relative.is_empty() {
                    name
                } else {
                    format!("{relative}/{name}")
                };
                walk(&path, &child, empty);
            }
        }
    }

    let mut empty = Vec::new();
    walk(root, "", &mut empty);
    empty.sort();
    empty.dedup();
    empty
}

fn collect_staged_entries(root: &Path, relative: &str, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let child = if relative.is_empty() {
            name
        } else {
            format!("{relative}/{name}")
        };
        out.push(child.clone());
        let is_dir = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
        if is_dir {
            collect_staged_entries(&entry.path(), &child, out);
        }
    }
}

/// 找出第一个“盘上旧目录为空且本次要写入同名项”的路径。
fn empty_dir_collision(tree: &Path, old_empty: &[String]) -> Option<String> {
    if old_empty.is_empty() {
        return None;
    }
    let old: std::collections::HashSet<&str> = old_empty.iter().map(String::as_str).collect();
    let mut staged = Vec::new();
    collect_staged_entries(tree, "", &mut staged);
    staged.sort();
    staged.into_iter().find(|path| old.contains(path.as_str()))
}

pub(crate) fn state_message(state: &str, write_protected: bool) -> String {
    let base = match state {
        "blank" => "空白盘",
        "appendable" => "有数据，可以续刻",
        "closed" => "已封盘，不能再写",
        "unknown" => "读不出状态，换张空白盘稳妥",
        _ => "没有可刻录的光盘",
    };
    if write_protected {
        format!("{base}（已写保护）")
    } else {
        base.to_string()
    }
}

/// 从 udev 属性读取介质信息（免 root）。
fn probe_udev(dev: &str, raw: &mut RawProbe) -> Option<bool> {
    let (text, code) = sys::run_capture("udevadm", &["info", "--query=property", "--name", dev])?;
    if code != 0 {
        return None;
    }
    let info = parse_udev_properties(&text);
    if info.media.is_some() {
        raw.media = info.media;
    }
    if info.rewritable {
        raw.rewritable = Some(true);
    }
    if info.state.is_some() {
        raw.state = info.state;
    }
    if info.sessions > 0 {
        raw.sessions = info.sessions;
    }
    info.present
}

pub(crate) fn probe_xorriso(dev: &str, raw: &mut RawProbe) {
    let Some((text, code)) = sys::run_capture("xorriso", &["-indev", dev, "-toc"]) else {
        return;
    };
    // 打不开设备时 xorriso 会返回非 0，输出里没有可用信息
    if code != 0 {
        return;
    }
    for line in text.lines() {
        let line = line.trim();
        if let Some(value) = line.strip_prefix("Media current:") {
            if raw.media.is_none() {
                raw.media = Some(value.trim().to_string());
            }
        } else if let Some(value) = line.strip_prefix("Media status") {
            let value = value.trim_start_matches([':', ' ']).trim();
            if !value.is_empty() {
                raw.state = Some(value.to_string());
            }
        } else if let Some(value) = line.strip_prefix("Media summary:") {
            raw.sessions = first_number(value).unwrap_or(0) as u32;
        } else if let Some(value) = line.strip_prefix("Volume id") {
            let label = value
                .trim_start_matches([':', ' '])
                .trim_matches('\'')
                .trim()
                .to_string();
            if !label.is_empty() {
                raw.label = Some(label);
            }
        }
    }
}

fn probe_dvd_rw(dev: &str, raw: &mut RawProbe) {
    let Some(abs) = sys::which("dvd+rw-mediainfo") else {
        return;
    };
    let text = match sys::run_capture("dvd+rw-mediainfo", &[dev]) {
        Some((text, _)) if probe_output_usable(&text) => text,
        // 部分系统上非 root 读不了 SG_IO，用 sudo 白名单再试一次（该工具只读）
        _ => {
            let abs = abs.to_string_lossy().into_owned();
            let Some((text, _)) = sys::run_capture("sudo", &["-n", abs.as_str(), dev]) else {
                return;
            };
            if !probe_output_usable(&text) {
                return;
            }
            text
        }
    };
    merge_probe(raw, parse_dvd_rw(&text));
}

fn probe_cdrecord(dev: &str, raw: &mut RawProbe) {
    let Some(tool) = sys::pick(&["cdrskin", "cdrecord", "wodim"]) else {
        return;
    };
    let dev_arg = format!("dev={dev}");
    // 普通用户没有 CAP_SYS_RAWIO，SG_IO 一定 Permission denied；
    // 先在用户态试，失败再用 sudo 白名单以 root 探一次（只传只读参数）
    let probe = |args: &[&str]| -> Option<String> {
        if let Some((text, _)) = sys::run_capture(&tool, args) {
            if probe_output_usable(&text) {
                return Some(text);
            }
        }
        let abs = sys::which(&tool)?;
        let mut full: Vec<String> = vec!["-n".into(), abs.to_string_lossy().into_owned()];
        full.extend(args.iter().map(|arg| (*arg).to_string()));
        let refs: Vec<&str> = full.iter().map(|arg| arg.as_str()).collect();
        let (text, _) = sys::run_capture("sudo", &refs)?;
        probe_output_usable(&text).then_some(text)
    };

    if let Some(text) = probe(&["-atip", dev_arg.as_str()]) {
        merge_probe(raw, parse_cdrecord_atip(&text));
    }
    if let Some(text) = probe(&["-toc", dev_arg.as_str()]) {
        let tracks = count_toc_tracks(&text);
        if tracks > 0 {
            if raw.state.is_none() {
                raw.state = Some("written".into());
            }
        } else if raw.state.is_none() {
            raw.state = Some("blank".into());
        }
    }
}

fn probe_blkid(dev: &str) -> Option<(String, String)> {
    let (text, code) = sys::run_capture("blkid", &["-p", "-o", "udev", dev])?;
    if code != 0 {
        return None;
    }
    let mut fs_type = String::new();
    let mut label = String::new();
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("ID_FS_TYPE=") {
            fs_type = v.trim().to_string();
        } else if let Some(v) = line.strip_prefix("ID_FS_LABEL=") {
            label = v.trim().to_string();
        }
    }
    if fs_type.is_empty() {
        None
    } else {
        Some((fs_type, label))
    }
}

/// 直接读取 ISO9660 主卷描述符，拿到卷标和已用空间。
pub(crate) fn read_pvd(dev: &str) -> Option<(String, u64)> {
    let mut file = File::open(dev).ok()?;
    file.seek(SeekFrom::Start(32_768)).ok()?;
    let mut buf = [0u8; 2048];
    file.read_exact(&mut buf).ok()?;
    if &buf[1..6] != b"CD001" {
        return None;
    }
    let label = String::from_utf8_lossy(&buf[40..72])
        .trim_end_matches('\0')
        .trim()
        .to_string();
    let blocks = u32::from_le_bytes([buf[80], buf[81], buf[82], buf[83]]) as u64;
    Some((label, blocks.saturating_mul(2048)))
}

/// 执行刻录任务。
pub fn burn(
    report: &dyn Fn(BurnEvent),
    job: &BurnJob,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(), String> {
    // macOS 的光驱没有稳定的 /dev/srN 名称：每次写入前按驱动器序号重新解析
    // 当前插入光盘的原始设备节点（/dev/rdiskN）。Linux 仍直接使用设备路径。
    #[cfg(target_os = "macos")]
    let dev_owned = crate::macos::resolve_device(&job.device_id)?;
    #[cfg(target_os = "linux")]
    let dev_owned = job.device_path.clone();
    let dev = dev_owned.as_str();
    let disc = probe_disc(&job.device_id, dev)?;
    info(
        report,
        &format!(
            "设备：{dev}（{}）",
            if disc.present {
                &disc.media_type
            } else {
                "无光盘"
            }
        ),
    );

    if !disc.present {
        return Err("光驱里没有盘".into());
    }
    if disc.write_protected {
        return Err("盘已写保护，写不进去".into());
    }

    let mut blank = disc.state == "blank";
    let mut close = job.close_disc || !job.append;

    if job.append {
        match disc.state.as_str() {
            "blank" => {}
            "appendable" => {}
            "closed" => {
                return Err("盘已封死，换张可续刻的".into());
            }
            _ => {
                // 状态没读出来不直接拒绝：交给 growisofs/cdrecord 判断，
                // 真不能续会在写入一步给出明确错误
                info(report, "盘上状态没读出来，尝试按续刻写入…");
            }
        }
    } else if !blank {
        if !disc.rewritable {
            return Err("旧盘不可擦写，勾上续刻或换空白盘".into());
        }
        phase(report, "erasing", 2.0, "擦盘中…", "warn");
        erase_disc(report, dev, &disc.family, cancel)?;
        blank = true;
        close = true;
        info(report, "光盘已擦除，按全新光盘刻录");
    }

    if job.paths.is_empty() {
        return Err("先添加要刻的内容".into());
    }
    for path in &job.paths {
        if !Path::new(path).exists() {
            return Err(format!("路径不存在：{path}"));
        }
    }

    let family = if disc.family == "unknown" {
        family_of(&disc.media_type, disc.capacity_bytes)
    } else {
        disc.family.clone()
    };

    // 麒麟版 genisoimage 的 UDF 续刻补丁遇到“旧目录为空、新树又有同名目录”
    // 会解引用空指针并崩溃，growisofs 最终只报退出码 255。旧空目录必须在
    // 卸载前从当前挂载视图里读出（未挂载时走 xorriso），建立暂存树后拒绝
    // 这种同名组合并给出可操作提示；隐藏旧项的占位目录则用标记文件避开空目录。
    let (old_empty_dirs, old_udf_entries) = if job.append && !blank && job.udf && family != "cd" {
        let mut empty = disc_empty_dirs(dev);
        let udf = disc_udf_tree(dev);
        if let Some((_, udf_empty)) = &udf {
            empty.extend(udf_empty.iter().cloned());
        }
        empty.sort();
        empty.dedup();
        let entries = udf.map(|(entries, _)| entries).unwrap_or_default();
        (empty, entries)
    } else {
        (Vec::new(), Vec::new())
    };

    unmount_device(report, dev);

    // growisofs -M 只能续在 ISO9660 会话后面。Windows 直接“格式化”写入的盘是
    // UDF-only，没有 ISO 卷描述符，-M 会报 "doesn't look like isofs"（退出码 252）。
    if job.append && !blank && family != "cd" {
        if let Some(reason) = append_blocked_reason(&disc.fs, disc.rewritable) {
            return Err(reason);
        }
    }
    let archive_folder = match job.archive_folder.as_deref() {
        Some(base) => {
            // 擦过的盘按空白盘算；先按现有内容选中名字，避免和仍需保留的原项重名
            let existing: Vec<String> = if job.append && !blank {
                let mut names = disc.files.clone();
                names.extend(old_udf_entries.iter().cloned());
                names.sort();
                names.dedup();
                names
            } else {
                Vec::new()
            };
            Some(resolve_archive_folder(base, &existing)?)
        }
        None => None,
    };
    let stage = Stage::build(&job.paths, archive_folder.as_deref())?;
    if let Some(folder) = &archive_folder {
        info(report, &format!("本次内容放入文件夹：{folder}/"));
    }

    // 先检查用户真正要写入的内容，再创建隐藏占位；占位目录里的标记文件是
    // 安全的非空目录，不应被当成用户同名冲突。
    if let Some(name) = empty_dir_collision(&stage.tree, &old_empty_dirs) {
        return Err(format!(
            "光盘上原有的空文件夹“{name}”与本次要写入的项目同名，续刻时 UDF 合并会失败。请给本次同名项目改名，或启用“日期归档”后重试"
        ));
    }

    // genisoimage 的 -hide 只对新扫描到的条目生效，旧会话里合并进来的条目
    // 要靠 stage 根目录里的同名占位替换后再隐藏；占位使用完整源码路径匹配，
    // 不会把归档夹里的新同名文件一并隐藏。空白盘/擦除后没有旧会话要处理。
    let hidden_patterns = if !blank && !job.hide.is_empty() {
        reserve_hidden_names(&stage.tree, &disc.files, &job.hide)?
    } else {
        Vec::new()
    };

    if !job.hide.is_empty() {
        info(
            report,
            &format!("新会话中将不再显示 {} 项原有内容", job.hide.len()),
        );
    }

    let ctx = BurnContext {
        report,
        job,
        dev,
        blank,
        close,
        stage: &stage,
        hidden_patterns: &hidden_patterns,
        cancel,
    };
    match family.as_str() {
        "cd" => burn_cd(&ctx),
        _ => burn_dvd(&ctx, &family),
    }?;

    if job.eject {
        eject_device(report, dev);
    }
    Ok(())
}

/// 判断“续刻”是否可行：只有 ISO9660 会话能被 growisofs -M 续写
/// （Joliet 是 ISO9660 的扩展，Windows 默认刻录格式，同样可以续写）。
/// 文件系统没读出来时同样不能续刻：那样 `-M` 只会让 genisoimage 以 255 退出，
/// 不如在开始前说明原因。返回 None 表示可以尝试；Some(提示) 表示应当直接拒绝。
fn append_blocked_reason(fs: &str, rewritable: bool) -> Option<String> {
    let upper = fs.to_uppercase();
    if upper.contains("ISO9660") || upper.contains("JOLIET") {
        return None;
    }
    let hint = if rewritable {
        "取消“续刻”后重新刻录，程序会先擦除这张可擦写盘"
    } else {
        "这张是一次性写入盘，无法擦除，请换一张空白盘"
    };
    if upper.is_empty() || upper == "未知" {
        return Some(format!(
            "没能确认盘上是 ISO9660 会话（读不出文件系统），无法续刻；{hint}"
        ));
    }
    Some(format!(
        "这张盘上是 {fs} 格式的数据，不是本工具写入的 ISO 会话，无法追加新会话；{hint}"
    ))
}

fn erase_disc(
    report: &dyn Fn(BurnEvent),
    dev: &str,
    family: &str,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(), String> {
    let (program, args) = if family == "cd" {
        let tool = sys::pick(&["cdrskin", "cdrecord", "wodim"])
            .ok_or("未找到 cdrecord / cdrskin，无法擦除 CD-RW")?;
        (tool, vec!["-blank=fast".to_string(), format!("dev={dev}")])
    } else if sys::which("dvd+rw-format").is_some() {
        (
            "dvd+rw-format".to_string(),
            vec!["-blank=fast".to_string(), dev.to_string()],
        )
    } else if sys::which("xorriso").is_some() {
        (
            "xorriso".to_string(),
            vec![
                "-outdev".into(),
                dev.to_string(),
                "-blank".into(),
                "fast".into(),
            ],
        )
    } else {
        return Err("没找到擦盘工具（dvd+rw-format / xorriso）".into());
    };
    let tool = program.clone();
    let code = run_privileged(report, &program, args, cancel, |line| {
        let line = line.trim();
        if !line.is_empty() {
            info(report, line);
        }
    })?;
    if code == 0 {
        return Ok(());
    }

    // DVD-RW 的快速擦除不一定支持，退回完整擦除再试一次。
    if tool == "dvd+rw-format" {
        info(report, "快速擦除失败，尝试完整擦除…");
        let full = vec!["-blank=full".to_string(), dev.to_string()];
        let code = run_privileged(report, &tool, full, cancel, |line| {
            let line = line.trim();
            if !line.is_empty() {
                info(report, line);
            }
        })?;
        if code == 0 {
            return Ok(());
        }
    }
    Err(format!("擦除失败（{tool} 退出码 {code}）"))
}

fn unmount_device(report: &dyn Fn(BurnEvent), dev: &str) {
    #[cfg(target_os = "macos")]
    {
        if crate::macos::unmount(dev) {
            info(report, "光盘已卸载");
        } else {
            info(report, "警告：光盘仍处于挂载状态，刻录可能失败");
        }
    }
    #[cfg(target_os = "linux")]
    {
        let mut mount_points = Vec::new();
        if let Ok(mounts) = fs::read_to_string("/proc/mounts") {
            for line in mounts.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 && parts[0] == dev {
                    mount_points.push(parts[1].replace("\\040", " "));
                }
            }
        }
        if mount_points.is_empty() {
            return;
        }
        info(report, "盘已挂载，先卸载…");
        for mp in mount_points {
            // 顺序很关键：免密路径全部走完才允许碰会弹授权框的命令，
            // 否则 udisksctl / pkexec 每次刻录都会弹出输入管理员密码的对话框。
            // 免密助手：只允许卸载光驱挂载点
            if let Some((_, 0)) = run_helper(&["unmount", mp.as_str()]) {
                continue;
            }
            if let Some((_, 0)) = sys::run_capture("umount", &[mp.as_str()]) {
                continue;
            }
            // --no-user-interaction：不允许触发授权弹窗，失败就走下面的兜底
            if sys::which("udisksctl").is_some() {
                if let Some((_, 0)) = sys::run_capture(
                    "udisksctl",
                    &["unmount", "--no-user-interaction", "-b", dev],
                ) {
                    continue;
                }
            }
            if sys::which("pkexec").is_some() {
                let _ = sys::run_capture("pkexec", &["umount", mp.as_str()]);
            }
        }
        if fs::read_to_string("/proc/mounts")
            .map(|t| t.lines().any(|l| l.split_whitespace().next() == Some(dev)))
            .unwrap_or(false)
        {
            info(report, "警告：光盘仍处于挂载状态，刻录可能失败");
        } else {
            info(report, "光盘已卸载");
        }
    }
}

/// 受限提权助手（由管理员另行部署到 /usr/lib/fuly-burn/fuly-helper 并配置 sudoers 白名单）。
/// 没有这个助手时返回 None，调用方再退回 pkexec。
fn run_helper(args: &[&str]) -> Option<(String, i32)> {
    const HELPER: &str = "/usr/lib/fuly-burn/fuly-helper";
    if !Path::new(HELPER).exists() || sys::which("sudo").is_none() {
        return None;
    }
    let mut full: Vec<&str> = vec!["-n", HELPER];
    full.extend_from_slice(args);
    sys::run_capture("sudo", &full)
}

/// 以 root 运行刻录/擦除工具。
/// 优先 sudo -n（若系统已部署 sudoers 免密白名单），
/// sudo 因白名单未覆盖被拒时退回 pkexec 交互授权。
/// 只把认证/授权被拒当成需要交互授权；主机名解析警告等 "sudo:" 输出不能
/// 触发重试，否则工具真的失败时也会被误判为免密不可用而再次弹窗。
/// 刻录工具必须发原始 SCSI 命令，普通用户会被内核以 EPERM 拒绝
/// （典型报错：growisofs ":-( unable to PREVENT MEDIA REMOVAL"）。
#[cfg(any(target_os = "linux", test))]
fn sudo_auth_rejected(line: &str) -> bool {
    let lower = line.trim_start().to_ascii_lowercase();
    lower.starts_with("sudo:")
        && [
            "password",
            "terminal",
            "tty",
            "askpass",
            "not allowed",
            "not permitted",
            "sudoers",
        ]
        .iter()
        .any(|needle| lower.contains(needle))
}

fn run_privileged<F>(
    report: &dyn Fn(BurnEvent),
    program: &str,
    args: Vec<String>,
    cancel: &std::sync::atomic::AtomicBool,
    on_line: F,
) -> Result<i32, String>
where
    F: FnMut(String),
{
    let Some(abs) = sys::which(program) else {
        return Err(format!("未找到 {program}"));
    };
    let abs = abs.to_string_lossy().to_string();

    // macOS 的原始光盘设备默认只有 root（或 operator 组）可写。通过系统自带的
    // osascript 管理员授权框拿到权限后运行刻录/擦除工具（系统没有 pkexec）。
    #[cfg(target_os = "macos")]
    let result = {
        let _ = report;
        crate::macos::run_with_admin(&abs, &args, cancel, on_line)
    };
    #[cfg(target_os = "linux")]
    let result = {
        let mut on_line = on_line;
        if sys::which("sudo").is_some() {
            let mut sudo_rejected = false;
            let mut sargs: Vec<String> = vec!["-n".into(), abs.clone()];
            sargs.extend(args.iter().cloned());
            let code = sys::run_stream("sudo", &sargs, cancel, |line| {
                if sudo_auth_rejected(&line) {
                    sudo_rejected = true;
                }
                on_line(line);
            })?;
            if code == 0 {
                return Ok(0);
            }
            if !sudo_rejected {
                // sudo 本身放行了，是工具自己执行失败，不重复提权重试
                return Ok(code);
            }
            info(report, "sudo 免密不可用，尝试弹窗授权…");
        }
        // 麒麟 V4 等系统上可能没有安装 pkexec / 没有运行 polkit 认证代理，
        // 此时原来会静默返回 1，界面只看到“退出码 1”，完全不知道发生了什么。
        if sys::which("pkexec").is_none() {
            let manual = format!("sudo {} {}", abs, args.join(" "));
            return Err(format!(
                "无法提权：系统未安装 pkexec（polkit），且 sudo 免密不可用。请在终端执行：{manual}"
            ));
        }
        let mut pargs: Vec<String> = vec![abs];
        pargs.extend(args);
        sys::run_stream("pkexec", &pargs, cancel, on_line)
    };
    result
}

/// CD/DVD 刻录共用的本次任务上下文。
#[derive(Clone, Copy)]
struct BurnContext<'a> {
    report: &'a dyn Fn(BurnEvent),
    job: &'a BurnJob,
    dev: &'a str,
    blank: bool,
    close: bool,
    stage: &'a Stage,
    hidden_patterns: &'a [String],
    cancel: &'a std::sync::atomic::AtomicBool,
}

fn burn_cd(ctx: &BurnContext<'_>) -> Result<(), String> {
    let BurnContext {
        report,
        job,
        dev,
        blank,
        close,
        stage,
        hidden_patterns,
        cancel,
    } = *ctx;
    let mkiso = sys::pick(&["genisoimage", "mkisofs"])
        .ok_or("未找到 genisoimage / mkisofs，无法生成 CD 镜像。请安装 genisoimage 或 mkisofs")?;
    let burner = sys::pick(&["cdrskin", "cdrecord", "wodim"])
        .ok_or("未找到 cdrecord / cdrskin，无法刻录 CD。请安装 cdrtools 或 cdrkit")?;
    let label = sys::ascii_label(&job.label);
    let iso = stage.file("session.iso");
    let dev_arg = format!("dev={dev}");

    let mut mk_args: Vec<String> = vec![
        "-quiet".into(),
        "-R".into(),
        "-J".into(),
        "-joliet-long".into(),
        // Linux 文件名为 UTF-8，明确告诉 genisoimage，中文名才不会乱码
        "-input-charset".into(),
        "utf-8".into(),
        "-V".into(),
        label,
    ];

    if !blank {
        info(report, "读取光盘上一次会话信息…");
        let (text, code) = sys::run_capture(&burner, &["-msinfo", dev_arg.as_str()])
            .ok_or("无法启动 cdrecord 读取会话信息")?;
        if code != 0 {
            return Err(format!("无法读取光盘会话信息：{}", text.trim()));
        }
        let msinfo = text
            .lines()
            .map(|l| l.trim())
            .find(|l| {
                let mut parts = l.split(',');
                parts
                    .next()
                    .map(|p| p.chars().all(|c| c.is_ascii_digit()))
                    .unwrap_or(false)
                    && parts
                        .next()
                        .map(|p| p.chars().all(|c| c.is_ascii_digit()))
                        .unwrap_or(false)
            })
            .ok_or("无法解析上次会话地址，CD 续刻已中止")?;
        info(report, &format!("上次会话地址：{msinfo}"));
        mk_args.push("-C".into());
        mk_args.push(msinfo.to_string());
        mk_args.push("-M".into());
        mk_args.push(dev.to_string());
        push_hide_args(&mut mk_args, hidden_patterns);
    }

    mk_args.push("-o".into());
    mk_args.push(iso.to_string_lossy().to_string());
    mk_args.push(stage.tree.to_string_lossy().to_string());

    phase(report, "preparing", 5.0, "生成 CD 镜像…", "info");
    // 生成镜像只读写用户自己的暂存目录，不应借提权工具以 root 运行。
    // 需要 root 的只有下一步向光驱发送原始 SCSI 命令的 burner。
    run_tool(
        report,
        &mkiso,
        &mk_args,
        cancel,
        ToolRun::user("preparing", 5.0, 35.0),
    )?;

    let mut burn_args: Vec<String> = vec!["-v".into(), dev_arg];
    if job.speed > 0 {
        burn_args.push(format!("speed={}", job.speed));
    }
    if !close {
        burn_args.push("-multi".into());
    }
    burn_args.push("-data".into());
    burn_args.push(iso.to_string_lossy().to_string());

    phase(report, "writing", 35.0, "开始写入 CD…", "info");
    run_tool(
        report,
        &burner,
        &burn_args,
        cancel,
        ToolRun::root("writing", 35.0, 99.0),
    )?;
    if close {
        info(report, "CD 已关闭，之后不能再续刻");
    }
    Ok(())
}

fn burn_dvd(ctx: &BurnContext<'_>, family: &str) -> Result<(), String> {
    let BurnContext {
        report,
        job,
        dev,
        blank,
        close,
        stage,
        hidden_patterns,
        cancel,
    } = *ctx;
    let grow = sys::pick(&["growisofs"]).ok_or(
        "未找到 growisofs，无法刻录 DVD/蓝光。请安装 dvd+rw-tools（Debian/Ubuntu）或 growisofs（cdrtools）",
    )?;
    let label = sys::ascii_label(&job.label);

    // 关键修复：空白盘必须用 -Z 写初始会话；只有已有数据的光盘才能用 -M 续刻。
    // 原 shell 脚本对新盘也传 -M，导致空白盘直接刻录失败。
    let mode = if blank { "-Z" } else { "-M" };
    info(
        report,
        &format!(
            "使用 growisofs {mode}（{}）",
            if blank {
                "空白光盘，写入初始会话"
            } else {
                "已有数据，追加新会话"
            }
        ),
    );

    let mut args: Vec<String> = vec![mode.into(), dev.to_string()];
    args.push("-R".into());
    args.push("-J".into());
    // Joliet 长文件名 + 明确 UTF-8 输入，中文文件名才能正确写入光盘
    args.push("-joliet-long".into());
    args.push("-input-charset".into());
    args.push("utf-8".into());
    if job.udf {
        args.push("-udf".into());
    }
    args.push("-V".into());
    args.push(label);
    if job.speed > 0 {
        args.push(format!("-speed={}", job.speed));
    }
    if close && family == "dvd" {
        args.push("-dvd-compat".into());
    }
    if !blank {
        push_hide_args(&mut args, hidden_patterns);
    }
    args.push(stage.tree.to_string_lossy().to_string());

    phase(report, "writing", 4.0, "开始写入光盘…", "info");
    run_tool(
        report,
        &grow,
        &args,
        cancel,
        ToolRun::root("writing", 4.0, 99.0),
    )?;

    if close {
        info(report, "光盘已关闭，之后不能再续刻");
    }
    Ok(())
}

/// 用户在界面上隐藏的原有项，让新会话目录里不再出现（数据仍留在盘上）。
/// `patterns` 是 `reserve_hidden_names` 生成的源码完整路径（已转义通配符）。
fn push_hide_args(args: &mut Vec<String>, patterns: &[String]) {
    for pattern in patterns {
        args.push("-hide".into());
        args.push(pattern.clone());
        args.push("-hide-joliet".into());
        args.push(pattern.clone());
    }
}

#[derive(Clone, Copy)]
struct ToolRun<'a> {
    phase_name: &'a str,
    base: f64,
    span: f64,
    as_root: bool,
}

impl<'a> ToolRun<'a> {
    const fn root(phase_name: &'a str, base: f64, span: f64) -> Self {
        Self {
            phase_name,
            base,
            span,
            as_root: true,
        }
    }

    const fn user(phase_name: &'a str, base: f64, span: f64) -> Self {
        Self {
            phase_name,
            base,
            span,
            as_root: false,
        }
    }
}

fn run_tool(
    report: &dyn Fn(BurnEvent),
    program: &str,
    args: &[String],
    cancel: &std::sync::atomic::AtomicBool,
    run: ToolRun<'_>,
) -> Result<(), String> {
    let ToolRun {
        phase_name,
        base,
        span,
        as_root,
    } = run;
    let mut last = base;
    // 工具失败时最有用的就是它最后几行非进度输出（growisofs 会把 genisoimage
    // 的错误行原样带出来），保留下来附在错误说明里，界面不必只显示退出码。
    const TAIL_LINES: usize = 6;
    let mut tail: Vec<String> = Vec::new();
    let on_line = |line: String| {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return;
        }
        if let Some(raw) = sys::extract_percent(trimmed) {
            let pct = base + (span - base) * raw / 100.0;
            if pct > last + 0.15 {
                last = pct;
                let label = match phase_name {
                    "preparing" => "生成镜像",
                    "writing" => "写入",
                    _ => phase_name,
                };
                emit(
                    report,
                    BurnEvent {
                        phase: phase_name.into(),
                        percent: Some(pct),
                        message: format!("{label} {pct:.1}%"),
                        level: "info".into(),
                        log_line: Some(trimmed.to_string()),
                    },
                );
                return;
            }
        } else {
            if tail.len() == TAIL_LINES {
                tail.remove(0);
            }
            tail.push(trimmed.to_string());
        }
        info(report, trimmed);
    };
    let code = if as_root {
        run_privileged(report, program, args.to_vec(), cancel, on_line)?
    } else {
        let abs = sys::which(program)
            .ok_or_else(|| format!("未找到 {program}"))?
            .to_string_lossy()
            .into_owned();
        sys::run_stream(&abs, args, cancel, on_line)?
    };
    if code != 0 {
        return Err(tool_error(program, code, &tail));
    }
    Ok(())
}

/// 外部工具失败的说明。growisofs 会把内部 genisoimage 的退出码原样带出来：
/// 255 表示生成镜像的 genisoimage 以错误退出（或被杀），252 表示盘上没有它认识的
/// ISO9660 会话（`-M` 续刻的前提不成立）。这两种情况给一句能照着处理的提示，
/// 并把 genisoimage 自己打出的错误行直接带出来（同时也留在日志里）。
fn tool_error(program: &str, code: i32, tail: &[String]) -> String {
    let base = format!("{program} 执行失败（退出码 {code}）");
    if !program.ends_with("growisofs") {
        return base;
    }
    let detail = stderr_detail(tail);
    let mut message = match code {
        255 => format!("{base}：生成镜像的 genisoimage 出错退出了"),
        252 => format!("{base}：盘上没有可续写的 ISO9660 会话"),
        _ => return base,
    };
    if detail.is_empty() {
        message.push_str(match code {
            255 => "，请展开日志看它的提示",
            252 => "，请取消“续刻”后重刻或换一张空白盘",
            _ => "",
        });
    } else {
        message.push_str(&format!("：{detail}"));
        if code == 252 {
            message.push_str("；请取消“续刻”后重刻或换一张空白盘");
        }
    }
    message
}

/// 从输出的末尾挑出 genisoimage 的错误行；挑不到就退回最后两行非“has failed”输出。
fn stderr_detail(tail: &[String]) -> String {
    let mut picked: Vec<&str> = Vec::new();
    for line in tail.iter().rev() {
        let line = line.trim();
        if line.starts_with("genisoimage:") || line.starts_with("mkisofs:") {
            picked.push(line);
            if picked.len() == 2 {
                break;
            }
        }
    }
    if picked.is_empty() {
        for line in tail.iter().rev() {
            let line = line.trim();
            if !line.is_empty() && !line.contains("has failed:") {
                picked.push(line);
                if picked.len() == 2 {
                    break;
                }
            }
        }
    }
    picked.reverse();
    picked
        .iter()
        .map(|line| line.chars().take(160).collect::<String>())
        .collect::<Vec<_>>()
        .join("；")
}

/// 手动弹出光盘（托盘/介质）。
pub fn eject(device_id: &str, dev: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let _ = dev;
        crate::macos::eject_drive(device_id)
    }
    #[cfg(target_os = "linux")]
    {
        let _ = device_id;
        if let Some((_, 0)) = sys::run_capture("eject", &[dev]) {
            return Ok(());
        }
        if let Some((_, 0)) = sys::run_capture("udisksctl", &["eject", "-b", dev]) {
            return Ok(());
        }
        Err("未能弹出光盘，请手动弹出".into())
    }
}

fn eject_device(report: &dyn Fn(BurnEvent), dev: &str) {
    #[cfg(target_os = "macos")]
    {
        if crate::macos::eject(dev).is_ok() {
            info(report, "光盘已弹出");
        } else {
            info(report, "未能自动弹出光盘，请手动弹出");
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Some((_, 0)) = sys::run_capture("eject", &[dev]) {
            info(report, "光盘已弹出");
            return;
        }
        if sys::which("udisksctl").is_some() {
            if let Some((_, 0)) = sys::run_capture("udisksctl", &["eject", "-b", dev]) {
                info(report, "光盘已弹出");
                return;
            }
        }
        info(report, "未能自动弹出光盘，请手动弹出");
    }
}

/// Linux 通过 pkexec 给当前用户授予刻录机读写权限（立即生效，无需重新登录）；
/// macOS 上刻录/擦除时会弹出管理员授权框，没有单独的设备授权步骤。
pub fn grant_access(device_path: &str) -> Result<String, String> {
    #[cfg(target_os = "macos")]
    {
        let _ = device_path;
        Ok("macOS 会在开始刻录或擦除时弹出管理员授权框".into())
    }
    #[cfg(target_os = "linux")]
    {
        let user = std::env::var("USER")
            .or_else(|_| std::env::var("LOGNAME"))
            .unwrap_or_default();
        if user.is_empty() {
            return Err("无法确定当前用户名".into());
        }
        // 优先走免密助手（不弹框）；旧包没部署助手时再退回 pkexec
        if let Some((_, 0)) = run_helper(&["grant", user.as_str(), device_path]) {
            return Ok("已授予当前用户访问刻录机的权限".into());
        }
        if sys::which("pkexec").is_none() {
            return Err(format!(
                "未找到 pkexec。请在终端执行：sudo setfacl -m u:{user}:rw {device_path}"
            ));
        }
        let script = format!(
            "setfacl -m u:{user}:rw {dev} 2>/dev/null || chmod 666 {dev}",
            user = user,
            dev = device_path
        );
        let (text, code) = sys::run_capture("pkexec", &["sh", "-c", script.as_str()])
            .ok_or("没法启动 pkexec，先装 polkit")?;
        if code != 0 {
            return Err(format!("授权失败：{}", text.trim()));
        }
        Ok("已授予当前用户访问刻录机的权限".into())
    }
}

/// 首次启动时把应用入口复制到用户桌面。UKUI（麒麟 V10）等桌面不会自动
/// 展示 /usr/share/applications 里的图标，必须放一份到桌面目录并标记可信。
/// 只做一次：用户手动删掉后不再重建（以标记文件为准）。
pub fn ensure_desktop_shortcut() {
    // 只由安装到 /usr/bin 的 .deb 副本创建快捷方式，避免从源码目录或 AppImage
    // 启动时把另一份安装误指向到用户桌面。
    if std::env::current_exe()
        .ok()
        .and_then(|path| path.canonicalize().ok())
        .as_deref()
        != Some(Path::new("/usr/bin/fuly-burn"))
    {
        return;
    }
    let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else {
        return;
    };
    let marker = home.join(".local/share/fuly-burn/desktop-shortcut");
    if marker.exists() {
        return;
    }
    let Some(src) = find_app_entry() else {
        return;
    };
    let Some(dir) = desktop_dir(&home) else {
        return;
    };
    let Some(name) = src.file_name() else {
        return;
    };
    let dest = dir.join(name);
    if !dest.exists() {
        if fs::copy(&src, &dest).is_err() {
            // 复制失败不写标记，下次启动重试
            return;
        }
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&dest, fs::Permissions::from_mode(0o755));
        // GNOME/UKUI 对未标记可信的 .desktop 可能拒绝直接显示
        let dest_str = dest.to_string_lossy().into_owned();
        let _ = sys::run_capture(
            "gio",
            &["set", dest_str.as_str(), "metadata::trusted", "true"],
        );
    }
    if let Some(parent) = marker.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(&marker, b"");
}

/// 在 /usr/share/applications 里找本应用的 .desktop（按标识符/名称匹配，
/// 不依赖旧 Tauri 打包器使用的文件名）。
fn find_app_entry() -> Option<PathBuf> {
    let installed = Path::new("/usr/share/applications/fuly-burn.desktop");
    if installed.is_file() {
        return Some(installed.to_path_buf());
    }
    let entries = fs::read_dir("/usr/share/applications").ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().map(|e| e == "desktop") != Some(true) {
            continue;
        }
        if let Ok(text) = fs::read_to_string(&path) {
            if text.contains("com.fu.fuly-burn") || (text.contains("fuly") && text.contains("刻录"))
            {
                return Some(path);
            }
        }
    }
    None
}

/// 用户桌面目录：优先解析 user-dirs.dirs（麒麟中文系统是 ~/桌面），
/// 再回退到常见目录。
fn desktop_dir(home: &Path) -> Option<PathBuf> {
    let cfg = home.join(".config/user-dirs.dirs");
    if let Ok(text) = fs::read_to_string(&cfg) {
        for line in text.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("XDG_DESKTOP_DIR=") {
                let raw = rest.trim_matches('"');
                if !raw.is_empty() {
                    let expanded = raw.replace("$HOME", &home.to_string_lossy());
                    return Some(PathBuf::from(expanded));
                }
            }
        }
    }
    for name in ["Desktop", "桌面"] {
        let dir = home.join(name);
        if dir.is_dir() {
            return Some(dir);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xorriso_tree_includes_empty_directories_and_decodes_quoted_paths() {
        let files = "xorriso 1.5.4 : RockRidge filesystem manipulator\n'/a b.txt'\n'/a'\"'\"'b.txt'\n'/docs/readme.txt'\n";
        let dirs = "'/'\n'/1224-02'\n'/docs'\n'/docs/empty'\n";
        let (entries, empty_dirs) = parse_xorriso_tree(files, dirs);
        assert_eq!(entries, names(&["1224-02/", "a b.txt", "a'b.txt", "docs/"]));
        assert_eq!(empty_dirs, names(&["1224-02", "docs/empty"]));
        assert_eq!(
            decode_xorriso_path("'/a'\"'\"'b.txt'").as_deref(),
            Some("/a'b.txt")
        );
    }

    #[test]
    fn helper_tree_lists_udf_only_directories_and_ignores_stderr_tail() {
        let records = [
            ("d", "1224-02"),
            ("d", ".old"),
            ("f", ".old/.fuly-burn-placeholder"),
            ("d", "docs"),
            ("d", "docs/empty"),
            ("f", "docs/new.txt"),
            ("f", "other.txt"),
            ("l", "link"),
        ];
        let mut output = String::new();
        for (kind, path) in records {
            output.push_str(kind);
            output.push('\0');
            output.push_str(path);
            output.push('\0');
        }
        // run_capture 把 stderr 拼在 stdout 后面，不能把 sudo 警告当路径记录。
        output.push_str("sudo: unable to resolve host: warning");
        let (entries, empty_dirs) = parse_helper_udf_tree(&output);
        assert_eq!(
            entries,
            names(&[".old/", "1224-02/", "docs/", "link", "other.txt"])
        );
        assert_eq!(empty_dirs, names(&["1224-02", "docs/empty"]));
    }

    fn names(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    struct TestDir(PathBuf);
    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn temp_test_dir(label: &str) -> TestDir {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0);
        let path =
            std::env::temp_dir().join(format!("fuly-burn-{label}-{}-{stamp}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        TestDir(path)
    }

    #[test]
    fn empty_dir_scan_and_collision_cover_empty_directories_at_any_depth() {
        let fixture = temp_test_dir("empty-scan");
        fs::create_dir_all(fixture.0.join("1224-02")).unwrap();
        fs::create_dir_all(fixture.0.join("docs/empty")).unwrap();
        fs::create_dir_all(fixture.0.join("docs/busy")).unwrap();
        fs::write(fixture.0.join("docs/busy/file.txt"), b"x").unwrap();
        fs::write(fixture.0.join("root-file.txt"), b"x").unwrap();

        let empty = mounted_empty_dirs(&fixture.0);
        assert_eq!(empty, names(&["1224-02", "docs/empty"]));

        let stage = temp_test_dir("empty-stage");
        fs::create_dir_all(stage.0.join("other/new")).unwrap();
        fs::write(stage.0.join("root-file.txt"), b"new").unwrap();
        assert_eq!(empty_dir_collision(&stage.0, &empty), None);

        fs::create_dir_all(stage.0.join("docs/empty/new")).unwrap();
        assert_eq!(
            empty_dir_collision(&stage.0, &empty),
            Some("docs/empty".into())
        );
    }

    #[test]
    fn append_allowed_only_for_iso9660_sessions() {
        // Windows 默认刻录格式与旧前端写入的盘都带 ISO9660（Joliet 是其扩展）。
        assert!(append_blocked_reason("ISO9660", true).is_none());
        assert!(append_blocked_reason("ISO9660+Joliet", false).is_none());
        assert!(append_blocked_reason("Joliet", true).is_none());

        // Windows“格式化”写入的 UDF-only 盘没有 ISO 卷描述符，growisofs -M 无法续写。
        let udf = append_blocked_reason("UDF", false).expect("UDF 盘应被拒绝");
        assert!(udf.contains("UDF"), "{udf}");
        assert!(udf.contains("一次性写入盘"), "{udf}");
        let udf_rw = append_blocked_reason("UDF", true).expect("可擦写 UDF 盘应被拒绝");
        assert!(udf_rw.contains("取消“续刻”"), "{udf_rw}");

        // 文件系统读不出来时不能当作 ISO 会话尝试 -M（那会以退出码 255 失败）。
        for fs in ["", "未知"] {
            let reason = append_blocked_reason(fs, false).expect("未知文件系统应被拒绝");
            assert!(reason.contains("无法续刻"), "{reason}");
        }
    }

    #[test]
    fn growisofs_exit_codes_explain_genisoimage_failures() {
        let e255 = tool_error("growisofs", 255, &[]);
        assert!(e255.contains("退出码 255"), "{e255}");
        assert!(e255.contains("genisoimage"), "{e255}");

        let e252 = tool_error("growisofs", 252, &[]);
        assert!(e252.contains("ISO9660"), "{e252}");

        // 其它程序/退出码保持原格式，避免把 genisoimage 的失败误当成写盘失败。
        assert_eq!(
            tool_error("growisofs", 5, &[]),
            "growisofs 执行失败（退出码 5）"
        );
        assert_eq!(
            tool_error("genisoimage", 255, &[]),
            "genisoimage 执行失败（退出码 255）"
        );

        // 255 不再只有一句“看日志”：genisoimage 的最后错误行直接进到错误说明里。
        let tail = vec![
            "Executing 'genisoimage -M /dev/fd/3 ...'".to_string(),
            "genisoimage: File `/a/very-long-name.txt' has the same Joliet name as `/b/very-long-name.txt'".to_string(),
            "genisoimage: cannot produce a Joliet tree".to_string(),
            ":-( genisoimage has failed: 255".to_string(),
        ];
        let e = tool_error("growisofs", 255, &tail);
        assert!(e.contains("same Joliet name"), "{e}");
        assert!(!e.contains("has failed"), "{e}");
        // 只保留 genisoimage 自己的行，不把 Executing 之类的进度信息带进来。
        assert!(!e.contains("Executing"), "{e}");
    }

    #[test]
    fn only_sudo_auth_denials_trigger_pkexec_fallback() {
        for line in [
            "sudo: a password is required",
            "sudo: no tty present and no askpass program specified",
            "sudo: a terminal is required to read the password; either use the -S option to read from standard input or configure an askpass helper",
            "sudo: user is not allowed to execute '/usr/bin/growisofs' as root",
            "sudo: user is not in the sudoers file. This incident will be reported.",
        ] {
            assert!(sudo_auth_rejected(line), "should fall back: {line}");
        }
        // 主机名解析警告不是认证失败；工具自己失败时不能因此再次弹 pkexec。
        assert!(!sudo_auth_rejected(
            "sudo: unable to resolve host fuly-pc: Name or service not known"
        ));
        assert!(!sudo_auth_rejected(
            "growisofs: unable to PREVENT MEDIA REMOVAL"
        ));
        assert!(!sudo_auth_rejected("sudo: command not found"));
    }
}
