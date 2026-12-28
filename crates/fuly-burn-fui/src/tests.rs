//! 无窗口交互测试：用 `fui-test` 的 Harness 按可访问名驱动真实控件树。
//!
//! 所有用例都不启动真实设备/刻录任务：状态直接放在 `FulyBurnApp` 的字段上，
//! 不读写用户配置，也不调用可能产生硬件副作用的动作（刷新/弹出/授权/开始刻录）。

use std::path::PathBuf;
use std::time::Duration;

use fui::accesskit::Toggled;
use fui_test::{Harness, Role, Setup};
use fuly_burn_core::{BurnEvent, DeviceInfo, DiscInfo, PathInfo};

use crate::app::{Dialog, FulyBurnApp};
use crate::archive::ArchiveSettings;
use crate::settings::AppearancePreference;

const WIDTH: f32 = 980.0;
const HEIGHT: f32 = 760.0;

fn harness(app: FulyBurnApp) -> Harness<FulyBurnApp> {
    Harness::with(Setup::new().size(WIDTH, HEIGHT), app)
}

/// 把应用的浅/暗主题交给 FUI 外观解析；测试里关掉主题过渡以逐帧断言。
fn enable_theme_following(h: &mut Harness<FulyBurnApp>) {
    let mut light = crate::theme::light();
    let mut dark = crate::theme::dark();
    light.motion = 0.0;
    dark.motion = 0.0;
    h.ctx.set_themes(light, dark);
    h.frame();
}

/// 同名可访问节点允许存在多个（如徽章与信息卡的值），这里断言“至少一个”。
fn has_label(h: &Harness<FulyBurnApp>, name: &str) -> bool {
    h.all(Role::Label)
        .iter()
        .any(|element| element.name() == Some(name))
}

fn device(id: &str, name: &str) -> DeviceInfo {
    DeviceInfo {
        id: id.to_string(),
        path: "E:\\".to_string(),
        name: name.to_string(),
        vendor: "Pioneer".to_string(),
        model: "BD-RW".to_string(),
        drive_letter: Some("E:".to_string()),
        accessible: true,
        media_present: true,
    }
}

fn dvd(state: &str) -> DiscInfo {
    DiscInfo {
        present: true,
        state: state.to_string(),
        media_type: "DVD-RW".to_string(),
        family: "dvd".to_string(),
        rewritable: true,
        capacity_bytes: 4_700_000_000,
        used_bytes: 1_048_576,
        label: "TEST_DISC".to_string(),
        sessions: 2,
        write_protected: false,
        message: String::new(),
        fs: "ISO9660+Joliet".to_string(),
        files: Vec::new(),
    }
}

fn file(name: &str, size: u64) -> PathInfo {
    PathInfo {
        path: format!("C:\\数据\\{name}"),
        name: name.to_string(),
        is_dir: false,
        size,
        exists: true,
    }
}

fn app_with(devices: Vec<DeviceInfo>, disc: Option<DiscInfo>) -> FulyBurnApp {
    let mut app = FulyBurnApp::headless();
    app.devices = devices;
    app.selected_id = app
        .devices
        .first()
        .map(|d| d.id.clone())
        .unwrap_or_default();
    app.disc = disc;
    app
}

#[test]
fn empty_start_shows_guidance_and_no_device() {
    let h = harness(FulyBurnApp::headless());
    assert!(h.find(Role::Label, "未发现刻录机").is_some());
    assert!(h.find(Role::Label, "拖入文件或文件夹").is_some());
    assert!(
        h.find(Role::Label, "把文件或文件夹拖进窗口即可添加")
            .is_some()
    );
    assert!(h.find(Role::Label, "未选择刻录机").is_some());
    assert!(h.get(Role::Button, "开始刻录").node.is_disabled());
    assert!(h.find(Role::Button, "刷新").is_some());
    assert!(h.find(Role::Button, "设置").is_some());
    assert!(h.find(Role::Button, "关于").is_some());
    assert_eq!(h.app.dialog, Dialog::None);
}

#[test]
fn device_scan_failure_shows_reason_instead_of_empty_state() {
    let mut app = FulyBurnApp::headless();
    app.device_error = Some("拒绝访问".to_string());
    let h = harness(app);
    assert!(h.find(Role::Label, "无法检测刻录机").is_some());
    assert!(h.find(Role::Label, "拒绝访问").is_some());
    assert!(h.find(Role::Label, "未发现刻录机").is_none());
}

