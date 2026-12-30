//! 归档设置、界面主题偏好与刻录选项的本地持久化。
//!
//! 旧版把设置放在浏览器 `localStorage` 里；新界面没有 WebView，改存到用户配置目录下
//! 的一个 JSON 文件。读写失败一律静默退回默认值，不影响本次刻录。

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::app::{BurnOptions, SPEED_OPTIONS};
use crate::archive::{ArchiveSettings, DEFAULT_ARCHIVE_FORMAT, validate_archive_format};

/// 配置文件相对用户配置目录的名字。
const CONFIG_DIR: &str = "fuly-burn";
const CONFIG_FILE: &str = "archive-settings.json";
const APPEARANCE_FILE: &str = "appearance-settings.json";
const BURN_OPTIONS_FILE: &str = "burn-options.json";

/// 用户在设置里选择的界面主题；默认跟随系统。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppearancePreference {
    #[default]
    System,
    Light,
    Dark,
}

impl AppearancePreference {
    pub(crate) fn to_appearance(self) -> fui::Appearance {
        match self {
            Self::System => fui::Appearance::System,
            Self::Light => fui::Appearance::Light,
            Self::Dark => fui::Appearance::Dark,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct AppearanceFile {
    appearance: AppearancePreference,
}

fn config_dir() -> Option<PathBuf> {
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        // macOS 应用的配置数据放在 ~/Library/Application Support 下。
        std::env::var_os("HOME")
            .filter(|value| !value.is_empty())
            .map(|home| {
                PathBuf::from(home)
                    .join("Library")
                    .join("Application Support")
            })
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
    Some(base.join(CONFIG_DIR))
}

/// 当前用户的配置文件路径；拿不到配置目录时返回 `None`。
#[must_use]
pub fn config_path() -> Option<PathBuf> {
    Some(config_dir()?.join(CONFIG_FILE))
}

fn burn_options_path() -> Option<PathBuf> {
    Some(config_dir()?.join(BURN_OPTIONS_FILE))
}

fn appearance_path() -> Option<PathBuf> {
    Some(config_dir()?.join(APPEARANCE_FILE))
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

/// 读取界面主题偏好；文件不存在、读不了或内容不合法都退回自动跟随。
#[must_use]
pub fn load_appearance_preference() -> AppearancePreference {
    appearance_path().map_or_else(AppearancePreference::default, |path| {
        load_appearance_preference_from(&path)
    })
}

/// 保存界面主题偏好；尽力而为，失败返回 `false`（界面仍让本次会话的选择生效）。
pub fn save_appearance_preference(preference: AppearancePreference) -> bool {
    appearance_path().is_some_and(|path| save_appearance_preference_to(&path, preference))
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

fn parse_appearance_preference(raw: &str) -> Option<AppearancePreference> {
    serde_json::from_str::<AppearanceFile>(raw)
        .ok()
        .map(|file| file.appearance)
}

fn load_appearance_preference_from(path: &Path) -> AppearancePreference {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| parse_appearance_preference(&raw))
        .unwrap_or_default()
}

fn save_appearance_preference_to(path: &Path, preference: AppearancePreference) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    if fs::create_dir_all(parent).is_err() {
        return false;
    }
    let Ok(json) = serde_json::to_string_pretty(&AppearanceFile {
        appearance: preference,
    }) else {
        return false;
    };
    fs::write(path, json).is_ok()
}

/// 读取上次开始刻录时使用的选项；缺失或内容损坏时退回默认值。
#[must_use]
pub(crate) fn load_burn_options() -> BurnOptions {
    burn_options_path().map_or_else(BurnOptions::default, |path| load_burn_options_from(&path))
}

/// 保存本次刻录选项；尽力而为，失败不影响刻录。
pub(crate) fn save_burn_options(options: &BurnOptions) -> bool {
    burn_options_path().is_some_and(|path| save_burn_options_to(&path, options))
}

fn parse_burn_options(raw: &str) -> Option<BurnOptions> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    if !value.is_object() {
        return None;
    }
    let mut options: BurnOptions = serde_json::from_value(value).ok()?;
    options.label = options.label.trim().chars().take(32).collect();
    if options.label.is_empty() {
        options.label = BurnOptions::default().label;
    }
    if !SPEED_OPTIONS
        .iter()
        .any(|(speed, _)| *speed == options.speed)
    {
        options.speed = 0;
    }
    Some(options)
}

fn load_burn_options_from(path: &Path) -> BurnOptions {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| parse_burn_options(&raw))
        .unwrap_or_default()
}

fn save_burn_options_to(path: &Path, options: &BurnOptions) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    if fs::create_dir_all(parent).is_err() {
        return false;
    }
    let Ok(json) = serde_json::to_string_pretty(options) else {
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

    #[test]
    fn burn_options_round_trip() {
        let path = temp_path("burn-options-roundtrip");
        let options = BurnOptions {
            append: false,
            close_disc: true,
            label: "MY_DISC".into(),
            iso9660: false,
            joliet: true,
            udf: false,
            speed: 16,
            eject: false,
            hide_existing: true,
        };
        assert!(save_burn_options_to(&path, &options));
        assert_eq!(load_burn_options_from(&path), options);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn appearance_missing_file_defaults_to_system() {
        let path = temp_path("appearance-missing");
        assert_eq!(
            load_appearance_preference_from(&path),
            AppearancePreference::System
        );
    }

    #[test]
    fn appearance_round_trips() {
        for (tag, preference) in [
            ("appearance-system", AppearancePreference::System),
            ("appearance-light", AppearancePreference::Light),
            ("appearance-dark", AppearancePreference::Dark),
        ] {
            let path = temp_path(tag);
            assert!(save_appearance_preference_to(&path, preference));
            assert_eq!(load_appearance_preference_from(&path), preference);
            let _ = fs::remove_file(&path);
        }
    }

    #[test]
    fn appearance_invalid_values_fall_back_to_system() {
        assert_eq!(
            parse_appearance_preference(r#"{"appearance":"dark"}"#),
            Some(AppearancePreference::Dark)
        );
        assert_eq!(
            parse_appearance_preference(r#"{"appearance":"light"}"#),
            Some(AppearancePreference::Light)
        );
        assert_eq!(
            parse_appearance_preference(r#"{"appearance":"system"}"#),
            Some(AppearancePreference::System)
        );
        for raw in [
            "not json",
            "[]",
            "{}",
            r#"{"appearance":"sepia"}"#,
            r#"{"appearance":1}"#,
        ] {
            assert!(
                parse_appearance_preference(raw).is_none(),
                "invalid appearance should be rejected: {raw}"
            );
        }
        let path = temp_path("appearance-invalid");
        fs::create_dir_all(path.parent().expect("parent")).expect("create temp dir");
        fs::write(&path, r#"{"appearance":"sepia"}"#).expect("write invalid appearance");
        assert_eq!(
            load_appearance_preference_from(&path),
            AppearancePreference::System
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn burn_options_are_validated_on_load() {
        let parsed = parse_burn_options(
            r#"{"speed":99,"label":"  0123456789012345678901234567890123456789  ","hide_existing":true}"#,
        )
        .expect("object");
        assert_eq!(parsed.speed, 0);
        assert_eq!(parsed.label.chars().count(), 32);
        assert!(parsed.label.starts_with("0123456789"));
        assert!(parsed.hide_existing);
        assert!(parsed.append);
        assert_eq!(
            parse_burn_options(r#"{"label":"   ","speed":8}"#)
                .expect("object")
                .label,
            "FULY_DISC"
        );
        assert!(parse_burn_options("not json").is_none());
        assert!(parse_burn_options("[]").is_none());
    }
}
