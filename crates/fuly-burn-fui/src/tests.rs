//! 无窗口交互测试：用 `fui-test` 的 Harness 按可访问名驱动真实控件树。
//!
//! 所有用例都不启动真实设备/刻录任务：状态直接放在 `FulyBurnApp` 的字段上，
//! 不读写用户配置，也不调用可能产生硬件副作用的动作（刷新/弹出/授权/开始刻录）。

use std::path::PathBuf;

use fui::accesskit::Toggled;
use fui_test::{Harness, Role, Setup};
use fuly_burn_core::{BurnEvent, DeviceInfo, DiscInfo, PathInfo};

use crate::app::{Dialog, FulyBurnApp};
use crate::archive::ArchiveSettings;

const WIDTH: f32 = 980.0;
const HEIGHT: f32 = 760.0;

fn harness(app: FulyBurnApp) -> Harness<FulyBurnApp> {
    Harness::with(Setup::new().size(WIDTH, HEIGHT), app)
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
    assert!(h.find(Role::Label, &format!("{folder}/")).is_some());
    assert!(h.find(Role::Label, &used).is_some());
    assert!(h.find(Role::Label, "支持续刻、封盘与擦除").is_some());
    assert!(h.find(Role::Button, "更改设置").is_some());
    assert!(h.find(Role::Button, "清空").is_some());
    assert!(!h.get(Role::Button, "开始刻录").node.is_disabled());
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

    // 勾选“隐藏原有内容”等价于把盘上原有条目全部标记为隐藏。
    h.click(Role::CheckBox, "隐藏原有内容");
    assert_eq!(h.app.hidden, vec!["OLD.TXT".to_string()]);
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
fn hiding_existing_disc_items_updates_controls() {
    let mut app = app_with(
        vec![device("dev-1", "Pioneer BD-RW")],
        Some(dvd("appendable")),
    );
    app.disc.as_mut().expect("disc").files = vec!["OLD.TXT".to_string()];
    app.files = vec![file("new.txt", 10)];
    let mut h = harness(app);

    assert!(h.find(Role::Label, "OLD.TXT").is_some());
    h.click(Role::Button, "隐藏");
    assert_eq!(h.app.hidden, vec!["OLD.TXT".to_string()]);
    assert!(h.find(Role::Label, "OLD.TXT（已隐藏）").is_some());
    assert!(h.find(Role::Label, "已隐藏 1").is_some());
    assert!(h.find(Role::Button, "恢复").is_some());
    assert!(h.find(Role::Button, "全部恢复").is_some());

    h.click(Role::Button, "恢复");
    assert!(h.app.hidden.is_empty());
    assert!(h.find(Role::Button, "全部隐藏").is_some());

    h.click(Role::Button, "全部隐藏");
    assert_eq!(h.app.hidden, vec!["OLD.TXT".to_string()]);
    h.click(Role::Button, "全部恢复");
    assert!(h.app.hidden.is_empty());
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

    let h = harness(sample());
    h.assert_snapshot("main-light");
    let h = Harness::with(
        Setup::new().size(WIDTH, HEIGHT).theme(fui::Theme::dark()),
        sample(),
    );
    h.assert_snapshot("main-dark");
    let h = Harness::with(Setup::new().size(720.0, 560.0), sample());
    h.assert_snapshot("main-small");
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
fn window_options_carry_title_size_and_icon() {
    let options = crate::options();
    assert_eq!(options.title, "fuly刻录");
    assert_eq!(options.size, (980.0, 760.0));
    assert_eq!(options.min_size, Some((720.0, 560.0)));
    assert_eq!(options.app_id.as_deref(), Some("com.fu.fuly-burn"));
    assert!(options.icon.is_some());
}