#[test]
fn device_disc_and_files_are_rendered() {
    let mut app = app_with(
        vec![device("dev-1", "Pioneer BD-RW")],
        Some(dvd("appendable")),
    );
    app.disc.as_mut().expect("disc").files = vec!["OLD.TXT".to_string(), "DIR/".to_string()];
    app.files = vec![
        file("报告.pdf", 2048),
        PathInfo {
            name: "照片".to_string(),
            path: "C:\\数据\\照片\\".to_string(),
            is_dir: true,
            size: 0,
            exists: true,
        },
    ];

    let folder = app.archive_folder();
    let base = app.archive_base();
    let used = app.capacity_text();
    assert_eq!(used, "2 项 · 2.0 KB");
    assert_eq!(folder, format!("{base}01"));

    let h = harness(app);
    assert!(h.find(Role::Label, "Pioneer BD-RW").is_some());
    // 状态/卷标同时出现在徽章与信息卡里，因此按名称取“至少有一个”。
    assert!(has_label(&h, "可续刻"));
    assert!(h.find(Role::Label, "DVD-RW").is_some());
    assert!(has_label(&h, "TEST_DISC"));
    assert!(h.find(Role::Label, "报告.pdf").is_some());
    assert!(h.find(Role::Label, "文件夹").is_some());
    assert!(h.find(Role::Label, "OLD.TXT").is_some());
    assert!(h.find(Role::Label, "DIR").is_some());
    assert!(has_label(&h, &used));
    assert!(h.find(Role::Label, "刻录后预计占 1%").is_some());
    assert!(h.find(Role::Label, "支持续刻、封盘与擦除").is_some());
    assert!(h.find(Role::Label, &format!("{folder}/")).is_none());
    assert!(h.find(Role::Label, "日期归档").is_none());
    assert!(h.find(Role::Button, "更改设置").is_none());
    assert_eq!(
        h.get(Role::CheckBox, "日期归档").node.toggled(),
        Some(Toggled::True)
    );
    assert_eq!(
        h.get(Role::CheckBox, "隐藏文件").node.toggled(),
        Some(Toggled::False)
    );
    assert!(h.find(Role::Button, "清空").is_some());
    assert!(!h.get(Role::Button, "开始刻录").node.is_disabled());
}

#[test]
fn main_panel_checkboxes_drive_archive_and_hide_options() {
    let mut app = app_with(
        vec![device("dev-1", "Pioneer BD-RW")],
        Some(dvd("appendable")),
    );
    app.disc.as_mut().expect("disc").files = vec!["OLD.TXT".to_string()];
    app.files = vec![file("new.txt", 10)];
    let mut h = harness(app);

    // 主界面就能开关日期归档；关闭后归档文件夹不再占用日期名。
    h.click(Role::CheckBox, "日期归档");
    assert!(!h.app.archive.enabled);
    assert!(h.app.archive_folder().is_empty());
    assert_eq!(
        h.get(Role::CheckBox, "日期归档").node.toggled(),
        Some(Toggled::False)
    );
    h.click(Role::CheckBox, "日期归档");
    assert!(h.app.archive.enabled);

    // “隐藏文件”对应原本的刻录选项，开启后原有内容仍展示，但标明不写入新会话。
    h.click(Role::CheckBox, "隐藏文件");
    assert!(h.app.options.hide_existing);
    assert_eq!(
        h.get(Role::CheckBox, "隐藏文件").node.toggled(),
        Some(Toggled::True)
    );
    assert!(h.find(Role::Label, "不写入新会话").is_some());

    // 进入刻录设置时，弹窗里的复选框与主界面复选框保持同一份状态。
    h.click(Role::Button, "开始刻录");
    assert_eq!(h.app.dialog, Dialog::Setup);
    assert_eq!(
        h.get(Role::CheckBox, "隐藏原有内容").node.toggled(),
        Some(Toggled::True)
    );
    h.click(Role::CheckBox, "隐藏原有内容");
    assert!(!h.app.options.hide_existing);
    h.click(Role::Button, "取消");
    h.frame();
    assert_eq!(
        h.get(Role::CheckBox, "隐藏文件").node.toggled(),
        Some(Toggled::False)
    );

    // 刻录期间两个复选框都不能改动。
    h.app.burning = true;
    h.frame();
    assert!(h.get(Role::CheckBox, "日期归档").node.is_disabled());
    assert!(h.get(Role::CheckBox, "隐藏文件").node.is_disabled());
}

#[test]
fn start_burn_opens_setup_and_toggles_options() {
    let mut app = app_with(
        vec![device("dev-1", "Pioneer BD-RW")],
        Some(dvd("appendable")),
    );
    app.disc.as_mut().expect("disc").files = vec!["OLD.TXT".to_string()];
    app.files = vec![file("new.txt", 10)];
    let folder = app.archive_folder();

    let mut h = harness(app);
    h.click(Role::Button, "开始刻录");
    assert_eq!(h.app.dialog, Dialog::Setup);

    assert!(h.find(Role::Dialog, "刻录设置").is_some());
    assert!(h.find(Role::Label, "Pioneer BD-RW（E:\\）").is_some());
    assert!(h.find(Role::Label, "DVD-RW · 可续刻").is_some());
    assert!(
        h.find(Role::Label, &format!("归档文件夹 {folder}/"))
            .is_some()
    );

    let append = h.get(Role::CheckBox, "续刻");
    assert_eq!(append.node.toggled(), Some(Toggled::True));
    assert!(!h.get(Role::CheckBox, "刻完封盘").node.is_disabled());
    assert_eq!(
        h.get(Role::CheckBox, "隐藏原有内容").node.toggled(),
        Some(Toggled::False)
    );
    assert_eq!(
        h.get(Role::TextInput, "卷标").node.value(),
        Some("FULY_DISC")
    );

    // “隐藏原有内容”是持久化的刻录选项，不再逐个标记原有条目。
    h.click(Role::CheckBox, "隐藏原有内容");
    assert!(h.app.options.hide_existing);
    assert!(h.find(Role::Label, "1 项原有内容不再显示。").is_some());
    assert_eq!(
        h.get(Role::CheckBox, "隐藏原有内容").node.toggled(),
        Some(Toggled::True)
    );

    // 取消续刻：盘上已有数据且可擦写，应提示将擦除；封盘选项被禁用，隐藏选项消失。
    h.click(Role::CheckBox, "续刻");
    assert!(!h.app.options.append);
    assert!(h.find(Role::CheckBox, "隐藏原有内容").is_none());
    assert!(h.get(Role::CheckBox, "刻完封盘").node.is_disabled());
    assert!(
        h.find(Role::Label, "将先擦除整张盘，数据不保留。")
            .is_some()
    );
    assert!(!h.get(Role::Button, "开始").node.is_disabled());

    h.click(Role::Button, "取消");
    assert_eq!(h.app.dialog, Dialog::None);
    assert!(h.app.options.hide_existing);
}

