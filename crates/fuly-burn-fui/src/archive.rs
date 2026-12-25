//! 日期归档文件夹的命名规则。
//!
//! 与 `fuly-burn-core` 的 `staging::resolve_archive_folder` 同规则：日期基础名后
//! 直接追加两位编号，取「已有同前缀编号的最大值 + 1」，不识别时不回填空洞。
//! 界面只负责显示与预先告知；真正刻录前核心层会按最新光盘内容再确认一次。

use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

use fui::Date;
use serde::{Deserialize, Serialize};

/// 持久化设置里用的键名（旧版前端用 localStorage；新界面写到配置文件）。
pub const ARCHIVE_SETTINGS_KEY: &str = "fuly-burn.archive-settings";
/// 默认的日期格式模板。
pub const DEFAULT_ARCHIVE_FORMAT: &str = "MMDD";
/// 设置页提供的快捷模板。
pub const ARCHIVE_FORMAT_PRESETS: [&str; 3] = ["MMDD", "YYYYMMDD", "YYYY-MM-DD"];
/// 生成的归档文件夹名允许的最大字符数。
pub const ARCHIVE_FOLDER_MAX_LENGTH: usize = 48;
/// 设置页输入框允许输入的最大字符数。
pub const ARCHIVE_FORMAT_MAX_INPUT: usize = 32;

/// 日期归档设置。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveSettings {
    /// 是否在每次刻录时把新内容放进日期文件夹。
    pub enabled: bool,
    /// 日期格式模板，大写 token：`YYYY`、`YY`、`MM`、`DD`。
    pub format: String,
}

impl Default for ArchiveSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            format: DEFAULT_ARCHIVE_FORMAT.to_string(),
        }
    }
}

impl ArchiveSettings {
    /// 规范化：去掉首尾空白，模板不合法时退回默认模板。
    #[must_use]
    pub fn sanitized(self) -> Self {
        let format = self.format.trim().to_string();
        let format = if validate_archive_format(&format).is_none() {
            format
        } else {
            DEFAULT_ARCHIVE_FORMAT.to_string()
        };
        Self {
            enabled: self.enabled,
            format,
        }
    }
}

/// 按日期渲染模板得到的归档文件夹名。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveFolderChoice {
    /// 文件夹名（不带结尾斜杠）。
    pub name: String,
    /// 是否因为 `01` 起的编号已被占用而顺延到了后面的编号。
    pub renamed: bool,
}

fn pad2(value: u32) -> String {
    format!("{value:02}")
}

