//! 界面状态与行为：设备/光盘探测、文件列表、设置、刻录任务。
//!
//! 所有会阻塞的系统调用都放到工作线程里，结果经 channel 回到 [`FulyBurnApp::ui`]；
//! 线程只发消息和唤醒重绘，从不直接碰界面状态。旧 Tauri 前端里的每一条交互规则
//! 都在这里有一一对应的移植（续刻判断、容量、归档命名、封盘提示等）。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use fui::{Ui, Waker};
use fuly_burn_core::{BurnEvent, BurnJob, DeviceInfo, DiscInfo, PathInfo, PrivilegeInfo};
use serde::{Deserialize, Serialize};

use crate::archive::{
    ARCHIVE_FORMAT_PRESETS, ArchiveFolderChoice, ArchiveSettings, DEFAULT_ARCHIVE_FORMAT,
    format_archive_folder, unique_archive_folder, validate_archive_format,
};
use crate::format::format_bytes;
use crate::settings::{
    AppearancePreference, load_appearance_preference, load_archive_settings, load_burn_options,
    save_appearance_preference, save_archive_settings, save_burn_options,
};

/// 日志最多保留的行数（与旧前端一致）。
pub(crate) const MAX_LOG_LINES: usize = 700;
/// 弹窗停留时长。
const TOAST_DURATION: Duration = Duration::from_millis(4200);

/// 工作线程发回界面的消息。
enum Msg {
    Devices(Result<Vec<DeviceInfo>, String>),
    Disc {
        result: Result<DiscInfo, String>,
        /// 这次探测是设备刷新流程的一部分（完成后清掉 `busy`）。
        refresh: bool,
    },
    Privileges(PrivilegeInfo),
    Eject(Result<(), String>),
    Grant(Result<String, String>),
    Burn(BurnEvent),
}

/// 当前打开的弹窗。同一时间只有一个。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Dialog {
    #[default]
    None,
    Setup,
    Progress,
    Settings,
    About,
}

/// 提示条的语气。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToastLevel {
    Success,
    Warn,
    Error,
}

/// 刻录设置弹窗里的可编辑选项，也是提交给核心层的参数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct BurnOptions {
    pub(crate) append: bool,
    pub(crate) close_disc: bool,
    pub(crate) label: String,
    pub(crate) iso9660: bool,
    pub(crate) joliet: bool,
    pub(crate) udf: bool,
    pub(crate) speed: u32,
    pub(crate) eject: bool,
    /// 续刻时不把盘上原有内容带进新会话。
    pub(crate) hide_existing: bool,
}

impl Default for BurnOptions {
    fn default() -> Self {
        Self {
            append: true,
            close_disc: false,
            label: "FULY_DISC".into(),
            iso9660: true,
            joliet: true,
            udf: true,
            speed: 0,
            eject: true,
            hide_existing: false,
        }
    }
}

/// 可选的写入速度（值与 `BurnJob::speed` 相同，0 表示自动）。
pub(crate) const SPEED_OPTIONS: [(u32, &str); 6] = [
    (0, "自动"),
    (4, "4x"),
    (8, "8x"),
    (16, "16x"),
    (24, "24x"),
    (32, "32x"),
];

/// fuly刻录的主界面状态。
pub struct FulyBurnApp {
    // 后台任务通道。
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    waker: Option<Waker>,
    /// 打开窗口后是否自动开始初始扫描（无窗口测试会关掉）。
    auto_start: bool,
    started: bool,
    cancel: Arc<AtomicBool>,
    // 设备与内容。
    pub(crate) devices: Vec<DeviceInfo>,
    pub(crate) selected_id: String,
    pub(crate) disc: Option<DiscInfo>,
    pub(crate) disc_loading: bool,
    pub(crate) busy: bool,
    /// 最近一次扫描刻录机失败的原因；成功扫描后清空。
    pub(crate) device_error: Option<String>,
    pub(crate) files: Vec<PathInfo>,
    pub(crate) privileges: Option<PrivilegeInfo>,
    pub(crate) archive: ArchiveSettings,
    pub(crate) settings_draft: ArchiveSettings,
    /// 已保存并正在使用的界面主题偏好。
    pub(crate) appearance: AppearancePreference,
    /// 设置弹窗里尚未保存的界面主题草稿。
    pub(crate) appearance_draft: AppearancePreference,
    // 刻录进度。
    pub(crate) burning: bool,
    pub(crate) phase: String,
    pub(crate) percent: Option<f64>,
    pub(crate) logs: Vec<String>,
    pub(crate) result_text: String,
    // 本次刻录选项；下次启动会恢复上次开始刻录时使用的选项。
    pub(crate) options: BurnOptions,
    pub(crate) dialog: Dialog,
    pending_toasts: Vec<(String, ToastLevel)>,
}