#[test]
fn closed_disc_blocks_but_rewritable_disc_can_be_erased() {
    let mut app = app_with(vec![device("dev-1", "Pioneer BD-RW")], Some(dvd("closed")));
    app.files = vec![file("new.txt", 10)];
    assert_eq!(app.burn_block_reason(), "盘已封死");

    let mut h = harness(app);
    assert!(h.find(Role::Label, "盘已封死").is_some());
    assert!(h.get(Role::Button, "开始刻录").node.is_disabled());

    // 取消续刻后盘可擦写：可以打开设置，但“开始”在切换到擦除前仍受保护。
    h.app.options.append = false;
    h.frame();
    assert_eq!(h.app.burn_block_reason(), "");
    assert!(h.app.can_erase());
    assert!(h.find(Role::Label, "盘已封死").is_none());
    assert!(h.find(Role::Label, "支持续刻、封盘与擦除").is_some());
    assert!(!h.get(Role::Button, "开始刻录").node.is_disabled());

    // 进入设置后才会显示擦了会丢数据的提醒；可擦写盘允许直接开始（由核心先擦除）。
    h.click(Role::Button, "开始刻录");
    assert!(h.find(Role::Dialog, "刻录设置").is_some());
    assert!(
        h.find(Role::Label, "将先擦除整张盘，数据不保留。")
            .is_some()
    );
    assert!(!h.get(Role::Button, "开始").node.is_disabled());
    h.click(Role::Button, "取消");

    // 一次性（不可擦写）盘：既不能续刻（已封死）也不能擦除。
    let mut app = app_with(vec![device("dev-1", "Pioneer BD-RW")], Some(dvd("closed")));
    app.disc.as_mut().expect("disc").rewritable = false;
    app.files = vec![file("new.txt", 10)];
    assert_eq!(app.burn_block_reason(), "盘已封死");
    app.options.append = false;
    assert_eq!(app.burn_block_reason(), "盘已封死");
}

#[test]
fn burn_block_reason_matrix() {
    let mut app = FulyBurnApp::headless();
    assert_eq!(app.burn_block_reason(), "未选择刻录机");

    app.devices = vec![device("d0", "Drive")];
    app.selected_id = "d0".to_string();
    assert_eq!(app.burn_block_reason(), "无光盘");

    let mut disc = dvd("appendable");
    disc.present = false;
    app.disc = Some(disc);
    assert_eq!(app.burn_block_reason(), "无光盘");

    let mut disc = dvd("appendable");
    disc.write_protected = true;
    app.disc = Some(disc);
    assert_eq!(app.burn_block_reason(), "盘已写保护");

    app.disc = Some(dvd("appendable"));
    assert_eq!(app.burn_block_reason(), "未添加内容");

    app.files = vec![file("a.txt", 10)];
    assert_eq!(app.burn_block_reason(), "");

    let mut disc = dvd("appendable");
    disc.used_bytes = disc.capacity_bytes;
    app.disc = Some(disc);
    assert_eq!(app.burn_block_reason(), "超出容量");

    app.disc = Some(dvd("appendable"));
    app.archive = ArchiveSettings {
        enabled: true,
        format: "MM/DD".to_string(),
    };
    assert_eq!(
        app.burn_block_reason(),
        "不能包含 \\ / : * ? \" < > | 等字符"
    );
    app.archive = ArchiveSettings::default();

    app.options.append = true;
    app.disc = Some(dvd("closed"));
    assert_eq!(app.burn_block_reason(), "盘已封死");

    app.options.append = false;
    app.disc = Some(dvd("closed"));
    assert_eq!(app.burn_block_reason(), ""); // 可擦写盘由擦除流程接管
    assert!(app.can_erase());

    let mut disc = dvd("closed");
    disc.rewritable = false;
    app.disc = Some(disc);
    assert_eq!(app.burn_block_reason(), "盘已封死");

    let mut disc = dvd("unknown");
    disc.rewritable = false;
    app.disc = Some(disc);
    assert_eq!(app.burn_block_reason(), "盘不可擦写");

    // 一次性可续刻盘：不能擦除，但允许进设置勾选续刻。
    let mut disc = dvd("appendable");
    disc.rewritable = false;
    app.disc = Some(disc);
    assert_eq!(app.burn_block_reason(), "");
    assert!(!app.can_erase());

    app.options.append = true;
    app.disc = Some(dvd("blank"));
    assert_eq!(app.burn_block_reason(), "");
}