/// 按本地日期把模板渲染成文件夹名；其余文字原样保留。
#[must_use]
pub fn format_archive_folder(format: &str, date: Date) -> String {
    let mut out = String::with_capacity(format.len() + 8);
    let mut rest = format;
    while let Some(ch) = rest.chars().next() {
        if let Some(tail) = rest.strip_prefix("YYYY") {
            out.push_str(&format!("{:04}", date.year()));
            rest = tail;
        } else if let Some(tail) = rest.strip_prefix("YY") {
            out.push_str(&pad2((date.year().rem_euclid(100)) as u32));
            rest = tail;
        } else if let Some(tail) = rest.strip_prefix("MM") {
            out.push_str(&pad2(u32::from(date.month())));
            rest = tail;
        } else if let Some(tail) = rest.strip_prefix("DD") {
            out.push_str(&pad2(u32::from(date.day())));
            rest = tail;
        } else {
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    out
}

/// 校验格式模板；`None` 表示可用，`Some` 是给用户看的错误说明。
#[must_use]
pub fn validate_archive_format(format: &str) -> Option<String> {
    validate_archive_format_on(format, Date::today())
}

/// 同上，但用指定的日期渲染（便于测试与预览）。
#[must_use]
pub fn validate_archive_format_on(format: &str, date: Date) -> Option<String> {
    let raw = format.trim();
    if raw.is_empty() {
        return Some("请填写日期格式，比如 MMDD".into());
    }
    let forbidden = |c: char| {
        matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || (c as u32) <= 0x1f
    };
    if raw.chars().any(forbidden) {
        return Some("不能包含 \\ / : * ? \" < > | 等字符".into());
    }
    let name = format_archive_folder(raw, date);
    if name.chars().count() > ARCHIVE_FOLDER_MAX_LENGTH {
        return Some(format!(
            "生成的文件夹名不能超过 {ARCHIVE_FOLDER_MAX_LENGTH} 个字符"
        ));
    }
    if name.starts_with('.') {
        return Some("文件夹名不能以点开头".into());
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Some("文件夹名不能以点或空格结尾".into());
    }
    None
}

/// 在已有顶层名字（可带结尾斜杠，大小写不敏感）中挑选下一个可用的归档目录名。
#[must_use]
pub fn unique_archive_folder(base: &str, existing: &[String]) -> ArchiveFolderChoice {
    let used: HashSet<String> = existing
        .iter()
        .map(|name| name.trim_end_matches('/').to_lowercase())
        .filter(|name| !name.is_empty())
        .collect();
    let lower_base = base.to_lowercase();
    let mut next_index: u64 = 1;
    for name in &used {
        let Some(suffix) = name.strip_prefix(&lower_base) else {
            continue;
        };
        if suffix.len() < 2 || !suffix.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if let Ok(serial) = suffix.parse::<u64>()
            && (1..100_000).contains(&serial)
        {
            next_index = next_index.max(serial + 1);
        }
    }
    for index in next_index..100_000 {
        let name = format!("{base}{index:02}");
        if !used.contains(&name.to_lowercase()) {
            return ArchiveFolderChoice {
                name,
                renamed: index > 1,
            };
        }
    }
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    ArchiveFolderChoice {
        name: format!("{base}{millis}"),
        renamed: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date() -> Date {
        Date::new(2026, 12, 24).expect("valid date")
    }

    #[test]
    fn renders_tokens_and_keeps_other_text() {
        assert_eq!(format_archive_folder("MMDD", date()), "1224");
        assert_eq!(format_archive_folder("YYYYMMDD", date()), "20261224");
        assert_eq!(format_archive_folder("YYYY-MM-DD", date()), "2026-12-24");
        assert_eq!(format_archive_folder("YY-MM", date()), "26-12");
        assert_eq!(format_archive_folder("第MM月", date()), "第12月");
        assert_eq!(format_archive_folder("mmm", date()), "mmm");
    }

    #[test]
    fn accepts_presets() {
        for preset in ARCHIVE_FORMAT_PRESETS {
            assert_eq!(validate_archive_format_on(preset, date()), None, "{preset}");
        }
    }

    #[test]
    fn reports_errors() {
        let cases = [
            ("", "请填写日期格式，比如 MMDD"),
            ("   ", "请填写日期格式，比如 MMDD"),
            ("MM/DD", "不能包含 \\ / : * ? \" < > | 等字符"),
            ("MM:DD", "不能包含 \\ / : * ? \" < > | 等字符"),
            (".MMDD", "文件夹名不能以点开头"),
            ("MMDD.", "文件夹名不能以点或空格结尾"),
        ];
        for (input, expected) in cases {
            assert_eq!(
                validate_archive_format_on(input, date()).as_deref(),
                Some(expected),
                "{input:?}"
            );
        }
        let long = "x".repeat(49);
        assert_eq!(
            validate_archive_format_on(&long, date()).as_deref(),
            Some("生成的文件夹名不能超过 48 个字符")
        );
        assert_eq!(validate_archive_format_on(&"x".repeat(48), date()), None);
    }

    #[test]
    fn trims_only_for_validation_and_rendering() {
        // 校验用 trim 后的模板，但 format_archive_folder 本身保留原样。
        assert_eq!(format_archive_folder(" MMDD ", date()), " 1224 ");
        // 和旧版 archive.ts 一样：前后空白在校验前被裁掉，因此不算错误。
        assert_eq!(validate_archive_format_on("MMDD ", date()), None);
        assert_eq!(validate_archive_format_on(" MMDD", date()), None);
    }

    #[test]
    fn starts_from_zero_one_when_free() {
        let choice = unique_archive_folder("1224", &[]);
        assert_eq!(choice.name, "122401");
        assert!(!choice.renamed);
    }

    #[test]
    fn takes_max_serial_plus_one() {
        let existing = vec![
            "122401".to_string(),
            "122403/".to_string(),
            "1224".to_string(),
            "122499999".to_string(),
        ];
        let choice = unique_archive_folder("1224", &existing);
        // 和旧版 archive.ts 一致：99999 是合法编号，顺延到 100000 后编号窗口
        // 用完，退回时间戳兜底名，而不是回填 122404。
        assert!(choice.name.starts_with("1224"));
        assert!(choice.name.len() > 6, "fallback name: {}", choice.name);
        assert_ne!(choice.name, "122404");
        assert!(choice.renamed);

        let usable: Vec<String> = existing.iter().take(3).cloned().collect();
        let choice = unique_archive_folder("1224", &usable);
        assert_eq!(choice.name, "122404");
        assert!(choice.renamed);
    }

    #[test]
    fn ignores_other_prefixes_and_suffixes() {
        let existing = vec![
            "1224abc".to_string(),
            "12241".to_string(),
            "0122401".to_string(),
            "X122402".to_string(),
        ];
        let choice = unique_archive_folder("1224", &existing);
        assert_eq!(choice.name, "122401");
        assert!(!choice.renamed);
    }

    #[test]
    fn case_insensitive_and_slashes() {
        let existing = vec!["A122401/".to_string()];
        let choice = unique_archive_folder("a1224", &existing);
        assert_eq!(choice.name, "a122402");
        assert!(choice.renamed);
    }

    #[test]
    fn sanitize_falls_back_to_default() {
        let s = ArchiveSettings {
            enabled: false,
            format: "  bad/name ".into(),
        }
        .sanitized();
        assert!(!s.enabled);
        assert_eq!(s.format, "MMDD");
        let s = ArchiveSettings {
            enabled: true,
            format: "  YYYY ".into(),
        }
        .sanitized();
        assert_eq!(s.format, "YYYY");
    }
}
