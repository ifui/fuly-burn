//! 光盘介质的纯解析逻辑：不依赖 tauri / 设备 I/O，Windows 与 Linux 都能编译，
//! 单测可以直接在开发机上运行（此前这些测试锁在 linux 模块里无法本地验证）。
// 调用方大多在 linux 模块里；Windows 构建下本模块只被单测使用，抑制 dead_code 提示。
#![allow(dead_code)]

#[derive(Default)]
pub(crate) struct RawProbe {
    pub(crate) media: Option<String>,
    pub(crate) state: Option<String>,
    pub(crate) label: Option<String>,
    pub(crate) capacity: Option<u64>,
    /// 物理整盘容量（READ FORMAT CAPACITIES）；多会话盘上 READ CAPACITY 不可靠
    pub(crate) format_capacity: Option<u64>,
    /// 空白盘的整盘容量（READ CAPACITY 返回 0 时用 Free Blocks 推算）
    pub(crate) blank_capacity: Option<u64>,
    /// 已写区域结束地址（多会话盘上 PVD 只能读到第一会话，需要用它兜底）
    pub(crate) track_used: Option<u64>,
    pub(crate) used: Option<u64>,
    pub(crate) sessions: u32,
    pub(crate) rewritable: Option<bool>,
}

/// 合并探测结果：媒体类型/状态以先到者为准（udev 优先），容量/已用取最大。
pub(crate) fn merge_probe(dst: &mut RawProbe, src: RawProbe) {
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

/// 已用容量。
/// 空白盘一律 0：DVD+RW / BD-RE 等空白已格式化盘整盘表现为一条“可见完整轨道”，
/// Track Size 等于整盘大小，直接取轨道结束地址会把空白盘算成“已用 100%”。
/// 非空白盘取文件系统已用与轨道结束地址的最大值；都没有时退回 READ CAPACITY
/// （appendable 盘上该值≈当前已用量）。
pub(crate) fn resolve_used(state: &str, raw: &RawProbe, read_capacity: u64) -> u64 {
    if state == "blank" {
        return 0;
    }
    let used = raw.used.unwrap_or(0).max(raw.track_used.unwrap_or(0));
    if used > 0 {
        used
    } else {
        read_capacity
    }
}

/// 整盘容量：优先真实探测值；sysfs 的 size 弹盘后不清零、空盘上可能只有几个扇区，
/// 小于 1MB 一律视为解析噪声。
pub(crate) fn choose_capacity(sectors: u64, raw: &RawProbe, used: u64) -> u64 {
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

/// appendable 盘拿不到整盘容量（READ CAPACITY 只有已用量）时按介质规格兜底；
/// 已封盘的容量是真实终值，保留不动；有真实整盘容量时不覆盖。
pub(crate) fn floor_capacity(state: &str, capacity: u64, used: u64, media_type: &str) -> u64 {
    if state == "closed" || capacity > used {
        return capacity;
    }
    let nominal = nominal_capacity(media_type);
    nominal.max(capacity)
}

/// 探测工具的输出来自真实光驱，而不是“打不开设备”的报错。
/// 关键：不能把失败输出当成“空白盘”——否则无权限时会把空光驱/任何盘都判成空白。
pub(crate) fn probe_output_usable(text: &str) -> bool {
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

pub(crate) fn parse_dvd_rw(text: &str) -> RawProbe {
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

/// 从 wodim/cdrecord 的 ATIP 输出判断 CD 介质类型。
pub(crate) fn parse_cdrecord_atip(text: &str) -> RawProbe {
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

pub(crate) fn count_toc_tracks(text: &str) -> usize {
    text.lines()
        .filter(|line| line.trim_start().starts_with("track:"))
        .count()
}

/// 从 udev 属性里解析介质信息。
/// 注意区分 ID_CDROM_MEDIA_*（盘）和 ID_CDROM_*（驱动器能力，任何盘都可能有）。
#[derive(Default)]
pub(crate) struct UdevInfo {
    pub(crate) present: Option<bool>,
    pub(crate) media: Option<String>,
    pub(crate) rewritable: bool,
    pub(crate) state: Option<String>,
    pub(crate) sessions: u32,
}

pub(crate) fn parse_udev_properties(text: &str) -> UdevInfo {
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

pub(crate) fn normalize_media(media: &str) -> String {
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

pub(crate) fn first_number(text: &str) -> Option<u64> {
    let digits: String = text
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

pub(crate) fn nominal_capacity(media: &str) -> u64 {
    let media = media.to_lowercase();
    // 取常见盘型的真实容量并留少量余量：
    // CD 80min ≈ 737MB（按 700MB 算会误拦 700~736MB 的内容），
    // DVD-R 整盘 4,707,319,808B（2298496 扇区），DVD+RW 4,706,074,624B。
    if media.contains("dl") || media.contains("dual layer") {
        if media.contains("bd") {
            50_000_000_000
        } else {
            8_530_000_000
        }
    } else if media.contains("bd") {
        25_000_000_000
    } else if media.contains("dvd") {
        4_706_000_000
    } else if media.contains("cd") {
        736_000_000
    } else {
        0
    }
}

pub(crate) fn infer_media_type(capacity: u64, rewritable: bool) -> String {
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

pub(crate) fn family_of(media_type: &str, capacity: u64) -> String {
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

pub(crate) fn is_rewritable(media_type: &str) -> bool {
    let lower = media_type.to_lowercase();
    lower.contains("rw") || lower.contains("re") || lower.contains("ram")
}

/// macOS `drutil list` 输出里的一台刻录机。`index` 从 1 开始，对应 `drutil -drive N`。
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DrutilDrive {
    pub(crate) index: u32,
    pub(crate) vendor: String,
    pub(crate) product: String,
    pub(crate) rev: String,
}

/// 解析 `drutil list` 的表格（旧版表头 `Vendor / Product / Rev`，新版还带
/// `Bus / SupportLevel` 并在行首有驱动器序号；结尾 `Found N ...`）。
/// 产品名本身可能带空格，版本号之前的部分都是产品名。
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn parse_drutil_list(text: &str) -> Vec<DrutilDrive> {
    let mut drives = Vec::new();
    // 新版 drutil 的表格在行首多一列序号、在末尾多出 Bus / SupportLevel 两列，
    // 旧版只有 Vendor / Product / Rev。用表头判断末尾多了哪几列（各占一个词）。
    let mut extra_columns = 0usize;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("Vendor") && line.contains("Product") && line.contains("Rev") {
            extra_columns =
                usize::from(line.contains("Bus")) + usize::from(line.contains("SupportLevel"));
            continue;
        }
        if line.starts_with("Found") || line.starts_with("No ") || line.contains("drutil:") {
            continue;
        }
        // 行首的序号是 `drutil -drive N` 使用的编号。
        let mut index = 0u32;
        let mut rest = line;
        let digits: String = line.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            if let Ok(number) = digits.parse() {
                if line[digits.len()..]
                    .chars()
                    .next()
                    .is_some_and(char::is_whitespace)
                {
                    index = number;
                    rest = line[digits.len()..].trim_start();
                }
            }
        }
        if index == 0 {
            index = drives.len() as u32 + 1;
        }
        let tokens: Vec<&str> = rest.split_whitespace().collect();
        let Some(core_len) = tokens.len().checked_sub(extra_columns) else {
            continue;
        };
        let core = &tokens[..core_len];
        if core.len() < 2 {
            continue;
        }
        let vendor = core[0].to_string();
        let (product, rev) = if core.len() >= 3 {
            (
                core[1..core.len() - 1].join(" "),
                core[core.len() - 1].to_string(),
            )
        } else {
            (core[1].to_string(), String::new())
        };
        if vendor.is_empty() || product.is_empty() {
            continue;
        }
        drives.push(DrutilDrive {
            index,
            vendor,
            product,
            rev,
        });
    }
    drives
}

/// `drutil -drive N status` 中与刻录相关的字段。
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct DrutilStatus {
    /// `Name:` 的原始值，通常是 `/dev/disk2`。
    pub(crate) disk: Option<String>,
    pub(crate) media_type: Option<String>,
    /// 规范化为 blank / appendable / closed；读不出时 None。
    pub(crate) state: Option<String>,
    pub(crate) write_protected: bool,
    pub(crate) used_bytes: Option<u64>,
    pub(crate) capacity_bytes: Option<u64>,
}

/// 从包含 `blocks: N / ...` 的行里取块数。drutil 的每一块是 2048 字节。
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn drutil_blocks(line: &str) -> Option<u64> {
    let idx = line.find("blocks:")?;
    let rest = line[idx + "blocks:".len()..].trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// 解析 `drutil -drive N status` 的输出（空光驱只有表头/`No Media` 时返回默认值）。
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn parse_drutil_status(text: &str) -> DrutilStatus {
    let mut st = DrutilStatus::default();
    let mut used_blocks: Option<u64> = None;
    let mut free_blocks: Option<u64> = None;
    let mut over_blocks: Option<u64> = None;
    for raw_line in text.lines() {
        let line = raw_line.trim();
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("type:") {
            // 真机上 Type 与 Name 在同一行：`Type: BD-R   Name: /dev/disk5`。
            let mut value = line["type:".len()..].trim();
            if let Some(pos) = value.to_ascii_lowercase().find("name:") {
                let name = value[pos + "name:".len()..].trim();
                if !name.is_empty() {
                    st.disk = Some(name.to_string());
                }
                value = value[..pos].trim();
            }
            let value_lower = value.to_ascii_lowercase();
            if !value.is_empty()
                && !value_lower.contains("no media")
                && !value_lower.contains("none inserted")
                && value_lower != "none"
            {
                st.media_type = Some(value.to_string());
            }
        }
        // 旧版 drutil 把 Name 单独放在下一行；两种格式都要识别。
        if lower.starts_with("name:") {
            let value = line["name:".len()..].trim();
            if !value.is_empty() {
                st.disk = Some(value.to_string());
            }
        } else if lower.starts_with("writability:") {
            let value = line["writability:".len()..].trim().to_ascii_lowercase();
            st.write_protected = value.contains("write-protected")
                || value.contains("write protected")
                || value.contains("read-only")
                || value.contains("read only");
            // 顺序重要："not appendable" 也包含 "appendable"。
            st.state = if value.contains("blank") {
                Some("blank".to_string())
            } else if value.contains("not appendable")
                || value.contains("complete")
                || value.contains("closed")
                || value.contains("finalized")
                || st.write_protected
            {
                Some("closed".to_string())
            } else if value.contains("appendable") {
                Some("appendable".to_string())
            } else {
                None
            };
        }
        if lower.starts_with("space used:") {
            used_blocks = drutil_blocks(line);
        } else if lower.starts_with("space free:") {
            free_blocks = drutil_blocks(line);
        } else if lower.starts_with("overwritable") {
            over_blocks = drutil_blocks(line);
        }
    }
    // 压制盘（CD-ROM / DVD-ROM 等）的 `Writability:` 为空，但已用空间大于 0，
    // 不能再写入，归为已封盘；未写过的空白可写盘不会有“已用空间”。
    if st.state.is_none()
        && st.disk.is_some()
        && used_blocks.unwrap_or(0) > 0
        && !st.write_protected
    {
        st.state = Some("closed".to_string());
    }
    const SECTOR_BYTES: u64 = 2048;
    let used = used_blocks.unwrap_or(0);
    st.used_bytes = used_blocks.map(|blocks| blocks * SECTOR_BYTES);
    // 空白盘的“已用”是 0，整盘容量看 Space Free；已写盘用 已用+可用；
    // 已封盘 Space Free 可能为 0，此时容量就是已用量。
    let mut total: Option<u64> = None;
    for candidate in [
        free_blocks.map(|blocks| used + blocks),
        over_blocks.map(|blocks| used + blocks),
        if used > 0 { Some(used) } else { None },
    ]
    .into_iter()
    .flatten()
    {
        total = Some(total.map_or(candidate, |current| current.max(candidate)));
    }
    st.capacity_bytes = total.map(|blocks| blocks * SECTOR_BYTES);
    st
}

/// `drutil` 的 `Name`（如 `/dev/disk2`）转成原始字符设备 `/dev/rdisk2`。
/// 分区节点（`disk2s1`）返回 None。
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn drutil_raw_device(name: &str) -> Option<String> {
    let base = name.trim().rsplit('/').next()?;
    let number = base
        .strip_prefix("rdisk")
        .or_else(|| base.strip_prefix("disk"))?;
    if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(format!("/dev/rdisk{number}"))
}

/// 整盘块设备路径（如 `/dev/disk2`），供 `diskutil` 使用。
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn drutil_whole_disk(name: &str) -> Option<String> {
    let base = name.trim().rsplit('/').next()?;
    let number = base
        .strip_prefix("rdisk")
        .or_else(|| base.strip_prefix("disk"))?;
    if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(format!("/dev/disk{number}"))
}

#[cfg(test)]
mod tests {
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

    // 空白 DVD+RW：整盘已格式化，表现为一条覆盖全盘的可见轨道
    const DVDINFO_DVD_PLUS_RW_BLANK: &str =
        "INQUIRY:                [think   ][plusUltraslimDVD][1.01]
GET [CURRENT] CONFIGURATION:
 Mounted Media:         1Ah, DVD+RW
 Current Write Speed:   4.0x1385=5540KB/s
READ DVD STRUCTURE[#0h]:
 Media Book Type:       00h, DVD-ROM book [revision 0]
READ DISC INFORMATION:
 Disc status:           blank
 Number of Sessions:    1
 State of Last Session: complete
READ FORMAT CAPACITIES:
 formatted:             2297888*2048=4706074624
 00h(300):              2297888*2048=4706074624
READ TRACK INFORMATION[#1]:
 Track State:           complete incremental
 Track Start Address:   0*2KB
 Free Blocks:           2297888*2KB
 Track Size:            2297888*2KB
READ CAPACITY:          2297888*2048=4706074624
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
    fn blank_dvd_plus_rw_has_zero_used() {
        let raw = parse_dvd_rw(DVDINFO_DVD_PLUS_RW_BLANK);
        assert_eq!(raw.state.as_deref(), Some("blank"));
        // 空白盘：可见轨道覆盖整盘，track_used 会等于整盘大小，必须忽略
        assert_eq!(raw.track_used, Some(4_706_074_624));
        assert_eq!(resolve_used("blank", &raw, raw.capacity.unwrap_or(0)), 0);
        // 整盘容量来自 FORMAT CAPACITIES / READ CAPACITY
        assert_eq!(choose_capacity(4, &raw, 0), 4_706_074_624);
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
        assert_eq!(nominal_capacity("CD-R"), 736_000_000);
        assert_eq!(nominal_capacity("DVD-R"), 4_706_000_000);
        assert_eq!(nominal_capacity("VD-R"), 0);
    }

    #[test]
    fn blank_disc_used_is_zero_even_with_track_info() {
        // 空白 DVD+RW 整盘表现为一条可见完整轨道，Track Size = 整盘大小
        let raw = RawProbe {
            track_used: Some(4_706_074_624),
            used: Some(4_706_074_624),
            ..Default::default()
        };
        assert_eq!(resolve_used("blank", &raw, 4_706_074_624), 0);
    }

    #[test]
    fn appendable_used_takes_track_end_then_read_capacity() {
        let raw = RawProbe {
            used: Some(400_000_000),
            track_used: Some(1_500_000_000),
            ..Default::default()
        };
        assert_eq!(resolve_used("appendable", &raw, 0), 1_500_000_000);
        // 都没有时退回 READ CAPACITY（appendable 盘上该值≈已用）
        let empty = RawProbe::default();
        assert_eq!(resolve_used("appendable", &empty, 842_006_528), 842_006_528);
        assert_eq!(resolve_used("blank", &empty, 842_006_528), 0);
    }

    #[test]
    fn appendable_capacity_floors_to_nominal() {
        // READ CAPACITY 只有已用量时，整盘容量不能被当成已用量
        assert_eq!(
            floor_capacity("appendable", 842_006_528, 842_006_528, "DVD-R"),
            4_706_000_000
        );
        // 已封盘保留真实容量
        assert_eq!(
            floor_capacity("closed", 300_000_000, 300_000_000, "CD-R"),
            300_000_000
        );
        // 真实整盘容量不被覆盖
        assert_eq!(
            floor_capacity("appendable", 4_707_319_808, 842_006_528, "DVD-R"),
            4_707_319_808
        );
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
}

#[cfg(test)]
mod drutil_tests {
    use super::*;

    const LIST: &str = " Vendor   Product           Rev\n ASUS     SDRW-08D2S-U      A101\n\n Found 1 DVD Writer.\n";

    #[test]
    fn drutil_list_keeps_product_words_and_index() {
        let drives = parse_drutil_list(LIST);
        assert_eq!(drives.len(), 1);
        assert_eq!(drives[0].index, 1);
        assert_eq!(drives[0].vendor, "ASUS");
        assert_eq!(drives[0].product, "SDRW-08D2S-U");
        assert_eq!(drives[0].rev, "A101");

        let multi_word = " Vendor   Product           Rev\n HL-DT-ST BD-RE  BH16NS55 1.02\n";
        let drives = parse_drutil_list(multi_word);
        assert_eq!(drives[0].vendor, "HL-DT-ST");
        assert_eq!(drives[0].product, "BD-RE BH16NS55");
        assert_eq!(drives[0].rev, "1.02");
    }

    #[test]
    fn drutil_list_empty_and_no_drive() {
        assert!(parse_drutil_list("No drives found.\n").is_empty());
        assert!(parse_drutil_list("").is_empty());
    }

    // 以下样本摘自 macOS 用户贴在公开 issue 里的真实 drutil 输出
    // （libcdio/libcdio-C#38、SilvercodeStudio/Silverside#5、m23y83/burningarchive#2）。
    const LIST_MODERN: &str = "Vendor   Product           Rev   Bus       SupportLevel\n1  HL-DT-ST BD-RE  WH16NS40   1.05  USB       Unsupported\n";

    #[test]
    fn drutil_list_modern_columns_with_leading_index() {
        let drives = parse_drutil_list(LIST_MODERN);
        assert_eq!(drives.len(), 1);
        assert_eq!(drives[0].index, 1);
        assert_eq!(drives[0].vendor, "HL-DT-ST");
        assert_eq!(drives[0].product, "BD-RE WH16NS40");
        assert_eq!(drives[0].rev, "1.05");
    }

    const REAL_BD_R_BLANK: &str = "Vendor   Product           Rev\nHL-DT-ST BD-RE  WH16NS40   1.05\nType: BD-R                 Name: /dev/disk5\nWrite Speeds: 4x, 6x, 8x, 10x, 12x\nOverwritable: 2715:25:17         blocks: 12219392 / 25.03GB / 23.31GiB\nSpace Free: 2715:25:17         blocks: 12219392 / 25.03GB / 23.31GiB\nSpace Used:   00:00:00         blocks:        0 / 0.00MB /   0.00MiB\nWritability: appendable, blank, overwritable\nMedia ID: RITEK BR3\n";

    #[test]
    fn drutil_status_real_blank_bd_r_with_name_on_type_line() {
        let st = parse_drutil_status(REAL_BD_R_BLANK);
        assert_eq!(st.disk.as_deref(), Some("/dev/disk5"));
        assert_eq!(st.media_type.as_deref(), Some("BD-R"));
        assert_eq!(st.state.as_deref(), Some("blank"));
        assert_eq!(st.used_bytes, Some(0));
        assert_eq!(st.capacity_bytes, Some(12_219_392 * 2048));
        assert!(!st.write_protected);
    }

    const REAL_PRESSED_CD: &str = "Vendor   Product           Rev\nASUS     SDRW-08U7M-U      A112\nType: CD-ROM               Name: /dev/disk5\nSessions: 1                  Tracks: 1\nOverwritable:   00:00:00         blocks:        0 /   0.00MB /   0.00MiB\nSpace Free:   00:00:00         blocks:        0 /   0.00MB /   0.00MiB\nSpace Used:   60:02:15         blocks:   270165 / 553.30MB / 527.67MiB\nWritability:\n";

    #[test]
    fn drutil_status_real_pressed_cd_is_closed() {
        let st = parse_drutil_status(REAL_PRESSED_CD);
        assert_eq!(st.disk.as_deref(), Some("/dev/disk5"));
        assert_eq!(st.media_type.as_deref(), Some("CD-ROM"));
        assert_eq!(st.state.as_deref(), Some("closed"));
        assert_eq!(st.used_bytes, Some(270_165 * 2048));
        assert_eq!(st.capacity_bytes, Some(270_165 * 2048));
        assert!(!st.write_protected);
    }

    const BLANK_DVD_PLUS_RW: &str = " Vendor   Product           Rev\n ASUS     SDRW-08D2S-U      A101\n   Type: DVD+RW\n   Name: /dev/disk4\n   Writability: appendable, blank, overwritable\n   Space Used:      00:00:00  / 0.00MB       blocks:        0 / 0.00MB\n   Space Free:      7:57:00  / 4.38GB       blocks:  2295104 / 4.38GB\n";

    #[test]
    fn drutil_status_blank_rewritable_capacity() {
        let st = parse_drutil_status(BLANK_DVD_PLUS_RW);
        assert_eq!(st.disk.as_deref(), Some("/dev/disk4"));
        assert_eq!(st.media_type.as_deref(), Some("DVD+RW"));
        assert_eq!(st.state.as_deref(), Some("blank"));
        assert_eq!(st.used_bytes, Some(0));
        assert_eq!(st.capacity_bytes, Some(2_295_104 * 2048));
        assert!(!st.write_protected);
    }

    #[test]
    fn drutil_status_closed_not_appendable_is_closed() {
        let text = "Type: DVD-R\nName: /dev/disk2\nWritability: complete, not appendable\nSpace Used: 00:00:00 / 0.00MB blocks: 1000 / 1.95MB\nSpace Free: 0:00:00 / 0.00MB blocks: 0 / 0.00MB\n";
        let st = parse_drutil_status(text);
        assert_eq!(st.state.as_deref(), Some("closed"));
        assert_eq!(st.used_bytes, Some(1000 * 2048));
        assert_eq!(st.capacity_bytes, Some(1000 * 2048));
    }

    #[test]
    fn drutil_status_appendable_and_write_protected() {
        let appendable = parse_drutil_status("Type: DVD+R\nName: /dev/disk2\nWritability: appendable\n blocks ignored\nSpace Used: blocks: 2000 / 4.00MB\nSpace Free: blocks: 1000 / 2.00MB\n");
        assert_eq!(appendable.state.as_deref(), Some("appendable"));
        assert_eq!(appendable.used_bytes, Some(2000 * 2048));
        assert_eq!(appendable.capacity_bytes, Some(3000 * 2048));

        let protected =
            parse_drutil_status("Type: DVD-RW\nWritability: appendable, write protected\n");
        assert!(protected.write_protected);
        assert_eq!(protected.state.as_deref(), Some("closed"));
    }

    #[test]
    fn drutil_status_empty_drive_has_no_medium() {
        let st = parse_drutil_status(
            " Vendor   Product           Rev\n ASUS     SDRW-08D2S-U      A101\n",
        );
        assert_eq!(st.disk, None);
        assert_eq!(st.media_type, None);
        assert_eq!(st.state, None);
    }

    #[test]
    fn drutil_name_to_device_nodes() {
        assert_eq!(
            drutil_raw_device("/dev/disk2").as_deref(),
            Some("/dev/rdisk2")
        );
        assert_eq!(drutil_raw_device("rdisk5").as_deref(), Some("/dev/rdisk5"));
        assert_eq!(drutil_raw_device("/dev/disk2s1"), None);
        assert_eq!(
            drutil_whole_disk("/dev/rdisk2").as_deref(),
            Some("/dev/disk2")
        );
        assert_eq!(
            drutil_whole_disk("/dev/disk2").as_deref(),
            Some("/dev/disk2")
        );
        assert_eq!(drutil_whole_disk("garbage"), None);
    }
}
