use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::model::*;
use crate::staging::Stage;
use crate::sys;

fn emit(window: &tauri::Window, event: BurnEvent) {
    let _ = window.emit("burn:event", event);
}

fn info(window: &tauri::Window, message: &str) {
    emit(window, BurnEvent::log(message, "info"));
}

fn phase(window: &tauri::Window, name: &str, percent: f64, message: &str, level: &str) {
    emit(
        window,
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

/// 列出 /dev/sr* 光驱。刚开机/刚插拔时 udev 可能还没建好节点，空结果会短暂重试。
pub fn list_devices() -> Result<Vec<DeviceInfo>, String> {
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

#[derive(Default)]
struct RawProbe {
    media: Option<String>,
    state: Option<String>,
    label: Option<String>,
    capacity: Option<u64>,
    /// 物理整盘容量（READ FORMAT CAPACITIES）；多会话盘上 READ CAPACITY 不可靠
    format_capacity: Option<u64>,
    /// 空白盘的整盘容量（READ CAPACITY 返回 0 时用 Free Blocks 推算）
    blank_capacity: Option<u64>,
    /// 已写区域结束地址（多会话盘上 PVD 只能读到第一会话，需要用它兜底）
    track_used: Option<u64>,
    used: Option<u64>,
    sessions: u32,
    rewritable: Option<bool>,
}

/// 合并探测结果：媒体类型/状态以先到者为准（udev 优先），容量/已用取最大。
fn merge_probe(dst: &mut RawProbe, src: RawProbe) {
    if dst.media.is_none() {
        dst.media = src.media;
    }
    if dst.state.is_none() {
        dst.state = src.state;
    }
    if dst.label.is_none() {
        dst.label = src.label;
    }
    dst.capacity = max_opt(dst.capacity, src.capacity);
    dst.format_capacity = max_opt(dst.format_capacity, src.format_capacity);
    dst.blank_capacity = max_opt(dst.blank_capacity, src.blank_capacity);
    dst.track_used = max_opt(dst.track_used, src.track_used);
    dst.used = max_opt(dst.used, src.used);
    dst.sessions = dst.sessions.max(src.sessions);
    if src.rewritable == Some(true) {
        dst.rewritable = Some(true);
    }
}

fn max_opt(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.max(y)),
        (x, y) => x.or(y),
    }
}

/// 整盘容量：优先真实探测值；sysfs 的 size 弹盘后不清零、空盘上可能只有几个扇区，
/// 小于 1MB 一律视为解析噪声。
fn choose_capacity(sectors: u64, raw: &RawProbe, used: u64) -> u64 {
    const MIN_MEDIA_BYTES: u64 = 1_000_000;
    [raw.format_capacity, raw.capacity, raw.blank_capacity]
        .into_iter()
        .flatten()
        .filter(|bytes| *bytes >= MIN_MEDIA_BYTES)
        .max()
        .map(|bytes| bytes.max(used))
        .unwrap_or_else(|| {
            let sysfs = sectors * 512;
            if sysfs >= MIN_MEDIA_BYTES {
                sysfs
            } else {
                0
            }
        })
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

/// 探测指定光驱里的光盘。
pub fn probe_disc(device_path: &str) -> Result<DiscInfo, String> {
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
    let used = raw
        .used
        .into_iter()
        .chain(raw.track_used)
        .max()
        .unwrap_or_else(|| {
            if state != "blank" && read_capacity > 0 {
                read_capacity
            } else {
                0
            }
        });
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

fn disc_files(dev: &str) -> Vec<String> {
    // xorriso 需要独占打开设备：挂载中的盘读不了，未挂载时普通用户又可能没有
    // 设备节点权限。优先从挂载点直接读（必要时先尝试 udisksctl 挂载，桌面
    // 环境一般免密授权），读不到再用 xorriso 兜底。
    let root = mount_point_of(dev).or_else(|| {
        if sys::which("udisksctl").is_none() {
            return None;
        }
        let _ = sys::run_capture("udisksctl", &["mount", "-b", dev]);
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

    let Some((text, _)) = sys::run_capture(
        "xorriso",
        &["-indev", dev, "-find", "/", "-type", "f"],
    ) else {
        return Vec::new();
    };
    let dirs = sys::run_capture("xorriso", &["-indev", dev, "-find", "/", "-type", "d"])
        .map(|(t, _)| t)
        .unwrap_or_default();

    let is_dir_path = |path: &str| -> bool {
        // 目录会以自身为前缀出现在其他路径里，或直接由 -type d 命中
        dirs.lines().any(|l| l.trim() == path)
    };

    let mut names: Vec<String> = Vec::new();
    for line in text.lines() {
        let path = line.trim();
        if !path.starts_with('/') || path == "/" {
            continue;
        }
        let name = path.trim_start_matches('/').split('/').next().unwrap_or("");
        if name.is_empty() {
            continue;
        }
        let entry = if is_dir_path(path) {
            format!("{name}/")
        } else {
            name.to_string()
        };
        if !names.contains(&entry) {
            names.push(entry);
        }
    }
    names.sort();
    names
}

fn state_message(state: &str, write_protected: bool) -> String {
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

/// 从 udev 属性里解析介质信息。
/// 注意区分 ID_CDROM_MEDIA_*（盘）和 ID_CDROM_*（驱动器能力，任何盘都可能有）。
#[derive(Default)]
struct UdevInfo {
    present: Option<bool>,
    media: Option<String>,
    rewritable: bool,
    state: Option<String>,
    sessions: u32,
}

fn parse_udev_properties(text: &str) -> UdevInfo {
    let mut info = UdevInfo::default();
    let mut kinds: Vec<(&'static str, bool, u8)> = Vec::new();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key {
            "ID_CDROM_MEDIA" => info.present = Some(value == "1"),
            "ID_CDROM_MEDIA_STATE" if !value.is_empty() => info.state = Some(value.to_string()),
            "ID_CDROM_MEDIA_SESSION_COUNT" => {
                info.sessions = value.parse().unwrap_or(info.sessions)
            }
            "ID_CDROM_MEDIA_BD_RE" => kinds.push(("BD-RE", true, 10)),
            "ID_CDROM_MEDIA_BD_R" => kinds.push(("BD-R", false, 9)),
            "ID_CDROM_MEDIA_DVD_PLUS_R_DL" => kinds.push(("DVD+R DL", false, 8)),
            "ID_CDROM_MEDIA_DVD_PLUS_RW" => kinds.push(("DVD+RW", true, 7)),
            "ID_CDROM_MEDIA_DVD_PLUS_R" => kinds.push(("DVD+R", false, 6)),
            "ID_CDROM_MEDIA_DVD_RAM" => kinds.push(("DVD-RAM", true, 7)),
            "ID_CDROM_MEDIA_DVD_RW" => kinds.push(("DVD-RW", true, 7)),
            "ID_CDROM_MEDIA_DVD_R" => kinds.push(("DVD-R", false, 6)),
            "ID_CDROM_MEDIA_CD_RW" => kinds.push(("CD-RW", true, 3)),
            "ID_CDROM_MEDIA_CD_R" => kinds.push(("CD-R", false, 2)),
            "ID_CDROM_MEDIA_CD" => kinds.push(("CD", false, 1)),
            _ => {}
        }
    }
    if let Some((name, rewritable, _)) = kinds.into_iter().max_by_key(|item| item.2) {
        info.media = Some(name.to_string());
        info.rewritable = rewritable;
    }
    info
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

fn probe_xorriso(dev: &str, raw: &mut RawProbe) {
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

fn parse_dvd_rw(text: &str) -> RawProbe {
    let mut raw = RawProbe::default();
    let mut in_formats = false;
    // 多会话 DVD-R 的整盘容量只出现在 invisible 轨道里：
    // Track Start Address + Free Blocks = 整盘扇区数
    let mut invisible_track = false;
    let mut track_start: Option<u64> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with("READ FORMAT CAPACITIES") {
            in_formats = true;
            continue;
        }
        if in_formats {
            if line.is_empty() || line.starts_with("READ ") || line.starts_with("GET ") {
                in_formats = false;
            } else {
                // 形如 " unformatted:  2297888*2048=4706074624"
                if let Some(bytes) = line.rsplit('=').next() {
                    if let Ok(value) = bytes.trim().parse::<u64>() {
                        if value > 0 {
                            // 段内可能有多个 format 条目，取最大值避免被小容量条目误导
                            let current = raw.format_capacity.unwrap_or(0);
                            raw.format_capacity = Some(current.max(value));
                        }
                    }
                }
                continue;
            }
        }
        if let Some(value) = line.strip_prefix("Mounted Media:") {
            if raw.media.is_none() {
                let media = value.split(',').nth(1).unwrap_or(value).trim();
                raw.media = Some(normalize_media(media));
            }
        } else if let Some(value) = line.strip_prefix("Disc status:") {
            raw.state = Some(value.trim().to_lowercase());
        } else if let Some(value) = line.strip_prefix("Number of Sessions:") {
            raw.sessions = value.trim().parse().unwrap_or(raw.sessions);
        } else if let Some(value) = line.strip_prefix("Legacy lead-out at:") {
            // DVD-R 的介质容量只出现在这里，形如 " 2298496*2KB=4707319808"；
            // READ CAPACITY 在 appendable 盘上只给最后一个已记录地址
            if let Some(bytes) = value
                .rsplit('=')
                .next()
                .and_then(|v| v.trim().parse::<u64>().ok())
            {
                let current = raw.format_capacity.unwrap_or(0);
                raw.format_capacity = Some(current.max(bytes));
            }
        } else if let Some(value) = line.strip_prefix("READ CAPACITY:") {
            if let Some(bytes) = value.split('=').nth(1) {
                raw.capacity = bytes.trim().parse::<u64>().ok();
            }
        } else if let Some(value) = line.strip_prefix("Track State:") {
            invisible_track = value.trim().starts_with("invisible");
        } else if let Some(value) = line.strip_prefix("Track Start Address:") {
            track_start = first_number(value);
        } else if let Some(value) = line.strip_prefix("Free Blocks:") {
            // 空白盘和多会话盘的整盘容量都靠这条推算
            if invisible_track {
                if let Some(blocks) = first_number(value) {
                    if blocks > 0 {
                        let start = track_start.unwrap_or(0);
                        raw.blank_capacity = Some((start + blocks) * 2048);
                    }
                }
            }
        } else if let Some(value) = line.strip_prefix("Track Size:") {
            // 可见轨道的结束位置就是已写数据量（多会话盘累加到最后一个轨道）
            if !invisible_track {
                if let (Some(start), Some(size)) = (track_start, first_number(value)) {
                    let end = (start + size) * 2048;
                    raw.track_used = Some(raw.track_used.unwrap_or(0).max(end));
                }
            }
        }
    }
    raw
}

/// 探测工具的输出来自真实光驱，而不是“打不开设备”的报错。
/// 关键：不能把失败输出当成“空白盘”——否则无权限时会把空光驱/任何盘都判成空白。
fn probe_output_usable(text: &str) -> bool {
    if text.trim().is_empty() {
        return false;
    }
    let lower = text.to_lowercase();
    !lower.contains("cannot open scsi driver")
        && !lower.contains("cannot open device")
        && !lower.contains("permission denied")
        && !lower.contains("no such device")
        && !lower.contains("no medium found")
        && !lower.contains("no media mounted")
        && !lower.contains("not a dvd unit")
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

/// 从 wodim/cdrecord 的 ATIP 输出判断 CD 介质类型。
fn parse_cdrecord_atip(text: &str) -> RawProbe {
    let mut raw = RawProbe::default();
    let lower = text.to_lowercase();
    if lower.contains("is erasable") || lower.contains("erasable") {
        raw.rewritable = Some(true);
    }
    if lower.contains("atip info") {
        raw.media = Some(if raw.rewritable.unwrap_or(false) {
            "CD-RW".into()
        } else {
            "CD-R".into()
        });
    }
    raw
}

fn count_toc_tracks(text: &str) -> usize {
    text.lines()
        .filter(|line| line.trim_start().starts_with("track:"))
        .count()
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
fn read_pvd(dev: &str) -> Option<(String, u64)> {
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

fn first_number(text: &str) -> Option<u64> {
    let digits: String = text
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn normalize_media(media: &str) -> String {
    let mut out = media.trim().to_string();
    for suffix in [
        " Sequential",
        " Restricted Overwrite",
        " Random Write",
        " Layer Jump Recording",
        " Dual Layer",
        " (Shell)",
    ] {
        if out.ends_with(suffix) {
            out.truncate(out.len() - suffix.len());
        }
    }
    out
}

fn nominal_capacity(media: &str) -> u64 {
    let media = media.to_lowercase();
    if media.contains("dl") || media.contains("dual layer") {
        if media.contains("bd") {
            50_000_000_000
        } else {
            8_500_000_000
        }
    } else if media.contains("bd") {
        25_000_000_000
    } else if media.contains("dvd") {
        4_700_000_000
    } else if media.contains("cd") {
        700_000_000
    } else {
        0
    }
}

fn infer_media_type(capacity: u64, rewritable: bool) -> String {
    if capacity < 1_000_000 {
        // 容量都没读出来时不要硬猜成 CD-R
        if rewritable {
            "CD-RW".into()
        } else {
            "未知".into()
        }
    } else if capacity < 1_000_000_000 {
        if rewritable {
            "CD-RW".into()
        } else {
            "CD-R".into()
        }
    } else if capacity < 30_000_000_000 {
        "DVD".into()
    } else {
        "BD".into()
    }
}

fn family_of(media_type: &str, capacity: u64) -> String {
    let lower = media_type.to_lowercase();
    if lower.contains("blu") || lower.contains("bd") {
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

fn is_rewritable(media_type: &str) -> bool {
    let lower = media_type.to_lowercase();
    lower.contains("rw") || lower.contains("re") || lower.contains("ram")
}

/// 执行刻录任务。
pub fn burn(
    window: &tauri::Window,
    job: &BurnJob,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(), String> {
    let dev = job.device_path.as_str();
    let disc = probe_disc(dev)?;
    info(
        window,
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
                info(window, "盘上状态没读出来，尝试按续刻写入…");
            }
        }
    } else if !blank {
        if !disc.rewritable {
            return Err("旧盘不可擦写，勾上续刻或换空白盘".into());
        }
        phase(window, "erasing", 2.0, "擦盘中…", "warn");
        erase_disc(window, dev, &disc.family, cancel)?;
        blank = true;
        close = true;
        info(window, "光盘已擦除，按全新光盘刻录");
    }

    if job.paths.is_empty() {
        return Err("先添加要刻的内容".into());
    }
    for path in &job.paths {
        if !Path::new(path).exists() {
            return Err(format!("路径不存在：{path}"));
        }
    }

    unmount_device(window, dev);

    let family = if disc.family == "unknown" {
        family_of(&disc.media_type, disc.capacity_bytes)
    } else {
        disc.family.clone()
    };

    // growisofs -M 只能续在 ISO9660 会话后面。Windows 直接“格式化”写入的盘是
    // UDF-only，没有 ISO 卷描述符，-M 会报 "doesn't look like isofs"（退出码 252）。
    if job.append && !blank && family != "cd" {
        if let Some(reason) = append_blocked_reason(&disc.fs, disc.rewritable) {
            return Err(reason);
        }
    }
    let stage = Stage::build(&job.paths)?;

    if !job.hide.is_empty() {
        info(
            window,
            &format!("新会话中将不再显示 {} 项原有内容", job.hide.len()),
        );
    }

    match family.as_str() {
        "cd" => burn_cd(window, job, dev, blank, close, &stage, cancel),
        _ => burn_dvd(window, job, dev, blank, close, &stage, cancel, &family),
    }?;

    if job.eject {
        eject_device(window, dev);
    }
    Ok(())
}

/// 判断“续刻”是否可行：只有 ISO9660 会话能被 growisofs -M 续写
/// （Joliet 是 ISO9660 的扩展，Windows 默认刻录格式，同样可以续写）。
/// 返回 None 表示可以尝试；Some(提示) 表示应当直接拒绝并说明原因。
fn append_blocked_reason(fs: &str, rewritable: bool) -> Option<String> {
    let upper = fs.to_uppercase();
    if upper.is_empty()
        || upper == "未知"
        || upper.contains("ISO9660")
        || upper.contains("JOLIET")
    {
        return None;
    }
    let hint = if rewritable {
        "取消“续刻”后重新刻录，程序会先擦除这张可擦写盘"
    } else {
        "这类盘请在 Windows 上刻录，或换一张空白盘"
    };
    Some(format!(
        "这张盘上是 {fs} 格式的数据，不是本工具写入的 ISO 会话，无法追加新会话；{hint}"
    ))
}

fn erase_disc(
    window: &tauri::Window,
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
    let code = run_privileged(window, &program, args, cancel, |line| {
        let line = line.trim();
        if !line.is_empty() {
            info(window, line);
        }
    })?;
    if code == 0 {
        return Ok(());
    }

    // DVD-RW 的快速擦除不一定支持，退回完整擦除再试一次。
    if tool == "dvd+rw-format" {
        info(window, "快速擦除失败，尝试完整擦除…");
        let full = vec!["-blank=full".to_string(), dev.to_string()];
        let code = run_privileged(window, &tool, full, cancel, |line| {
            let line = line.trim();
            if !line.is_empty() {
                info(window, line);
            }
        })?;
        if code == 0 {
            return Ok(());
        }
    }
    Err(format!("擦除失败（{tool} 退出码 {code}）"))
}

fn unmount_device(window: &tauri::Window, dev: &str) {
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
    info(window, "盘已挂载，先卸载…");
    if sys::which("udisksctl").is_some() {
        let _ = sys::run_capture("udisksctl", &["unmount", "-b", dev]);
    }
    for mp in mount_points {
        if let Some((_, 0)) = sys::run_capture("umount", &[mp.as_str()]) {
            continue;
        }
        // 免密助手：只允许卸载光驱挂载点，不会弹授权框
        if let Some((_, 0)) = run_helper(&["unmount", mp.as_str()]) {
            continue;
        }
        if sys::which("pkexec").is_some() {
            let _ = sys::run_capture("pkexec", &["umount", mp.as_str()]);
        }
    }
    if fs::read_to_string("/proc/mounts")
        .map(|t| t.lines().any(|l| l.split_whitespace().next() == Some(dev)))
        .unwrap_or(false)
    {
        info(window, "警告：光盘仍处于挂载状态，刻录可能失败");
    } else {
        info(window, "光盘已卸载");
    }
}

/// 受限提权助手（deb 部署到 /usr/lib/fuly-burn/fuly-helper，并写入 sudoers 白名单）。
/// 没有这个助手（旧安装包）时返回 None，调用方再退回 pkexec。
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
/// 优先 sudo -n（deb 安装时部署 /etc/sudoers.d/50-fuly-burn 免密白名单），
/// sudo 因白名单未覆盖被拒（输出带 "sudo:" 前缀）时退回 pkexec 交互授权。
/// 刻录工具必须发原始 SCSI 命令，普通用户会被内核以 EPERM 拒绝
/// （典型报错：growisofs ":-( unable to PREVENT MEDIA REMOVAL"）。
fn run_privileged<F>(
    window: &tauri::Window,
    program: &str,
    args: Vec<String>,
    cancel: &std::sync::atomic::AtomicBool,
    mut on_line: F,
) -> Result<i32, String>
where
    F: FnMut(String),
{
    let Some(abs) = sys::which(program) else {
        return Err(format!("未找到 {program}"));
    };
    let abs = abs.to_string_lossy().to_string();

    if sys::which("sudo").is_some() {
        let mut sudo_rejected = false;
        let mut sargs: Vec<String> = vec!["-n".into(), abs.clone()];
        sargs.extend(args.iter().cloned());
        let code = sys::run_stream("sudo", &sargs, cancel, |line| {
            if line.trim_start().starts_with("sudo:") {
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
        info(window, "sudo 免密不可用，尝试弹窗授权…");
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
    sys::run_stream("pkexec", &pargs, cancel, |line| on_line(line))
}

fn burn_cd(
    window: &tauri::Window,
    job: &BurnJob,
    dev: &str,
    blank: bool,
    close: bool,
    stage: &Stage,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(), String> {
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
        info(window, "读取光盘上一次会话信息…");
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
        info(window, &format!("上次会话地址：{msinfo}"));
        mk_args.push("-C".into());
        mk_args.push(msinfo.to_string());
        mk_args.push("-M".into());
        mk_args.push(dev.to_string());
        push_hide_args(&mut mk_args, job);
    }

    mk_args.push("-o".into());
    mk_args.push(iso.to_string_lossy().to_string());
    mk_args.push(stage.tree.to_string_lossy().to_string());

    phase(window, "preparing", 5.0, "生成 CD 镜像…", "info");
    run_tool(window, &mkiso, &mk_args, cancel, 5.0, 35.0, "preparing")?;

    let mut burn_args: Vec<String> = vec!["-v".into(), dev_arg];
    if job.speed > 0 {
        burn_args.push(format!("speed={}", job.speed));
    }
    if !close {
        burn_args.push("-multi".into());
    }
    burn_args.push("-data".into());
    burn_args.push(iso.to_string_lossy().to_string());

    phase(window, "writing", 35.0, "开始写入 CD…", "info");
    run_tool(window, &burner, &burn_args, cancel, 35.0, 99.0, "writing")?;
    if close {
        info(window, "CD 已关闭，之后不能再续刻");
    }
    Ok(())
}

fn burn_dvd(
    window: &tauri::Window,
    job: &BurnJob,
    dev: &str,
    blank: bool,
    close: bool,
    stage: &Stage,
    cancel: &std::sync::atomic::AtomicBool,
    family: &str,
) -> Result<(), String> {
    let grow = sys::pick(&["growisofs"]).ok_or(
        "未找到 growisofs，无法刻录 DVD/蓝光。请安装 dvd+rw-tools（Debian/Ubuntu）或 growisofs（cdrtools）",
    )?;
    let label = sys::ascii_label(&job.label);

    // 关键修复：空白盘必须用 -Z 写初始会话；只有已有数据的光盘才能用 -M 续刻。
    // 原 shell 脚本对新盘也传 -M，导致空白盘直接刻录失败。
    let mode = if blank { "-Z" } else { "-M" };
    info(
        window,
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
    if close {
        if family == "dvd" {
            args.push("-dvd-compat".into());
        }
    }
    if !blank {
        push_hide_args(&mut args, job);
    }
    args.push(stage.tree.to_string_lossy().to_string());

    phase(window, "writing", 4.0, "开始写入光盘…", "info");
    run_tool(window, &grow, &args, cancel, 4.0, 99.0, "writing")?;

    if close {
        info(window, "光盘已关闭，之后不能再续刻");
    }
    Ok(())
}

/// 用户在界面上删掉的原有文件，新会话目录里不再出现（数据仍留在盘上）。
fn push_hide_args(args: &mut Vec<String>, job: &BurnJob) {
    for name in &job.hide {
        // 目录在列表里带结尾斜杠，-hide 需要不带斜杠的路径
        let clean = name.trim_end_matches('/');
        if clean.is_empty() {
            continue;
        }
        args.push("-hide".into());
        args.push(format!("/{clean}"));
        args.push("-hide-joliet".into());
        args.push(format!("/{clean}"));
    }
}

fn run_tool(
    window: &tauri::Window,
    program: &str,
    args: &[String],
    cancel: &std::sync::atomic::AtomicBool,
    base: f64,
    span: f64,
    phase_name: &str,
) -> Result<(), String> {
    let mut last = base;
    let code = run_privileged(window, program, args.to_vec(), cancel, |line| {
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
                    window,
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
        }
        info(window, trimmed);
    })?;
    if code != 0 {
        return Err(format!("{program} 执行失败（退出码 {code}）"));
    }
    Ok(())
}

/// 手动弹出光盘（托盘/介质）。
pub fn eject(dev: &str) -> Result<(), String> {
    if let Some((_, 0)) = sys::run_capture("eject", &[dev]) {
        return Ok(());
    }
    if let Some((_, 0)) = sys::run_capture("udisksctl", &["eject", "-b", dev]) {
        return Ok(());
    }
    Err("未能弹出光盘，请手动弹出".into())
}

fn eject_device(window: &tauri::Window, dev: &str) {
    if let Some((_, 0)) = sys::run_capture("eject", &[dev]) {
        info(window, "光盘已弹出");
        return;
    }
    if sys::which("udisksctl").is_some() {
        if let Some((_, 0)) = sys::run_capture("udisksctl", &["eject", "-b", dev]) {
            info(window, "光盘已弹出");
            return;
        }
    }
    info(window, "未能自动弹出光盘，请手动弹出");
}

/// 通过 pkexec 给当前用户授予刻录机读写权限（立即生效，无需重新登录）。
pub fn grant_access(device_path: &str) -> Result<String, String> {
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

#[cfg(test)]
mod probe_tests {
    use super::*;

    // 以下样本全部来自麒麟 V4 真机（/dev/sr0 空盘、/dev/sr2 DVD-R）
    const UDEV_EMPTY: &str = "DEVTYPE=disk
ID_CDROM=1
ID_CDROM_CD=1
ID_CDROM_CD_R=1
ID_TYPE=cd
";

    const UDEV_DVD_R: &str = "DEVTYPE=disk
ID_CDROM=1
ID_CDROM_MEDIA=1
ID_CDROM_MEDIA_DVD_R=1
ID_CDROM_MEDIA_SESSION_COUNT=4
ID_CDROM_MEDIA_STATE=appendable
ID_TYPE=cd
";

    const UDEV_CD_R_BLANK: &str = "DEVTYPE=disk
ID_CDROM=1
ID_CDROM_MEDIA=1
ID_CDROM_MEDIA_CD_R=1
ID_CDROM_MEDIA_STATE=blank
ID_TYPE=cd
";

    const DVDINFO_DVD_R: &str = "INQUIRY:                [think   ][plusUltraslimDVD][1.01]
GET [CURRENT] CONFIGURATION:
 Mounted Media:         11h, DVD-R Sequential
 Media ID:              MCC 03RG20
 Current Write Speed:   8.0x1385=11080KB/s
READ DVD STRUCTURE[#10h]:
 Media Book Type:       00h, DVD-ROM book [revision 0]
 Legacy lead-out at:    2298496*2KB=4707319808
READ DVD STRUCTURE[#0h]:
 Media Book Type:       25h, DVD-R book [revision 5]
READ DISC INFORMATION:
 Disc status:           appendable
 Number of Sessions:    4
 State of Last Session: empty
READ TRACK INFORMATION[#1]:
 Track State:           complete incremental
 Track Start Address:   0*2KB
 Free Blocks:           0*2KB
 Track Size:            65264*2KB
 Last Recorded Address: 2047*2KB
READ TRACK INFORMATION[#3]:
 Track State:           complete incremental
 Track Start Address:   100784*2KB
 Free Blocks:           0*2KB
 Track Size:            2000*2KB
READ CAPACITY:          411136*2048=842006528
";

    const WODIM_PERMISSION_DENIED: &str = "wodim: Permission denied.
Cannot open SCSI driver!
For possible targets try 'wodim --devices' or 'wodim -scanbus'.
";

    const WODIM_ATIP_CDR: &str = "ATIP info from disk:
  Indicated writing power: 5
  Reference speed: 6
";

    const WODIM_ATIP_CDRW: &str = "ATIP info from disk:
  Is not unrestricted
  Is erasable
  Indicated writing power: 5
";

    #[test]
    fn empty_drive_has_no_media_properties() {
        let info = parse_udev_properties(UDEV_EMPTY);
        assert_ne!(info.present, Some(true));
        assert!(info.media.is_none(), "空光驱不能有介质类型");
        assert!(info.state.is_none());
    }

    #[test]
    fn dvdr_media_type_from_udev() {
        let info = parse_udev_properties(UDEV_DVD_R);
        assert_eq!(info.present, Some(true));
        assert_eq!(info.media.as_deref(), Some("DVD-R"));
        assert_eq!(info.state.as_deref(), Some("appendable"));
        assert_eq!(info.sessions, 4);
    }

    #[test]
    fn blank_cdr_media_type_from_udev() {
        let info = parse_udev_properties(UDEV_CD_R_BLANK);
        assert_eq!(info.media.as_deref(), Some("CD-R"));
        assert_eq!(info.state.as_deref(), Some("blank"));
    }

    #[test]
    fn dvdr_capacity_uses_legacy_lead_out() {
        let raw = parse_dvd_rw(DVDINFO_DVD_R);
        assert_eq!(raw.media.as_deref(), Some("DVD-R"));
        assert_eq!(raw.state.as_deref(), Some("appendable"));
        assert_eq!(raw.sessions, 4);
        assert_eq!(raw.format_capacity, Some(4_707_319_808));
        // appendable 盘上 READ CAPACITY 只有 842MB，不能当整盘容量
        assert_eq!(raw.capacity, Some(842_006_528));
        let used = raw.track_used.unwrap_or(0);
        assert_eq!(choose_capacity(411136, &raw, used), 4_707_319_808);
    }

    #[test]
    fn tiny_sysfs_size_is_not_a_capacity() {
        let raw = RawProbe::default();
        assert_eq!(choose_capacity(4, &raw, 0), 0);
        assert_eq!(choose_capacity(0, &raw, 0), 0);
    }

    #[test]
    fn failed_wodim_output_is_not_usable() {
        assert!(!probe_output_usable(WODIM_PERMISSION_DENIED));
        assert!(!probe_output_usable(""));
        assert!(probe_output_usable("TOC Type: 1 = CD-ROM\n"));
    }

    #[test]
    fn atip_identifies_cdr_and_cdrw() {
        let cdr = parse_cdrecord_atip(WODIM_ATIP_CDR);
        assert_eq!(cdr.media.as_deref(), Some("CD-R"));
        assert_eq!(cdr.rewritable, None);

        let cdrw = parse_cdrecord_atip(WODIM_ATIP_CDRW);
        assert_eq!(cdrw.media.as_deref(), Some("CD-RW"));
        assert_eq!(cdrw.rewritable, Some(true));
    }

    #[test]
    fn toc_track_count() {
        assert_eq!(count_toc_tracks("track: 1 data\ntrack: 2 data\n"), 2);
        assert_eq!(count_toc_tracks("TOC Type: 1 = CD-ROM\n"), 0);
    }

    #[test]
    fn unknown_capacity_does_not_guess_cdr() {
        assert_eq!(infer_media_type(0, false), "未知");
        assert_eq!(nominal_capacity("CD-R"), 700_000_000);
        assert_eq!(nominal_capacity("DVD-R"), 4_700_000_000);
        assert_eq!(nominal_capacity("VD-R"), 0);
    }

    #[test]
    fn merge_prefers_existing_media_and_max_capacity() {
        let mut base = RawProbe {
            media: Some("DVD-R".into()),
            state: Some("appendable".into()),
            ..Default::default()
        };
        let other = parse_dvd_rw(DVDINFO_DVD_R);
        merge_probe(&mut base, other);
        assert_eq!(base.media.as_deref(), Some("DVD-R"));
        assert_eq!(base.state.as_deref(), Some("appendable"));
        assert_eq!(base.format_capacity, Some(4_707_319_808));
        assert_eq!(base.sessions, 4);
    }

    #[test]
    fn append_blocked_for_foreign_filesystem() {
        let udf = append_blocked_reason("UDF", false).expect("UDF 盘不能续刻");
        assert!(udf.contains("空白盘"), "{udf}");

        let rw = append_blocked_reason("UDF", true).expect("UDF 盘不能续刻");
        assert!(rw.contains("擦除"), "{rw}");

        assert!(append_blocked_reason("ISO9660", false).is_none());
        assert!(append_blocked_reason("ISO9660+Joliet", false).is_none());
        assert!(append_blocked_reason("Joliet", false).is_none());
        assert!(append_blocked_reason("", false).is_none());
        assert!(append_blocked_reason("未知", false).is_none());
    }
}