#[cfg(not(windows))]
#[test]
fn linux_udf_and_unknown_sessions_are_not_appendable() {
    let mut app = app_with(
        vec![device("dev-1", "Pioneer BD-RW")],
        Some(dvd("appendable")),
    );
    app.files = vec![file("new.txt", 10)];
    assert!(app.session_is_iso());
    assert_eq!(app.burn_block_reason(), "");

    // UDF-only 的一次性盘：growisofs 报告 appendable，但不能续写也不能擦除。
    let mut udf = dvd("appendable");
    udf.fs = "UDF".into();
    udf.rewritable = false;
    app.disc = Some(udf.clone());
    app.options.append = true;
    assert!(!app.session_is_iso());
    let blocked = app.burn_block_reason();
    assert!(
        blocked.contains("UDF") && blocked.contains("不能续刻"),
        "{blocked}"
    );
    app.options.append = false;
    let blocked = app.burn_block_reason();
    assert!(
        blocked.contains("UDF") && blocked.contains("无法擦除"),
        "{blocked}"
    );

    // 可擦写 UDF 盘：取消续刻后可以擦除重刻。
    udf.rewritable = true;
    app.disc = Some(udf);
    app.options.append = true;
    let blocked = app.burn_block_reason();
    assert!(blocked.contains("取消“续刻”"), "{blocked}");
    app.options.append = false;
    assert_eq!(app.burn_block_reason(), "");
    assert!(app.can_erase());

    // 文件系统没读出来：不能当成可续写的 ISO 会话去尝试 -M（会以 255 失败）。
    let mut unknown = dvd("appendable");
    unknown.fs = "未知".into();
    unknown.rewritable = false;
    app.disc = Some(unknown);
    app.options.append = true;
    assert!(!app.session_is_iso());
    assert!(app.burn_block_reason().contains("不能确认能续刻"));
    app.options.append = false;
    assert!(app.burn_block_reason().contains("不能确认能续刻"));

    // 带 ISO9660 会话的 UDF 桥接盘（Windows 默认刻录）仍然可以续写。
    let mut bridge = dvd("appendable");
    bridge.fs = "ISO9660+UDF".into();
    app.disc = Some(bridge);
    app.options.append = true;
    assert!(app.session_is_iso());
    assert_eq!(app.burn_block_reason(), "");
}

#[cfg(not(windows))]
#[test]
fn linux_udf_badge_agrees_with_the_blocked_reason() {
    let mut app = app_with(
        vec![device("dev-1", "Pioneer BD-RW")],
        Some(dvd("appendable")),
    );
    let mut disc = dvd("appendable");
    disc.fs = "UDF".into();
    disc.media_type = "DVD+R".into();
    disc.rewritable = false;
    app.files = vec![file("new.txt", 10)];
    app.options.append = true;
    app.apply_disc_info(disc);
    assert!(!app.options.append, "UDF 盘不应保持续刻勾选");

    let h = harness(app);
    assert!(has_label(&h, "不可续刻"));
    assert!(!has_label(&h, "可续刻"));
    assert!(
        h.find(
            Role::Label,
            "盘上是 UDF 格式，不能追加；一次性盘也无法擦除，请换空白盘"
        )
        .is_some()
    );
    assert!(h.get(Role::Button, "开始刻录").node.is_disabled());
}

#[cfg(not(windows))]
#[test]
fn linux_iso_disc_still_shows_appendable_and_auto_checks_append() {
    let mut app = app_with(vec![device("dev-1", "Pioneer BD-RW")], None);
    let mut iso = dvd("appendable");
    iso.rewritable = false;
    app.options.append = false;
    app.apply_disc_info(iso);
    assert!(app.options.append, "一次性 ISO 盘应默认勾选续刻");
    app.options.append = true;
    app.files = vec![file("new.txt", 10)];

    let h = harness(app);
    assert!(has_label(&h, "可续刻"));
    assert!(!has_label(&h, "不可续刻"));
    assert_eq!(h.app.burn_block_reason(), "");
}

#[test]
fn projected_usage_includes_retained_disc_data_and_pending_files() {
    let mut app = app_with(vec![device("d0", "Drive")], Some(dvd("appendable")));
    app.options.append = true;
    app.files = vec![file("small.bin", 2048)];
    assert_eq!(app.total_bytes(), 2048);
    assert_eq!(app.used_on_disc(), 1_048_576);
    assert_eq!(app.projected_disc_bytes(), 1_050_624);
    assert!(!app.over_capacity());

    let mut disc = dvd("appendable");
    disc.used_bytes = 503_000_000;
    app.disc = Some(disc);
    app.files = vec![file("big.bin", 5_200_000_000)];
    assert_eq!(app.projected_disc_bytes(), 5_703_000_000);
    assert!(app.over_capacity());
    assert_eq!(app.burn_block_reason(), "超出容量");

    // 不续刻时由擦除流程接管，原有数据不再叠加到本次刻录的容量预算里。
    app.options.append = false;
    assert_eq!(app.projected_disc_bytes(), 5_200_000_000);
    assert!(app.over_capacity());

    let mut blank = dvd("blank");
    blank.used_bytes = 123_456;
    app.disc = Some(blank);
    app.files = vec![file("fits.bin", 2_000_000_000)];
    assert_eq!(app.projected_disc_bytes(), 2_000_000_000);
    assert!(!app.over_capacity());
}