impl Default for FulyBurnApp {
    fn default() -> Self {
        Self::new()
    }
}

impl FulyBurnApp {
    /// 创建一个真实窗口用的应用状态；首帧会并行加载权限并扫描刻录机。
    #[must_use]
    pub fn new() -> Self {
        Self::build(true)
    }

    /// 无窗口测试用：不自动发起任何后台任务，也不读写用户配置。
    #[cfg(test)]
    pub(crate) fn headless() -> Self {
        let mut app = Self::build(false);
        app.archive = ArchiveSettings::default();
        app.settings_draft = app.archive.clone();
        app.appearance = AppearancePreference::default();
        app.appearance_draft = app.appearance;
        app.options = BurnOptions::default();
        app
    }

    fn build(auto_start: bool) -> Self {
        let (tx, rx) = channel();
        let archive = load_archive_settings();
        let appearance = if auto_start {
            load_appearance_preference()
        } else {
            AppearancePreference::default()
        };
        Self {
            tx,
            rx,
            waker: None,
            auto_start,
            started: false,
            cancel: Arc::new(AtomicBool::new(false)),
            devices: Vec::new(),
            selected_id: String::new(),
            disc: None,
            disc_loading: false,
            busy: false,
            device_error: None,
            files: Vec::new(),
            privileges: None,
            settings_draft: archive.clone(),
            archive,
            appearance,
            appearance_draft: appearance,
            burning: false,
            phase: String::new(),
            percent: None,
            logs: Vec::new(),
            result_text: String::new(),
            options: if auto_start {
                load_burn_options()
            } else {
                BurnOptions::default()
            },
            dialog: Dialog::None,
            pending_toasts: Vec::new(),
        }
    }

    // ---------------------------------------------------------------- 派生状态

    pub(crate) fn selected_device(&self) -> Option<&DeviceInfo> {
        self.devices.iter().find(|d| d.id == self.selected_id)
    }

    pub(crate) fn total_bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    pub(crate) fn disc_files(&self) -> &[String] {
        self.disc
            .as_ref()
            .map_or(&[][..], |disc| disc.files.as_slice())
    }

    /// 日期格式校验结果；关闭归档或格式合法时为空。
    pub(crate) fn archive_error(&self) -> String {
        if !self.archive.enabled {
            return String::new();
        }
        validate_archive_format(&self.archive.format).unwrap_or_default()
    }

    /// 按日期格式直接生成的基础名（不含两位编号）。
    pub(crate) fn archive_base(&self) -> String {
        if self.archive.enabled && self.archive_error().is_empty() {
            format_archive_folder(&self.archive.format, fui::Date::today())
        } else {
            String::new()
        }
    }

    /// 续刻且盘上原有内容会保留时，原有顶层名字才算占用。
    pub(crate) fn archive_existing(&self) -> &[String] {
        match &self.disc {
            Some(disc) if self.options.append && disc.present && disc.state != "blank" => {
                &disc.files
            }
            _ => &[],
        }
    }

    pub(crate) fn archive_choice(&self) -> Option<ArchiveFolderChoice> {
        let base = self.archive_base();
        if base.is_empty() {
            None
        } else {
            Some(unique_archive_folder(&base, self.archive_existing()))
        }
    }

    pub(crate) fn archive_folder(&self) -> String {
        self.archive_choice().map_or_else(String::new, |c| c.name)
    }

    /// 续刻时盘上已用容量（空白盘不计，避免探测残留误导）。
    pub(crate) fn used_on_disc(&self) -> u64 {
        match &self.disc {
            Some(disc) if self.options.append && disc.present && disc.state != "blank" => {
                disc.used_bytes
            }
            _ => 0,
        }
    }

