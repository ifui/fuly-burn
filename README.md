# fuly刻录

轻量跨平台光盘刻录工具。Windows 与 Linux 共用 Rust 业务内核，桌面界面基于 [FUI](docs/fui-migration.md)（CPU 自绘的 Rust 原生 UI 栈）——不再依赖 WebView、Tauri、Node 或 GPU。

> **状态**：0.7.0 是 FUI 原生界面的开发版本。Windows x64 已完成本机 `fmt` / `clippy` / 无窗口交互测试 / release 构建；界面已重做（自绘标题栏与窗口按钮、图标、浅色/深色主题、半透明面板），并提供 `cargo dev` 本地开发监听。Linux 构建与真机刻录本轮未验证。详见 [FUI 迁移记录](docs/fui-migration.md)。

## 功能

- **CD / DVD / 蓝光** 数据刻录，ISO9660 / Joliet / UDF 文件系统
- **续刻**：默认勾选。空白盘自动走首次写入，已有数据的盘追加新会话，原内容保留
- **光盘状态识别**：空白 / 可续刻 / 已封盘，跨平台统一判定口径；识别盘上原有文件系统
- **日期归档**：可按设置把新内容放进当天的日期文件夹，默认从 `122301` 这种“日期 + 两位编号”起步，后续依次 `122302`、`122303`…，也可关闭或修改格式
- **原有内容管理**：列出光盘根目录已有文件，可逐项或一键全部隐藏（新会话中不再出现，数据仍保留在盘上）
- **刻录选项**：封盘、卷标、速度、完成后弹出
- **权限**：Windows 走 IMAPI2；Linux 非 root 可用，缺少设备权限时可在界面内点「授权」（`pkexec`）

归档设置保存在本机用户配置目录的 `fuly-burn/archive-settings.json`（Windows 为 `%APPDATA%`，Linux 为 `$XDG_CONFIG_HOME` 或 `~/.config`），只在用户点「保存」时写入；不联网、无遥测。

## 新盘刻录问题的修复

原 shell 脚本对所有盘统一使用 `growisofs -M`（续刻），空白盘必须用 `-Z`（写首个会话），导致新盘刻录失败。本项目按光盘状态自动选择模式：

| 光盘 | Linux | Windows |
|---|---|---|
| 空白盘 | `growisofs -Z` / `cdrecord -data`（不带 `-msinfo`） | IMAPI2 常规写入 |
| 已有数据 | `growisofs -M` / `cdrecord -msinfo` + `-C last,next` | `MultisessionInterfaces` + `ImportFileSystem` |
| 已封盘 | 明确报错，不写入 | 明确报错，不写入 |

Windows 端 IMAPI2 媒体状态按 MSDN 位定义判定（0x2 空白 / 0x10 已封 / 0x40+0x80 可续刻），并以扇区占用做兜底推断。

## 平台实现

- **界面**：FUI 原生自绘窗口，自绘标题栏与控制按钮、图标化侧栏/列表/对话框、浅色/深色主题；同时提供无窗口 Harness 交互测试
- **Windows**：PowerShell + IMAPI2 COM（`MsftDiscMaster2` / `MsftDiscFormat2Data` / `IMAPI2FS`），脚本以 UTF-8 BOM 内嵌，无需额外依赖
- **Linux**：`growisofs`、`genisoimage`/`mkisofs`、`cdrecord`/`cdrskin`/`wodim`、`xorriso`（状态探测与文件列表，可选）、`dvd+rw-mediainfo`、`blkid`、`eject`、`udisks2`；特权助手与 udev/sudoers 模板在 `crates/fuly-burn-fui/packaging/linux/`

## 构建

需要 Rust 1.89+（本机与 CI 使用 1.91.1 验证；界面 crate 为 edition 2024）。界面依赖同级的 FUI 源码仓库，布局必须是：

```
workspace/
  fui/         # FUI 源码（已用提交 6b55a612580439fcae01232a3a95abbd99c847a0 验证）
  fuly-burn/   # 本仓库
```

`crates/fuly-burn-fui/Cargo.toml` 用本地路径 `../../../fui/crates/fui` 引用 FUI（FUI 0.1.0，Phase 0 预发布），目前没有 vendoring。

