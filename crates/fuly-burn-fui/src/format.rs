//! 界面显示用的格式化函数，与旧前端的输出保持一致。

/// 把字节数格式化成 `1.2 MB` 之类的短文本。
#[must_use]
pub fn format_bytes(value: u64) -> String {
    if value == 0 {
        return "0 B".to_string();
    }
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut size = value as f64;
    let mut unit = 0usize;
    while size >= 1024.0 && unit < units.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    let digits = if unit == 0 || size >= 100.0 { 0 } else { 1 };
    format!("{size:.digits$} {}", units[unit])
}

/// 光盘状态的中文说明。
#[must_use]
pub fn state_text(state: &str) -> &'static str {
    match state {
        "blank" => "空白盘",
        "appendable" => "可续刻",
        "closed" => "已封盘",
        "unknown" => "识别不了",
        _ => "无光盘",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(100 * 1024), "100 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024 * 1024), "5.0 GB");
    }

    #[test]
    fn states() {
        assert_eq!(state_text("blank"), "空白盘");
        assert_eq!(state_text("appendable"), "可续刻");
        assert_eq!(state_text("closed"), "已封盘");
        assert_eq!(state_text("unknown"), "识别不了");
        assert_eq!(state_text(""), "无光盘");
    }
}