    pub(crate) fn over_capacity(&self) -> bool {
        match &self.disc {
            Some(disc) if disc.capacity_bytes > 0 => {
                self.projected_disc_bytes() > disc.capacity_bytes
            }
            _ => false,
        }
    }

    /// 刻录完成后的占用估算：盘上保留的原有内容 + 本次待刻录内容。
    pub(crate) fn projected_disc_bytes(&self) -> u64 {
        self.used_on_disc().saturating_add(self.total_bytes())
    }

    /// 在不续刻的前提下盘上已有数据 —— 必须先擦除才能刻。
    pub(crate) fn need_erase(&self) -> bool {
        self.disc
            .as_ref()
            .is_some_and(|d| d.present && d.state != "blank" && !self.options.append)
    }

    pub(crate) fn can_erase(&self) -> bool {
        self.need_erase() && self.disc.as_ref().is_some_and(|d| d.rewritable)
    }

    /// 盘上是 UDF 等非 ISO9660 数据时返回该文件系统名。
    ///
    /// Linux 与 macOS 的 `growisofs -M` 只能续在 ISO9660 会话后面；Windows 走 IMAPI，可以续写 UDF。
    pub(crate) fn foreign_session_fs(&self) -> String {
        if cfg!(windows) {
            return String::new();
        }
        let Some(current) = &self.disc else {
            return String::new();
        };
        if !current.present || current.state == "blank" || current.family == "cd" {
            return String::new();
        }
        let fs = current.fs.to_uppercase();
        // Joliet 是 ISO9660 的扩展，growisofs -M 同样可以续写。
        if fs.is_empty() || fs == "未知" || fs.contains("ISO9660") || fs.contains("JOLIET") {
            return String::new();
        }
        current.fs.clone()
    }

    /// Linux 与 macOS 上 `growisofs -M` 只能续在真正的 ISO9660 会话后面（Joliet 是它的扩展）。
    /// 文件系统没读出来时也不能当成“可以试试”，否则会一路走到 `-M` 再以退出码 255
    /// 失败。Windows 走 IMAPI，不依赖这个判断；空白盘与 CD 保持原有流程。
    pub(crate) fn session_is_iso(&self) -> bool {
        if cfg!(windows) {
            return true;
        }
        let Some(current) = &self.disc else {
            return true;
        };
        if !current.present || current.state == "blank" || current.family == "cd" {
            return true;
        }
        let fs = current.fs.to_uppercase();
        fs.contains("ISO9660") || fs.contains("JOLIET")
    }

    /// 不能开始刻录的原因；空串表示可以刻。文案与旧前端一致。
    pub(crate) fn burn_block_reason(&self) -> String {
        if self.burning {
            return "刻录中".into();
        }
        if self.selected_device().is_none() {
            return "未选择刻录机".into();
        }
        let Some(current) = &self.disc else {
            return "无光盘".into();
        };
        if !current.present {
            return "无光盘".into();
        }
        if current.write_protected {
            return "盘已写保护".into();
        }
        if self.files.is_empty() {
            return "未添加内容".into();
        }
        let archive_error = self.archive_error();
        if !archive_error.is_empty() {
            return archive_error;
        }
        if self.over_capacity() {
            return "超出容量".into();
        }
        let foreign = self.foreign_session_fs();
        let iso_session = self.session_is_iso();
        if self.need_erase() {
            if self.can_erase() {
                return String::new();
            }
            // 一次性盘（可续刻但不可擦写）不能擦除，真正的出路只有勾选续刻。
            if !foreign.is_empty() {
                return format!("盘上是 {foreign} 格式，不能追加；一次性盘也无法擦除，请换空白盘");
            }
            if current.state == "closed" {
                return "盘已封死".into();
            }
            // 可续刻的一次性盘可在设置里勾选续刻解决，不能把入口锁死。
            if current.state == "appendable" {
                if !iso_session {
                    return "盘上的文件系统没认出来，不能确认能续刻，请换一张空白盘".into();
                }
                return String::new();
            }
            return "盘不可擦写".into();
        }
        if self.options.append {
            if !foreign.is_empty() {
                return if current.rewritable {
                    format!("盘上是 {foreign} 格式，不能续刻；取消“续刻”可擦除后重刻")
                } else {
                    format!("盘上是 {foreign} 格式，不能续刻，请换一张空白盘")
                };
            }
            if current.state == "closed" {
                return "盘已封死".into();
            }
            if current.state == "unknown" {
                return "状态不明".into();
            }
            if !iso_session {
                return "盘上的文件系统没认出来，不能确认能续刻".into();
            }
        }
        String::new()
    }