在仓库根目录执行：

```powershell
cd crates
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo build --release -p fuly-burn-fui --locked
```

产物：Windows 为 `crates/target/release/fuly-burn.exe`，Linux 为 `crates/target/release/fuly-burn`。

Linux 跑测试需要系统字体 `fonts-dejavu-core fonts-noto-cjk fonts-noto-color-emoji`；实际启动还需要图形会话（X11 下依赖桌面自带的 Xlib / libxcb / Xcursor / XInput2 / xkbcommon-x11）。细节见 FUI 的 `docs/building.md`。

## 本地开发

在 `crates/` 目录执行：

```powershell
cargo dev
```

`fuly-burn-dev` 会构建调试版 `fuly-burn-fui` 并启动；之后保存本仓库界面/内核源码或同级 FUI 的 `crates/*/src` 改动，会等写入稳定后增量重建并重启调试窗口。它不是进程内热补丁：重启后已选文件、设置草稿等界面状态不会保留。关闭应用窗口或按 Ctrl+C 结束监听。等价命令为 `cargo run --package fuly-burn-dev`（同样在 `crates/` 目录下）。该工具只用于本地开发，不进入 release 产物。

`fuly-burn-dev` 会把构建子进程和调试版的 `TEMP`、`TMP`、`TMPDIR` 指向 Cargo 目标目录（默认 `crates/target`）内的 `dev-tmp`；`crates/.cargo/config.toml` 也把工作区 rustc 的临时目录指向 `crates/target`。系统临时目录不可写时无需手动重定向。

## 持续集成

`.github/workflows/build.yml`（原生 Rust 构建）在推送 `main`、带 `v*` 标签、拉取请求或手动触发时，对 `windows-latest` 与 `ubuntu-22.04` 分别执行格式化检查、Clippy、测试与 release 构建；工作流成功后可从 Actions 的 Artifacts 下载：

- `fuly-burn-windows-x64.zip`
- `fuly-burn-linux-x64.tar.gz`

CI 需要仓库 secret `FUI_REPO_TOKEN`（对私有仓库 `ifui/fui` 有只读权限），FUI 的检出提交由工作流里的 `FUI_REF` 固定。**该工作流尚未在 GitHub 上实际运行过**；当前也不产出 MSI / deb / AppImage 安装包，Linux 打包模板尚未接入构建流程。

## 版本号

版本号唯一来源是 `crates/Cargo.toml` 的 `[workspace.package] version`，`fuly-burn-core`、`fuly-burn-fui`、`fuly-burn-dev` 三个 crate 都使用 `version.workspace = true`。界面显示的版本号来自 crate 版本的编译期常量。旧的 `package.json` 与 `npm run bump` 脚本已随 Tauri 外壳删除。改版本后需同步 `crates/Cargo.lock`、[CHANGELOG.md](CHANGELOG.md) 并重新跑上面的检查。

## 目录结构

```
crates/fuly-burn-core/          # 业务内核：设备/光盘探测、暂存归档、Linux/Windows 刻录、权限
crates/fuly-burn-fui/           # FUI 原生界面（app / view / theme / archive / settings / format）与入口
crates/fuly-burn-dev/           # 本地开发监听：保存后增量重建并重启（cargo dev）
crates/fuly-burn-fui/packaging/ # Linux udev、sudoers、特权助手、desktop 模板（尚未接入安装包构建）
crates/fuly-burn-fui/assets/    # 应用图标
docs/fui-migration.md           # 本次迁移的范围、验证结果与未做事项
docs/xinchuang-ui-*.md          # 迁移前的调研与方案（历史存档）
.github/workflows/build.yml     # 原生 Rust 构建工作流
```

## 说明

- 刻录后“隐藏”的原盘上已有文件只是在新会话中不再显示，数据物理上仍留在盘上（光盘特性）
- Linux 首次使用若无设备权限，界面内点「授权」即可（`pkexec`）
- Linux 安装脚本模板会校正 `/usr/lib/fuly-burn/fuly-helper` 的执行权限并安装 udev/sudoers 规则；接入打包流程前需要手工部署这些文件
- 旧 Tauri/Vue 前端与 WebKit 运行时适配线已在 2026-12-24 删除，需要回看时使用 Git 历史
