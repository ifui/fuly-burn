//! 归档设置的本地持久化。
//!
//! 旧版把设置放在浏览器 `localStorage` 里；新界面没有 WebView，改存到用户配置目录下
//! 的一个 JSON 文件。读写失败一律静默退回默认值，不影响本次刻录。

use std::fs;
use std::path::{Path, PathBuf};

use crate::archive::{ArchiveSettings, DEFAULT_ARCHIVE_FORMAT, validate_archive_format};

/// 配置文件相对用户配置目录的名字。
const CONFIG_DIR: &str = "fuly-burn";
const CONFIG_FILE: &str = "archive-settings.json";

/// 当前用户的配置文件路径；拿不到配置目录时返回 `None`。
#[must_use]
pub fn config_path() -> Option<PathBuf> {
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .filter(|value| !value.is_empty())
                    .map(|home| PathBuf::from(home).join(".config"))
            })
    }?;
    Some(base.join(CONFIG_DIR).join(CONFIG_FILE))
}

/// 读取设置；文件不存在、读不了或内容不合法都退回默认设置。
#[must_use]
pub fn load_archive_settings() -> ArchiveSettings {
    config_path().map_or_else(ArchiveSettings::default, |path| {
        load_archive_settings_from(&path)
    })
}

/// 保存设置；尽力而为，失败返回 `false`（界面仍让本次会话的设置生效）。
pub fn save_archive_settings(settings: &ArchiveSettings) -> bool {
    config_path().is_some_and(|path| save_archive_settings_to(&path, settings))
}

fn parse_settings(raw: &str) -> Option<ArchiveSettings> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    let record = value.as_object()?;
    let enabled = record
        .get("enabled")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(true);
    let format = match record.get("format") {
        Some(serde_json::Value::String(format)) => format.trim().to_string(),
        _ => DEFAULT_ARCHIVE_FORMAT.to_string(),
    };
    let format = if validate_archive_format(&format).is_some() {
        DEFAULT_ARCHIVE_FORMAT.to_string()
    } else {
        format
    };
    Some(ArchiveSettings { enabled, format })
}

fn load_archive_settings_from(path: &Path) -> ArchiveSettings {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| parse_settings(&raw))
        .unwrap_or_default()
}

fn save_archive_settings_to(path: &Path, settings: &ArchiveSettings) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    if fs::create_dir_all(parent).is_err() {
        return false;
    }
    let Ok(json) = serde_json::to_string_pretty(settings) else {
        return false;
    };
    fs::write(path, json).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(tag: &str) -> PathBuf {
        // 测试产物放在本 crate 的 target 内，不写系统临时目录或用户配置目录。
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-tmp")
            .join("settings")
            .join(format!(
                "fuly-burn-settings-test-{}-{tag}.json",
                std::process::id()
            ))
    }

    #[test]
    fn missing_file_gives_defaults() {
        let path = temp_path("missing");
        assert_eq!(
            load_archive_settings_from(&path),
            ArchiveSettings::default()
        );
    }

    #[test]
    fn round_trips() {
        let path = temp_path("roundtrip");
        let settings = ArchiveSettings {
            enabled: false,
            format: "YYYY-MM-DD".into(),
        };
        assert!(save_archive_settings_to(&path, &settings));
        assert_eq!(load_archive_settings_from(&path), settings);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn invalid_format_falls_back() {
        let parsed = parse_settings(r#"{"enabled":false,"format":"MM/DD"}"#).expect("object");
        assert!(!parsed.enabled);
        assert_eq!(parsed.format, "MMDD");
        let parsed = parse_settings(r#"{"format":" YYYY "}"#).expect("object");
        assert!(parsed.enabled);
        assert_eq!(parsed.format, "YYYY");
        assert!(parse_settings("not json").is_none());
        assert!(parse_settings("[]").is_none());
    }
}