    pub(crate) fn can_burn(&self) -> bool {
        self.burn_block_reason().is_empty()
    }

    pub(crate) fn phase_text(&self) -> &'static str {
        match self.phase.as_str() {
            "preparing" => "准备",
            "erasing" => "擦盘",
            "writing" => "写入",
            "finishing" => "收尾",
            "done" => "完成",
            "error" => "失败",
            "cancelled" => "已取消",
            _ => {
                if self.burning {
                    "处理中"
                } else {
                    "待机"
                }
            }
        }
    }

    pub(crate) fn progress_title(&self) -> &'static str {
        if self.burning {
            return "刻录中";
        }
        match self.phase.as_str() {
            "done" => "刻录完成",
            "error" => "刻录失败",
            "cancelled" => "已取消",
            _ => "刻录",
        }
    }

    /// 操作栏左侧的容量说明。
    pub(crate) fn capacity_text(&self) -> String {
        format!(
            "{} 项 · {}",
            self.files.len(),
            format_bytes(self.total_bytes())
        )
    }

    /// 与盘上原有顶层名字同名的新增文件（不区分大小写）；开启归档时没有冲突。
    pub(crate) fn conflicts(&self) -> Vec<String> {
        if !self.archive_folder().is_empty() {
            return Vec::new();
        }
        let disc_files = self.disc_files();
        if disc_files.is_empty() {
            return Vec::new();
        }
        let existing: Vec<String> = disc_files
            .iter()
            .map(|name| name.trim_end_matches('/').to_lowercase())
            .collect();
        self.files
            .iter()
            .map(|file| file.name.clone())
            .filter(|name| existing.contains(&name.to_lowercase()))
            .collect()
    }

    pub(crate) fn need_grant(&self) -> bool {
        self.privileges.as_ref().is_some_and(|p| {
            !p.is_admin
                && p.platform != "windows"
                && self
                    .selected_device()
                    .is_some_and(|device| !device.accessible)
        })
    }

    // ---------------------------------------------------------------- 提示与事件

    pub(crate) fn show_toast(&mut self, text: impl Into<String>, level: ToastLevel) {
        self.pending_toasts.push((text.into(), level));
    }

    /// 在 `ui()` 末尾把本帧产生的提示交给 FUI 的 toast 队列（自带计时与显示）。
    pub(crate) fn flush_toasts(&mut self, ui: &mut Ui<'_>) {
        for (text, level) in self.pending_toasts.drain(..) {
            let toast = ui.toast(text).duration(TOAST_DURATION);
            match level {
                ToastLevel::Success => toast.success(),
                ToastLevel::Warn => toast.warning(),
                ToastLevel::Error => toast.danger(),
            };
        }
    }

    fn deliver(msg: Msg, tx: &Sender<Msg>, waker: Option<&Waker>) {
        if tx.send(msg).is_ok()
            && let Some(waker) = waker
        {
            waker.wake();
        }
    }

    fn spawn_with_waker(&self, job: impl FnOnce() -> Msg + Send + 'static) {
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let msg = job();
            Self::deliver(msg, &tx, waker.as_ref());
        });
    }

    /// 首帧安装 waker，并按需开始启动扫描。
    pub(crate) fn ensure_started(&mut self, ui: &mut Ui<'_>) {
        if self.waker.is_none() {
            self.waker = Some(ui.waker());
        }
        if self.started || !self.auto_start {
            return;
        }
        self.started = true;
        self.load_privileges();
        self.refresh_devices();
    }

    /// 从工作线程取走所有已完成的消息并应用。每帧在绘制前调用一次。
    pub(crate) fn pump(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            self.handle_msg(msg);
        }
    }

    fn handle_msg(&mut self, msg: Msg) {
        match msg {
            Msg::Devices(Ok(list)) => {
                self.device_error = None;
                self.devices = list;
                if !self.devices.iter().any(|d| d.id == self.selected_id) {
                    self.selected_id = self
                        .devices
                        .first()
                        .map(|d| d.id.clone())
                        .unwrap_or_default();
                }
                if self.selected_device().is_some() {
                    self.probe_selected_disc(true);
                } else {
                    self.disc = None;
                    self.busy = false;
                }
            }
            Msg::Devices(Err(error)) => {
                self.busy = false;
                self.devices.clear();
                self.selected_id.clear();
                self.disc = None;
                self.disc_loading = false;
                self.device_error = Some(error.clone());
                self.show_toast(error, ToastLevel::Error);
            }
            Msg::Disc { result, refresh } => {
                self.disc_loading = false;
                if refresh {
                    self.busy = false;
                }
                match result {
                    Ok(info) => self.apply_disc_info(info),
                    Err(error) => {
                        self.disc = None;
                        self.show_toast(error, ToastLevel::Error);
                    }
                }
            }
            Msg::Privileges(info) => self.privileges = Some(info),
            Msg::Eject(Ok(())) => {
                self.show_toast("光盘已弹出", ToastLevel::Success);
                self.refresh_disc();
            }
            Msg::Eject(Err(error)) => self.show_toast(error, ToastLevel::Error),
            Msg::Grant(Ok(message)) => {
                self.show_toast(message, ToastLevel::Success);
                self.refresh_devices();
            }
            Msg::Grant(Err(error)) => self.show_toast(error, ToastLevel::Error),
            Msg::Burn(event) => self.handle_burn_event(event),
        }
    }

    /// 探测到光盘后同步续刻选项：外来文件系统或没认出文件系统的盘不能追加，
    /// 取消续刻，让界面按“擦除后重刻”或“请换空白盘”给出下一步；
    /// 一次性可续刻盘无法擦除、只能续刻，会话可续写时默认勾选，否则设置入口会被锁死。
    pub(crate) fn apply_disc_info(&mut self, info: DiscInfo) {
        self.disc = Some(info);
        if !self.session_is_iso() {
            self.options.append = false;
        }
        let auto_append = self.disc.as_ref().is_some_and(|d| {
            d.present && d.state == "appendable" && !d.rewritable && self.session_is_iso()
        });
        if auto_append {
            self.options.append = true;
        }
    }

    pub(crate) fn handle_burn_event(&mut self, event: BurnEvent) {
        if let Some(line) = &event.log_line {
            self.logs.push(line.clone());
            if self.logs.len() > MAX_LOG_LINES {
                let excess = self.logs.len() - MAX_LOG_LINES;
                self.logs.drain(0..excess);
            }
        }
        if let Some(percent) = event.percent {
            self.percent = Some(percent);
        }
        match event.phase.as_str() {
            "log" => {}
            "done" => {
                self.burning = false;
                self.phase = "done".into();
                self.percent = Some(100.0);
                self.result_text = if event.message.is_empty() {
                    "刻录完成".into()
                } else {
                    event.message
                };
                let text = self.result_text.clone();
                self.show_toast(text, ToastLevel::Success);
                self.refresh_disc();
            }
            "error" => {
                self.burning = false;
                self.phase = "error".into();
                self.result_text = if event.message.is_empty() {
                    "刻录失败".into()
                } else {
                    event.message
                };
                let text = self.result_text.clone();
                self.show_toast(text, ToastLevel::Error);
            }
            "cancelled" => {
                self.burning = false;
                self.phase = "cancelled".into();
                self.result_text = "已取消".into();
                self.show_toast("已取消", ToastLevel::Warn);
            }
            other => self.phase = other.to_string(),
        }
    }

    // ---------------------------------------------------------------- 动作

    fn load_privileges(&mut self) {
        self.spawn_with_waker(|| Msg::Privileges(fuly_burn_core::privilege_info()));
    }

    /// 重新扫描刻录机；忙或刻录中时忽略。
    pub(crate) fn refresh_devices(&mut self) {
        if self.busy || self.burning {
            return;
        }
        self.device_error = None;
        self.busy = true;
        self.spawn_with_waker(|| Msg::Devices(fuly_burn_core::list_devices()));
    }

    /// 切换选中的刻录机并读取新盘。
    pub(crate) fn select_device(&mut self, id: &str) {
        if self.burning {
            return;
        }
        self.selected_id = id.to_string();
        self.refresh_disc();
    }

    /// 读取当前选中刻录机里的光盘。
    pub(crate) fn refresh_disc(&mut self) {
        self.probe_selected_disc(false);
    }

    fn probe_selected_disc(&mut self, refresh: bool) {
        let Some(device) = self.selected_device() else {
            self.disc = None;
            return;
        };
        let (id, path) = (device.id.clone(), device.path.clone());
        self.disc_loading = true;
        self.spawn_with_waker(move || Msg::Disc {
            result: fuly_burn_core::probe_disc(&id, &path),
            refresh,
        });
    }

    /// 弹出当前刻录机的光盘。
    pub(crate) fn eject_disc(&mut self) {
        let Some(device) = self.selected_device() else {
            return;
        };
        let (id, path) = (device.id.clone(), device.path.clone());
        self.spawn_with_waker(move || Msg::Eject(fuly_burn_core::eject(&id, &path)));
    }

    /// 申请设备访问权限并重新扫描。
    pub(crate) fn grant_permission(&mut self) {
        let Some(device) = self.selected_device() else {
            return;
        };
        let path = device.path.clone();
        self.spawn_with_waker(move || Msg::Grant(fuly_burn_core::grant_access(&path)));
    }

    /// 把拖入的路径加入列表：去重、过滤不存在的、提示读取失败项数。
    pub(crate) fn add_paths(&mut self, paths: &[String]) {
        let mut unique: Vec<String> = Vec::new();
        for path in paths {
            if !path.is_empty() && !unique.contains(path) {
                unique.push(path.clone());
            }
        }
        let fresh: Vec<String> = unique
            .into_iter()
            .filter(|path| !self.files.iter().any(|file| &file.path == path))
            .collect();
        if fresh.is_empty() {
            return;
        }
        let infos = fuly_burn_core::inspect_paths(&fresh);
        let (valid, missing): (Vec<PathInfo>, Vec<PathInfo>) =
            infos.into_iter().partition(|info| info.exists);
        self.files.extend(valid);
        if !missing.is_empty() {
            self.show_toast(format!("{} 项无法读取", missing.len()), ToastLevel::Warn);
        }
    }

    pub(crate) fn remove_file(&mut self, index: usize) {
        if index < self.files.len() {
            self.files.remove(index);
        }
    }

    pub(crate) fn clear_files(&mut self) {
        self.files.clear();
    }

    /// 打开刻录设置弹窗（仅当可以开始刻录时）。
    pub(crate) fn open_setup(&mut self) {
        if self.can_burn() {
            self.dialog = Dialog::Setup;
        }
    }

    /// 打开归档设置弹窗并重置草稿；刻录中不可打开。
    pub(crate) fn open_settings(&mut self) {
        if self.burning {
            return;
        }
        self.settings_draft = self.archive.clone();
        self.appearance_draft = self.appearance;
        self.dialog = Dialog::Settings;
    }

    /// 关闭除进度窗之外的所有弹窗。
    pub(crate) fn close_dialog(&mut self) {
        if self.dialog != Dialog::Progress {
            self.dialog = Dialog::None;
        }
    }

    /// 进度窗的“关闭”按钮：刻录中无效。
    pub(crate) fn close_progress(&mut self) {
        if !self.burning {
            self.dialog = Dialog::None;
        }
    }

    /// 保存归档设置并写盘（写盘失败仍让本次会话生效）。
    pub(crate) fn save_archive_prefs(&mut self, settings: ArchiveSettings) {
        self.archive = settings;
        if self.auto_start {
            let _ = save_archive_settings(&self.archive);
        }
    }

    /// 应用界面主题偏好并写盘（无窗口测试不读写真实用户配置）。
    pub(crate) fn save_appearance_pref(&mut self, preference: AppearancePreference) {
        self.appearance = preference;
        if self.auto_start {
            let _ = save_appearance_preference(self.appearance);
        }
    }

    /// 记住最近一次使用的刻录选项；无窗口测试不读写真实用户配置。
    pub(crate) fn persist_burn_options(&self) {
        if self.auto_start {
            let _ = save_burn_options(&self.options);
        }
    }

    /// 在设置弹窗里点“保存”：先校验，模板不合法时退回默认格式。
    pub(crate) fn save_settings_draft(&mut self) {
        if self.settings_draft.enabled
            && validate_archive_format(&self.settings_draft.format).is_some()
        {
            return;
        }
        let cleaned = self.settings_draft.format.trim().to_string();
        let format = if validate_archive_format(&cleaned).is_some() {
            DEFAULT_ARCHIVE_FORMAT.to_string()
        } else {
            cleaned
        };
        let settings = ArchiveSettings {
            enabled: self.settings_draft.enabled,
            format,
        };
        self.save_archive_prefs(settings);
        self.save_appearance_pref(self.appearance_draft);
        self.dialog = Dialog::None;
    }

    /// 设置弹窗恢复默认草稿。
    pub(crate) fn reset_settings_draft(&mut self) {
        self.settings_draft = ArchiveSettings::default();
        self.appearance_draft = AppearancePreference::default();
    }

    /// 应用一个预设格式到草稿。
    pub(crate) fn apply_preset(&mut self, preset: &str) {
        if ARCHIVE_FORMAT_PRESETS.contains(&preset) {
            self.settings_draft.format = preset.to_string();
        }
    }

    /// 设置弹窗里的草稿校验结果（空串表示无错误）。
    pub(crate) fn draft_error(&self) -> String {
        if !self.settings_draft.enabled {
            return String::new();
        }
        validate_archive_format(&self.settings_draft.format).unwrap_or_default()
    }

    /// 设置弹窗里的预览：(基础名, 结果)。
    pub(crate) fn draft_preview(&self) -> Option<(String, ArchiveFolderChoice)> {
        if !self.settings_draft.enabled || !self.draft_error().is_empty() {
            return None;
        }
        let base = format_archive_folder(self.settings_draft.format.trim(), fui::Date::today());
        let choice = unique_archive_folder(&base, self.archive_existing());
        Some((base, choice))
    }

    /// 开始刻录：校验、组装任务并交给后台线程。立刻切到进度弹窗。
    pub(crate) fn do_burn(&mut self) {
        self.dialog = Dialog::None;
        let Some(device) = self.selected_device().cloned() else {
            return;
        };
        if self.burning {
            self.show_toast("已经在刻了，等它完成或先取消", ToastLevel::Error);
            return;
        }
        let base = self.archive_base();
        let hide = if self.options.append && self.options.hide_existing {
            self.disc_files()
                .iter()
                .map(|name| name.trim_end_matches('/').to_string())
                .collect()
        } else {
            Vec::new()
        };
        let job = BurnJob {
            device_id: device.id.clone(),
            device_path: device.path.clone(),
            paths: self.files.iter().map(|file| file.path.clone()).collect(),
            hide,
            // 只传日期基础名；后端在真正写入前按最新盘面内容再确认/顺延序号。
            archive_folder: if base.is_empty() { None } else { Some(base) },
            append: self.options.append,
            close_disc: self.options.close_disc,
            label: self.options.label.clone(),
            iso9660: self.options.iso9660,
            joliet: self.options.joliet,
            udf: self.options.udf,
            speed: self.options.speed,
            eject: self.options.eject,
        };
        self.logs.clear();
        self.percent = Some(0.0);
        self.result_text.clear();
        self.phase = "preparing".into();
        self.burning = true;
        self.dialog = Dialog::Progress;
        self.cancel.store(false, Ordering::SeqCst);
        self.persist_burn_options();
        let cancel = Arc::clone(&self.cancel);
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        thread::spawn(move || {
            let report = |event: BurnEvent| {
                Self::deliver(Msg::Burn(event), &tx, waker.as_ref());
            };
            let result = fuly_burn_core::burn(&report, &job, &cancel);
            // 与旧 main.rs 的 emit_final 相同的终态文案。
            let terminal = match result {
                Ok(()) => {
                    BurnEvent::phase("done", Some(100.0), "刻录完成，可以取出光盘了", "success")
                }
                Err(error) if error == "已取消" => {
                    BurnEvent::phase("cancelled", None, "刻录已取消", "warn")
                }
                Err(error) => BurnEvent::phase("error", None, &error, "error"),
            };
            Self::deliver(Msg::Burn(terminal), &tx, waker.as_ref());
        });
    }

    /// 请求取消刻录（真正的取消由后台线程检查标志位）。
    pub(crate) fn cancel_burning(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
        self.show_toast("取消中…", ToastLevel::Warn);
    }
}