#[test]
fn settings_dialog_edits_draft_without_touching_saved_settings() {
    let mut app = app_with(
        vec![device("dev-1", "Pioneer BD-RW")],
        Some(dvd("appendable")),
    );
    app.files = vec![file("new.txt", 10)];
    let mut h = harness(app);
    let saved = h.app.archive.clone();

    h.click(Role::Button, "设置");
    assert_eq!(h.app.dialog, Dialog::Settings);
    assert!(
        h.find(
            Role::Label,
            "归档文件夹把每次刻录的内容按日期分组，光盘上再多文件也不容易乱。"
        )
        .is_some()
    );
    assert_eq!(
        h.get(Role::CheckBox, "按日期自动建文件夹").node.toggled(),
        Some(Toggled::True)
    );
    let preview_base = h.app.draft_preview().expect("preview").0;
    assert!(
        h.find(
            Role::Label,
            &format!("默认从 {preview_base}01 开始，后续依次为 {preview_base}02…")
        )
        .is_some()
    );

    // 点预设只改草稿，已保存的设置不变。
    h.click(Role::Button, "YYYYMMDD");
    assert_eq!(h.app.settings_draft.format, "YYYYMMDD");
    assert_eq!(h.app.archive.format, saved.format);
    assert_eq!(h.app.draft_preview().expect("preview").0.len(), 8);

    // 非法格式：出现错误说明，保存按钮被禁用，预览隐藏。
    h.app.settings_draft.format = "MM/DD".to_string();
    h.frame();
    assert_eq!(h.app.draft_error(), "不能包含 \\ / : * ? \" < > | 等字符");
    assert!(h.get(Role::Button, "保存").node.is_disabled());
    assert!(h.find(Role::Label, "今天生成").is_none());

    // 恢复默认回到 MMDD / 启用。
    h.click(Role::Button, "恢复默认");
    assert_eq!(h.app.settings_draft.format, "MMDD");
    assert!(h.app.settings_draft.enabled);

    // 取消不改已保存的设置。
    h.click(Role::Button, "取消");
    assert_eq!(h.app.archive.format, saved.format);
    assert_eq!(h.app.dialog, Dialog::None);
}

#[test]
fn settings_theme_defaults_to_system_and_previews_draft() {
    let mut h = harness(app_with(
        vec![device("dev-1", "Pioneer BD-RW")],
        Some(dvd("appendable")),
    ));
    enable_theme_following(&mut h);
    assert_eq!(h.app.appearance, AppearancePreference::System);
    assert!(!h.ctx.theme().is_dark());

    // 自动跟随：系统切换明暗时立即跟随。
    h.ctx.set_system_dark(true);
    h.frame();
    assert!(h.ctx.theme().is_dark());

    h.click(Role::Button, "设置");
    assert!(h.find(Role::RadioGroup, "界面主题").is_some());
    assert_eq!(
        h.get(Role::RadioButton, "自动跟随").node.toggled(),
        Some(Toggled::True)
    );

    // 设置弹窗里的选择即时预览，但尚未写入已保存偏好。
    h.click(Role::RadioButton, "亮色");
    assert_eq!(h.app.appearance_draft, AppearancePreference::Light);
    assert_eq!(h.app.appearance, AppearancePreference::System);
    assert!(!h.ctx.theme().is_dark());
    h.click(Role::RadioButton, "暗色");
    assert_eq!(h.app.appearance_draft, AppearancePreference::Dark);
    assert_eq!(h.app.appearance, AppearancePreference::System);
    assert!(h.ctx.theme().is_dark());

    // 取消丢弃草稿，回到已保存的“自动跟随”。
    h.click(Role::Button, "取消");
    assert_eq!(h.app.dialog, Dialog::None);
    assert_eq!(h.app.appearance, AppearancePreference::System);
    h.ctx.set_system_dark(false);
    h.frame();
    assert!(!h.ctx.theme().is_dark());
}

#[test]
fn settings_theme_saves_restores_and_reset_returns_to_system() {
    let mut h = harness(app_with(
        vec![device("dev-1", "Pioneer BD-RW")],
        Some(dvd("appendable")),
    ));
    enable_theme_following(&mut h);

    h.click(Role::Button, "设置");
    h.click(Role::RadioButton, "暗色");
    assert!(h.ctx.theme().is_dark());
    h.click(Role::Button, "保存");
    assert_eq!(h.app.dialog, Dialog::None);
    assert_eq!(h.app.appearance, AppearancePreference::Dark);
    assert!(h.ctx.theme().is_dark());

    // 重新打开回填已保存的“暗色”；关闭后保持，不随系统亮色变化。
    h.ctx.set_system_dark(false);
    h.click(Role::Button, "设置");
    assert_eq!(
        h.get(Role::RadioButton, "暗色").node.toggled(),
        Some(Toggled::True)
    );
    h.click(Role::RadioButton, "亮色");
    h.click(Role::Button, "取消");
    assert_eq!(h.app.appearance, AppearancePreference::Dark);
    assert!(h.ctx.theme().is_dark());

    // “恢复默认”也在草稿里把主题改回自动跟随，保存后跟随系统亮色。
    h.click(Role::Button, "设置");
    h.click(Role::RadioButton, "亮色");
    h.click(Role::Button, "恢复默认");
    assert_eq!(h.app.appearance, AppearancePreference::Dark);
    assert_eq!(h.app.appearance_draft, AppearancePreference::System);
    assert!(!h.ctx.theme().is_dark());
    h.click(Role::Button, "保存");
    assert_eq!(h.app.appearance, AppearancePreference::System);
    assert!(h.app.archive.enabled);
    assert!(!h.ctx.theme().is_dark());
}

