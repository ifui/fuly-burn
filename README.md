# fuly刻录

轻量跨平台光盘刻录工具。Windows 与 Linux 共用 Rust 业务内核，桌面界面基于 FUI（CPU 自绘的 Rust 原生 UI 栈）——不再依赖 WebView、Tauri、Node 或 GPU。

> **状态**：0.7.0 是 FUI 原生界面的开发版本。Windows x64 已完成本机 `fmt` / `clippy` / 无窗口交互测试 / release 构建；界面已收敛为近白画布、单层白色主面板、发丝描边与参考图主蓝 `#0066CC` 的扁平风格，含自绘标题栏与窗口按钮、线性图标、浅色/深色主题，并提供 `cargo dev` 本地开发监听。主界面会常驻显示原光盘内容，写入选项与界面主题偏好会恢复上次操作。Linux 构建与真机刻录本轮未验证。

## 功能

- **CD / DVD / 蓝光** 数据刻录，ISO9660 / Joliet / UDF 文件系统
- **续刻**：默认勾选。空白盘自动走首次写入，已有数据的盘追加新会话，原内容保留
- **光盘状态识别**：空白 / 可续刻 / 已封盘，跨平台统一判定口径；识别盘上原有文件系统
- **日期归档**：可按设置把新内容放进当天的日期文件夹，默认从 `122301` 这种“日期 + 两位编号”起步，后续依次 `122302`、`122303`…，也可关闭或修改格式
- **快捷选项**：右栏「待刻录」标题行在「清空」左侧提供「日期归档」「隐藏文件」两个复选框；日期归档切换即保存归档设置，隐藏选项随写入选项在开始刻录时保存
- **原有内容常驻**：带文件系统的光盘在右侧同时列出刻录内容与光盘根目录已有文件；两个区域各自滚动，原有内容区最高约占右栏的三分之一。刻录设置里的「隐藏原有内容」让新会话不再带上原文件，数据仍保留在盘上
- **刻录选项**：封盘、卷标、速度、完成后弹出、隐藏原有内容
- **界面主题**：默认「自动跟随」系统明暗，也可在「设置」中固定为「亮色」或「暗色」。打开设置时切换即时预览，取消恢复已保存偏好，点「保存」后立即应用并持久化，下次启动恢复
- **权限**：Windows 走 IMAPI2；Linux 非 root 可用，缺少设备权限时可在界面内点「授权」（`pkexec`）

归档设置与界面主题偏好保存在本机用户配置目录（Windows 为 `%APPDATA%`，Linux 为 `$XDG_CONFIG_HOME` 或 `~/.config`）下的 `fuly-burn/archive-settings.json` 与 `fuly-burn/appearance-settings.json`，只在用户点「保存」时写入；主题配置缺失或内容非法时回到「自动跟随」。写入选项保存在同一目录的 `fuly-burn/burn-options.json`，在开始刻录时记录，下次启动时恢复并校验。应用不联网、无遥测。

## 新盘刻录问题的修复

原 shell 脚本对所有盘统一使用 `growisofs -M`（续刻），空白盘必须用 `-Z`（写首个会话），导致新盘刻录失败。本项目按光盘状态自动选择模式：

| 光盘 | Linux | Windows |
|---|---|---|
| 空白盘 | `growisofs -Z` / `cdrecord -data`（不带 `-msinfo`） | IMAPI2 常规写入 |
| 已有数据 | `growisofs -M` / `cdrecord -msinfo` + `-C last,next` | `MultisessionInterfaces` + `ImportFileSystem` |
| 已封盘 | 明确报错，不写入 | 明确报错，不写入 |

Windows 端 IMAPI2 媒体状态按 MSDN 位定义判定（0x2 空白 / 0x10 已封 / 0x40+0x80 可续刻），并以扇区占用做兜底推断。

## 平台实现

- **界面**：FUI 原生自绘窗口，自绘标题栏与控制按钮、左对齐设备列表、单层内容面板、平整弹窗与 FUI 淡入/淡出；同时提供无窗口 Harness 交互测试
- **Windows**：PowerShell + IMAPI2 COM（`MsftDiscMaster2` / `MsftDiscFormat2Data` / `IMAPI2FS`），脚本以 UTF-8 BOM 内嵌，无需额外依赖
- **Linux**：`growisofs`、`genisoimage`/`mkisofs`、`cdrecord`/`cdrskin`/`wodim`、`xorriso`（状态探测与文件列表，可选）、`dvd+rw-mediainfo`、`blkid`、`eject`、`udisks2`；特权助手与 udev/sudoers 模板在 `crates/fuly-burn-fui/packaging/linux/`

## 构建

需要 Rust 1.89+（本机与 CI 使用 1.91.1 验证；界面 crate 为 edition 2024）。界面依赖同级的 FUI 源码仓库，布局必须是：

```
workspace/
  fui/         # FUI 源码（已用提交 51caf83f2bfb9165e0cf4e46357a7a737e5b1d35 验证）
  fuly-burn/   # 本仓库
```

`crates/fuly-burn-fui/Cargo.toml` 用本地路径 `../../../fui/crates/ui/fui` 引用 FUI，测试用 `../../../fui/crates/testing/fui-test`（FUI 0.1.0，Phase 0 预发布），目前没有 vendoring。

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

FUI（`ifui/fui`）为公开仓库，工作流直接使用内置的 `GITHUB_TOKEN` 检出，不需要额外 secret；检出提交由工作流里的 `FUI_REF` 固定。2026-12-25 该工作流已在 GitHub Actions 上通过 `windows-latest` 与 `ubuntu-22.04` 的全部门禁（Format、Clippy、Test、Release build，[run 51792103970](https://github.com/ifui/fuly-burn/actions/runs/51792103970)），并生成 `fuly-burn-windows-x64`、`fuly-burn-linux-x64` 两个 artifact。当前不产出 MSI / deb / AppImage 安装包，Linux 打包模板尚未接入构建流程。

## 版本号

版本号唯一来源是 `crates/Cargo.toml` 的 `[workspace.package] version`，`fuly-burn-core`、`fuly-burn-fui`、`fuly-burn-dev` 三个 crate 都使用 `version.workspace = true`。界面显示的版本号来自 crate 版本的编译期常量。旧的 `package.json` 与 `npm run bump` 脚本已随 Tauri 外壳删除。改版本后需同步 `crates/Cargo.lock`、[CHANGELOG.md](CHANGELOG.md) 并重新跑上面的检查。

## 目录结构

```
crates/fuly-burn-core/          # 业务内核：设备/光盘探测、暂存归档、Linux/Windows 刻录、权限
crates/fuly-burn-fui/           # FUI 原生界面（app / view / theme / archive / settings / format）与入口
crates/fuly-burn-dev/           # 本地开发监听：保存后增量重建并重启（cargo dev）
crates/fuly-burn-fui/packaging/ # Linux udev、sudoers、特权助手、desktop 模板（尚未接入安装包构建）
crates/fuly-burn-fui/assets/    # 应用图标
.github/workflows/build.yml     # 原生 Rust 构建工作流
```

## 说明

- 刻录后“隐藏”的原盘上已有文件只是在新会话中不再显示，数据物理上仍留在盘上（光盘特性）
- Linux 首次使用若无设备权限，界面内点「授权」即可（`pkexec`）
- Linux 安装脚本模板会校正 `/usr/lib/fuly-burn/fuly-helper` 的执行权限并安装 udev/sudoers 规则；接入打包流程前需要手工部署这些文件
- 旧 Tauri/Vue 前端与 WebKit 运行时适配线已在 2026-12-24 删除，需要回看时使用 Git 历史
