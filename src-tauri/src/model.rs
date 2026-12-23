use serde::{Deserialize, Serialize};

/// 刻录机信息。Linux 的 id 是设备节点，Windows 的 id 是 IMAPI2 recorder id。
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub id: String,
    pub path: String,
    pub name: String,
    pub vendor: String,
    pub model: String,
    pub drive_letter: Option<String>,
    pub accessible: bool,
    pub media_present: bool,
}

/// 光盘状态。
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DiscInfo {
    pub present: bool,
    /// blank | appendable | closed | no-media | unknown
    pub state: String,
    /// CD-R / CD-RW / DVD+R / DVD-RAM / BD-RE ...
    pub media_type: String,
    /// cd | dvd | bd | unknown
    pub family: String,
    pub rewritable: bool,
    pub capacity_bytes: u64,
    pub used_bytes: u64,
    pub label: String,
    pub sessions: u32,
    pub write_protected: bool,
    pub message: String,
    /// 盘上原有文件系统（如 ISO9660+Joliet、UDF）
    pub fs: String,
    /// 光盘根目录已有内容（目录以 / 结尾）；空白盘为空。
    pub files: Vec<String>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BurnJob {
    pub device_id: String,
    #[allow(dead_code)]
    pub device_path: String,
    pub paths: Vec<String>,
    /// 续刻时要从新会话目录里去掉的原有文件/目录名。
    #[serde(default)]
    pub hide: Vec<String>,
    /// 按日期归档的文件夹基础名（不含编号）；None 表示直接放在光盘根目录。
    /// 实际写入前会再按盘上最新内容确认两位编号（如 122301、122302）。
    #[serde(default)]
    pub archive_folder: Option<String>,
    #[serde(default)]
    pub append: bool,
    #[serde(default)]
    pub close_disc: bool,
    #[serde(default)]
    pub label: String,
    #[serde(default = "yes")]
    pub iso9660: bool,
    #[serde(default = "yes")]
    pub joliet: bool,
    #[serde(default = "yes")]
    pub udf: bool,
    #[serde(default)]
    pub speed: u32,
    #[serde(default)]
    pub eject: bool,
}

fn yes() -> bool {
    true
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BurnEvent {
    /// preparing | erasing | writing | finishing | done | error | cancelled
    pub phase: String,
    pub percent: Option<f64>,
    pub message: String,
    /// info | warn | error | success
    pub level: String,
    pub log_line: Option<String>,
}

impl BurnEvent {
    pub fn phase(phase: &str, percent: Option<f64>, message: &str, level: &str) -> Self {
        Self {
            phase: phase.into(),
            percent,
            message: message.into(),
            level: level.into(),
            log_line: None,
        }
    }

    pub fn log(line: &str, level: &str) -> Self {
        Self {
            phase: "log".into(),
            percent: None,
            message: String::new(),
            level: level.into(),
            log_line: Some(line.into()),
        }
    }
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PrivilegeInfo {
    pub is_admin: bool,
    pub platform: String,
    pub detail: String,
    pub can_elevate: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PathInfo {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub exists: bool,
}