#[test]
fn existing_disc_items_stay_visible_without_per_item_hide_controls() {
    let mut app = app_with(
        vec![device("dev-1", "Pioneer BD-RW")],
        Some(dvd("appendable")),
    );
    app.disc.as_mut().expect("disc").files = vec!["OLD.TXT".to_string(), "DIR/".to_string()];
    app.files.clear();
    let mut h = harness(app);

    assert!(h.find(Role::Label, "OLD.TXT").is_some());
    assert!(h.find(Role::Label, "DIR").is_some());
    assert!(h.find(Role::Label, "拖入文件或文件夹").is_some());
    for label in ["隐藏", "恢复", "全部隐藏", "全部恢复"] {
        assert!(h.find(Role::Button, label).is_none());
    }

    h.app.files = vec![file("new.txt", 10)];
    h.app.options.hide_existing = true;
    h.frame();
    assert!(h.find(Role::Label, "OLD.TXT").is_some());
    assert!(h.find(Role::Label, "不写入新会话").is_some());
    assert!(h.find(Role::Button, "隐藏").is_none());
}

#[test]
fn conflicting_names_warn_only_without_archive_folder() {
    let mut app = app_with(
        vec![device("dev-1", "Pioneer BD-RW")],
        Some(dvd("appendable")),
    );
    app.disc.as_mut().expect("disc").files = vec!["OLD.TXT".to_string()];
    app.files = vec![file("old.txt", 10)];
    app.archive = ArchiveSettings {
        enabled: false,
        format: "MMDD".to_string(),
    };
    app.settings_draft = app.archive.clone();

    let h = harness(app);
    assert!(h.find(Role::Label, "1 项同名，刻录后替换原有").is_some());
    assert!(h.find(Role::Button, "日期归档").is_none());
    assert_eq!(
        h.get(Role::CheckBox, "日期归档").node.toggled(),
        Some(Toggled::False)
    );
}

#[test]
fn progress_dialog_renders_state_and_finishes() {
    let mut app = app_with(
        vec![device("dev-1", "Pioneer BD-RW")],
        Some(dvd("appendable")),
    );
    app.files = vec![file("new.txt", 10)];
    app.burning = true;
    app.phase = "writing".to_string();
    app.percent = Some(42.0);
    app.logs = vec!["writing track 1".to_string(), "writing track 2".to_string()];
    app.dialog = Dialog::Progress;
    let mut h = harness(app);

    assert!(h.find(Role::Label, "42%").is_some());
    assert!(h.find(Role::Label, "写入").is_some());
    assert!(h.find(Role::Label, "writing track 1").is_some());
    assert!(h.find(Role::Dialog, "刻录中").is_some());
    assert!(h.find(Role::Button, "关闭").is_none());
    let cancel_count = h
        .all(Role::Button)
        .iter()
        .filter(|element| element.name() == Some("取消"))
        .count();
    assert!(cancel_count >= 1, "取消按钮应存在");

    // 日志最多保留最近 700 行。
    for index in 0..705 {
        h.app
            .handle_burn_event(BurnEvent::log(&format!("line {index}"), "info"));
    }
    assert_eq!(h.app.logs.len(), 700);
    assert_eq!(h.app.logs[0], "line 5");

    // 清掉设备，避免完成后的光盘重读在测试里真的去探测假设备。
    h.app.devices.clear();
    h.app.selected_id.clear();
    h.app.handle_burn_event(BurnEvent::phase(
        "done",
        Some(100.0),
        "刻录完成，可以取出光盘了",
        "success",
    ));
    assert!(!h.app.burning);
    assert_eq!(h.app.phase, "done");
    assert_eq!(h.app.percent, Some(100.0));
    assert_eq!(h.app.result_text, "刻录完成，可以取出光盘了");

    h.frame();
    assert!(h.find(Role::Dialog, "刻录完成").is_some());
    assert!(has_label(&h, "刻录完成，可以取出光盘了"));
    assert!(h.find(Role::Label, "100%").is_some());
    assert_eq!(h.app.dialog, Dialog::Progress);

    h.click(Role::Button, "关闭");
    assert_eq!(h.app.dialog, Dialog::None);
}

#[test]
fn closing_dialog_keeps_drawing_fade_frames() {
    let mut app = app_with(
        vec![device("dev-1", "Pioneer BD-RW")],
        Some(dvd("appendable")),
    );
    app.files = vec![file("fade-check.txt", 128)];
    // 交互快照默认关闭动效；这里显式打开，验证关闭弹窗后 FUI 仍继续绘制淡出帧。
    let mut h = Harness::with(Setup::new().size(WIDTH, HEIGHT).motion(true), app);
    let opened = h.click(Role::Button, "开始刻录");
    assert_eq!(h.app.dialog, Dialog::Setup);
    assert!(opened.repaint, "打开弹窗应请求首帧淡入");
    h.settle();

    let closing = h.click(Role::Button, "取消");
    assert_eq!(h.app.dialog, Dialog::None);
    assert!(closing.repaint, "关闭弹窗后仍应请求下一帧来绘制淡出");
    let midway = h.advance(Duration::from_millis(80));
    assert!(midway.repaint, "淡出进行到 80ms 时不应提前结束重绘");
    let settled = h.settle();
    assert!(!settled.repaint, "淡出结束后不应再持续请求重绘");
    assert!(h.find(Role::Dialog, "刻录设置").is_none());
}

#[test]
fn add_paths_dedupes_and_reports_missing() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("test-tmp")
        .join(format!("add-paths-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let path = dir.join(format!("fui-add-test-{}.txt", std::process::id()));
    std::fs::write(&path, b"hello").expect("write temp file");
    let path_text = path.to_string_lossy().into_owned();
    let missing = dir
        .join(format!("fui-missing-{}.txt", std::process::id()))
        .to_string_lossy()
        .into_owned();

    let mut app = FulyBurnApp::headless();
    app.add_paths(&[path_text.clone(), path_text.clone()]);
    assert_eq!(app.files.len(), 1);
    assert_eq!(app.files[0].size, 5);
    assert!(!app.files[0].is_dir);

    app.add_paths(std::slice::from_ref(&path_text));
    assert_eq!(app.files.len(), 1, "同一路径不重复添加");

    app.add_paths(&[missing]);
    assert_eq!(app.files.len(), 1, "不存在的路径不进入列表");

    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 仅用于人工检查渲染：设置 `FUI_UPDATE_SNAPSHOTS=1` 后以 `--ignored` 运行，
/// 会在 `tests/snapshots/windows/` 下写出 PNG；这些图片不入库、不作为断言。
#[test]
#[ignore = "review-only: writes PNGs when FUI_UPDATE_SNAPSHOTS=1"]
fn render_review_snapshots() {
    fn sample() -> FulyBurnApp {
        let mut app = app_with(
            vec![device("dev-1", "Pioneer BD-RW")],
            Some(dvd("appendable")),
        );
        let mut disc = dvd("appendable");
        disc.files = vec!["OLD.TXT".to_string(), "资料/".to_string()];
        app.disc = Some(disc);
        app.files = vec![
            file("年度报告.pdf", 2_400_000),
            file("照片备份.zip", 512_000_000),
        ];
        app
    }

    let mut h = harness(sample());
    h.assert_snapshot("main-light");
    h.hover(Role::Button, "Pioneer BD-RW");
    h.settle();
    h.assert_snapshot("main-hover");
    let mut h = harness(sample());
    h.hover(Role::Button, "关闭窗口");
    h.advance(Duration::from_millis(150));
    h.assert_snapshot("main-titlebar-tooltip");
    let h = Harness::with(
        Setup::new().size(WIDTH, HEIGHT).theme(fui::Theme::dark()),
        sample(),
    );
    h.assert_snapshot("main-dark");
    let h = Harness::with(Setup::new().size(720.0, 560.0), sample());
    h.assert_snapshot("main-small");
    let long_sample = || {
        let mut app = sample();
        app.disc.as_mut().expect("disc").files = vec![
            format!("{}.txt", "b".repeat(240)),
            format!("{}/", "o".repeat(240)),
        ];
        app.files = vec![
            file(&format!("{}.iso", "a".repeat(240)), 2048),
            PathInfo {
                name: "d".repeat(240),
                path: "C:\\数据\\超长目录\\".to_string(),
                is_dir: true,
                size: 0,
                exists: true,
            },
        ];
        app
    };
    let h = Harness::with(Setup::new().size(720.0, 560.0), long_sample());
    h.assert_snapshot("main-long-names-small");
    let h = Harness::with(
        Setup::new().size(720.0, 560.0).theme(fui::Theme::dark()),
        long_sample(),
    );
    h.assert_snapshot("main-long-names-small-dark");
    let mut over = sample();
    over.disc.as_mut().expect("disc").used_bytes = 503_000_000;
    over.files = vec![file("超出容量示例.bin", 5_200_000_000)];
    let h = harness(over);
    h.assert_snapshot("main-projected-over");
    let mut over_dark = sample();
    over_dark.disc.as_mut().expect("disc").used_bytes = 503_000_000;
    over_dark.files = vec![file("超出容量示例.bin", 5_200_000_000)];
    let h = Harness::with(
        Setup::new().size(WIDTH, HEIGHT).theme(fui::Theme::dark()),
        over_dark,
    );
    h.assert_snapshot("main-projected-over-dark");
    let h = harness(FulyBurnApp::headless());
    h.assert_snapshot("empty-light");
    let mut h = harness(sample());
    h.click(Role::Button, "开始刻录");
    assert_eq!(h.app.dialog, Dialog::Setup);
    h.assert_snapshot("setup-light");
    h.click(Role::Button, "取消");

    let mut h = harness(sample());
    h.click(Role::Button, "设置");
    assert_eq!(h.app.dialog, Dialog::Settings);
    h.assert_snapshot("settings-light");

    let mut h = harness(sample());
    enable_theme_following(&mut h);
    h.click(Role::Button, "设置");
    h.click(Role::RadioButton, "暗色");
    h.assert_snapshot("settings-dark");
    h.click(Role::Button, "保存");
    h.assert_snapshot("main-appearance-dark");

    let mut h = Harness::with(Setup::new().size(720.0, 560.0), sample());
    enable_theme_following(&mut h);
    h.click(Role::Button, "设置");
    h.assert_snapshot("settings-small");

    let mut app = sample();
    app.dialog = Dialog::Progress;
    app.burning = true;
    app.phase = "writing".to_string();
    app.percent = Some(42.0);
    app.logs = vec![
        "发现刻录机：Pioneer BD-RW（E:\\）".to_string(),
        "开始写入：归档文件夹 122401/".to_string(),
        "writing track 1".to_string(),
    ];
    let h = harness(app);
    h.assert_snapshot("progress-light");
}

#[test]
fn titlebar_buttons_and_tooltip_keep_inset_from_edges() {
    let mut h = harness(FulyBurnApp::headless());
    for name in ["最小化窗口", "最大化窗口", "关闭窗口"] {
        let rect = h.get(Role::Button, name).rect();
        assert!(
            rect.right() <= WIDTH - 12.0 + 0.5,
            "{name} should keep a 12px inset from the window edge: {rect:?}"
        );
    }

    h.hover(Role::Button, "关闭窗口");
    h.advance(Duration::from_millis(150));
    let close = h.get(Role::Button, "关闭窗口").rect();
    let tip = h.only(Role::Tooltip).rect();
    assert!(
        (tip.right() - close.right()).abs() < 0.5,
        "the rightmost tooltip should align to its button instead of the window edge: {tip:?}, {close:?}"
    );
    assert!(
        tip.right() <= WIDTH - 12.0 + 0.5,
        "the tooltip should keep the same edge inset: {tip:?}"
    );
}

#[test]
fn long_file_names_do_not_push_burn_button_out_of_window() {
    let long_dir = "d".repeat(240);
    let long_name = format!("{}.iso", "a".repeat(240));
    let original_dir = "o".repeat(240);
    let original_name = format!("{}.txt", "b".repeat(240));
    let make_app = || {
        let mut app = app_with(
            vec![device("dev-1", "Pioneer BD-RW")],
            Some(dvd("appendable")),
        );
        app.disc.as_mut().expect("disc").files =
            vec![original_name.clone(), format!("{original_dir}/")];
        app.files = vec![
            file(&long_name, 2048),
            PathInfo {
                name: long_dir.clone(),
                path: "C:\\数据\\超长目录\\".to_string(),
                is_dir: true,
                size: 0,
                exists: true,
            },
        ];
        app
    };

    // 最小窗口下长文件名也不能把右侧“开始刻录”挤出窗口。
    let mut h = Harness::with(Setup::new().size(720.0, 560.0), make_app());
    enable_theme_following(&mut h);
    assert!(h.find(Role::Label, &long_name).is_some());
    assert!(h.find(Role::Label, &original_name).is_some());
    let burn = h.get(Role::Button, "开始刻录").rect();
    assert!(
        burn.x >= 0.0 && burn.right() <= 720.0 + 0.5,
        "the burn button must stay inside the minimum window: {burn:?}"
    );
    assert!(
        burn.w >= 44.0 && burn.h >= 44.0,
        "the burn button must keep a clickable size: {burn:?}"
    );

    // 默认窗口同样不能溢出。
    let h = harness(make_app());
    let burn = h.get(Role::Button, "开始刻录").rect();
    assert!(
        burn.x >= 0.0 && burn.right() <= WIDTH + 0.5,
        "the burn button must stay inside the default window: {burn:?}"
    );
}

#[test]
fn linux_deb_packaging_deploys_privileged_helper_and_udev_rule() {
    let sudoers = include_str!("../packaging/linux/sudoers-fuly-burn");
    for command in [
        "/usr/bin/growisofs",
        "/usr/bin/dvd+rw-format",
        "/usr/bin/cdrecord",
        "/usr/bin/cdrskin",
        "/usr/bin/wodim",
        "/usr/bin/dvd+rw-mediainfo",
        "/usr/bin/xorriso -outdev /dev/sr* -blank *",
        "/usr/lib/fuly-burn/fuly-helper",
    ] {
        assert!(
            sudoers.contains(command),
            "sudoers whitelist must cover {command}"
        );
    }
    assert!(sudoers.contains("NOPASSWD:"));

    let helper = include_str!("../packaging/linux/fuly-helper");
    assert!(helper.contains("unmount)"));
    assert!(helper.contains("grant)"));
    assert!(helper.contains("udf-tree)"));
    assert!(helper.contains("-o ro,nodev,nosuid,noexec"));
    assert!(helper.contains("/^\\/dev\\/sr[0-9]+$/"));
    assert!(include_str!("../packaging/linux/70-fuly-burn.rules").contains("MODE=\"0666\""));

    let finalize = include_str!("../packaging/linux/finalize-deb.sh");
    for line in [
        "install -D -m 0755 \"$script_dir/fuly-helper\" \"$root/usr/lib/fuly-burn/fuly-helper\"",
        "install -D -m 0440 \"$script_dir/sudoers-fuly-burn\" \"$root/etc/sudoers.d/50-fuly-burn\"",
        "install -D -m 0644 \"$script_dir/70-fuly-burn.rules\" \"$root/usr/lib/udev/rules.d/70-fuly-burn.rules\"",
        "install -D -m 0755 \"$script_dir/postinst\" \"$root/DEBIAN/postinst\"",
        "install -D -m 0755 \"$script_dir/postrm\" \"$root/DEBIAN/postrm\"",
        "dpkg-deb --root-owner-group --build \"$root\" \"$out\"",
    ] {
        assert!(
            finalize.contains(line),
            "finalize-deb.sh must contain {line}"
        );
    }
    let postinst = include_str!("../packaging/linux/postinst");
    for action in [
        "visudo -cf",
        "chown root:root",
        "chmod 0755",
        "udevadm control --reload-rules",
        "udevadm trigger",
    ] {
        assert!(postinst.contains(action), "postinst must contain {action}");
    }
    assert!(include_str!("../packaging/linux/postrm").contains("udevadm control --reload-rules"));
}

#[test]
fn window_options_carry_title_size_and_icon() {
    let options = crate::options();
    assert_eq!(options.title, "Fuly刻录");
    assert_eq!(options.size, (980.0, 760.0));
    assert_eq!(options.min_size, Some((720.0, 560.0)));
    assert_eq!(options.app_id.as_deref(), Some("fuly-burn"));
    assert!(
        include_str!("../packaging/linux/fuly-burn.desktop.hbs")
            .contains("StartupWMClass=fuly-burn")
    );
    assert_eq!(
        options.icon.as_ref().map(|icon| icon.size()),
        Some((128, 128))
    );
}
