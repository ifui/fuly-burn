# fuly刻录

轻量跨平台光盘刻录工具。Windows 与 Linux 共用 Rust 业务内核，桌面界面基于 FUI（CPU 自绘的 Rust 原生 UI 栈）——不再依赖 WebView、Tauri、Node 或 GPU。

> **状态**：0.7.0 是 FUI 原生界面的开发版本。GitHub Actions 为 Windows x64 提供单文件便携版，为 Linux x64（需 glibc ≥ 2.35）与 Linux ARM64（需 glibc ≥ 2.23）提供可执行文件，并额外构建 Windows 7 x64 实验兼容版；Windows x64 常规版已完成本机 `fmt` / `clippy` / 无窗口交互测试 / release 构建。界面已收敛为近白画布、单层白色主面板、发丝描边与参考图主蓝 `#0066CC` 的扁平风格，含自绘标题栏与窗口按钮、线性图标、浅色/深色主题，并提供 `cargo dev` 本地开发监听。主界面会常驻显示原光盘内容，写入选项与界面主题偏好会恢复上次操作。真实刻录机、真实光盘读写与真实桌面的物理键鼠交互尚未验证；Windows 7 兼容版与 Linux ARM64 产物还没有在对应设备上运行验证。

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

`crates/fuly-burn-fui/Cargo.toml` 用本地路径 `../../../fui/crates/ui/fui` 引用 FUI，测试用 `../../../fui/crates/testing/fui-test`（FUI 0.1.0，Phase 0 预发布），没有把 FUI 复制进本仓库。工作区通过 `[patch.crates-io]` 引用 FUI 自带的两个补丁：`vendor/windows-core` 只在 Windows 7 兼容目标生效，`vendor/x11rb` 用于 Linux 构建，使旧 libxcb 缺少 `xcb_send_request_with_fds64` 时仍可加载 X11（仅发送带文件描述符的请求时才报缺少该符号）。

在仓库根目录执行：

```powershell
cd crates
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo build --release -p fuly-burn-fui --locked
```

产物：Windows 为 `crates/target/release/fuly-burn.exe`，Linux 为 `crates/target/release/fuly-burn`。

### Windows 7 x64 实验兼容版

常规 `cargo build --release` 面向现代 Windows，依赖较新的系统 API，不能直接在 Windows 7 上运行。需要低版本兼容时，可以用 FUI 的 `win7-compat` 特性单独构建（需要 Rust nightly 的 `x86_64-win7-windows-msvc` 目标、`build-std` 与静态 CRT）：

```powershell
rustup toolchain install nightly-2026-12-23 --component rust-src
$env:RUSTFLAGS = '-C target-feature=+crt-static'
cargo +nightly-2026-12-23 build --release -p fuly-burn-fui --locked --target x86_64-win7-windows-msvc --features win7-compat -Z build-std=std,panic_abort
```

输出位于 `crates/target/x86_64-win7-windows-msvc/release/fuly-burn.exe`。该构建通过 `fuly-burn-fui` 的 `win7-compat` 特性启用 FUI 的兼容路径，并在工作区 `crates/Cargo.toml` 中用 `[patch.crates-io]` 指向同级 FUI 的 `vendor/windows-core` 补丁（让 COM 导入改为经 `ole32` 运行时解析）。CI 会核对产物导入表不出现 `combase.dll`、`GetPointerType`、`WaitOnAddress` 或 `ProcessPrng`。这是实验性兼容版本：尚未在真实 Windows 7 上运行本应用，也未验证 Windows 7 下的输入法、剪贴板、拖放与弹窗行为。

### Linux ARM64（glibc 2.23 基线）

Linux ARM64 产物在 Ubuntu 22.04 x86_64 上用 Zig 0.13 与 `cargo-zigbuild` 0.25.1 交叉链接，`--target aarch64-unknown-linux-gnu.2.23` 要求所需的 glibc 符号版本不高于 2.23。该构建同时使用上文的 FUI `vendor/x11rb` 补丁，以兼容只有旧 libxcb 的系统（例如麒麟 V4）。在 `crates/` 目录、已安装 Zig 0.13 与 `cargo-zigbuild` 0.25.1 且已添加 `aarch64-unknown-linux-gnu` 目标时，可本地复现：

```bash
rustup target add aarch64-unknown-linux-gnu
cargo zigbuild --release -p fuly-burn-fui --locked --target aarch64-unknown-linux-gnu.2.23
```

产物位于 `crates/target/aarch64-unknown-linux-gnu/release/fuly-burn`。CI 在打包前用 `readelf` 核对 AArch64 架构，并断言所有 `GLIBC_*` 符号版本不高于 2.23。这只是构建与加载兼容性检查，未在 ARM64 设备或旧发行版上实际运行本应用。

Linux 跑测试需要系统字体 `fonts-dejavu-core fonts-noto-cjk fonts-noto-color-emoji`；实际启动还需要图形会话（X11 下依赖桌面自带的 Xlib / libxcb / Xcursor / XInput2 / xkbcommon-x11）。细节见 FUI 的 `docs/building.md`。

## 本地开发

在 `crates/` 目录执行：

```powershell
cargo dev
```

`fuly-burn-dev` 会构建调试版 `fuly-burn-fui` 并启动；之后保存本仓库界面/内核源码或同级 FUI 的 `crates/*/src` 改动，会等写入稳定后增量重建并重启调试窗口。它不是进程内热补丁：重启后已选文件、设置草稿等界面状态不会保留。关闭应用窗口或按 Ctrl+C 结束监听。等价命令为 `cargo run --package fuly-burn-dev`（同样在 `crates/` 目录下）。该工具只用于本地开发，不进入 release 产物。

`fuly-burn-dev` 会把构建子进程和调试版的 `TEMP`、`TMP`、`TMPDIR` 指向 Cargo 目标目录（默认 `crates/target`）内的 `dev-tmp`；`crates/.cargo/config.toml` 也把工作区 rustc 的临时目录指向 `crates/target`。系统临时目录不可写时无需手动重定向。

## 持续集成

`.github/workflows/build.yml`（原生 Rust 构建）在推送 `main`、带 `v*` 标签、拉取请求或手动触发时运行。常规矩阵在 `windows-latest` 与 `ubuntu-22.04` 上分别构建 Windows x64 单文件便携版与 Linux x64，并执行格式化检查、Clippy、测试、release 构建与打包；Linux ARM64 单独在 `ubuntu-22.04` 上以 Zig 0.13 + `cargo-zigbuild` 0.25.1 交叉链接到 `aarch64-unknown-linux-gnu.2.23`，打包前用 `readelf` 核对 AArch64 架构并断言所需的 `GLIBC_*` 符号版本不高于 2.23；另行在 `windows-latest` 上执行 Windows 7 x64 实验兼容构建（nightly + `build-std` + 静态 CRT + 导入表检查）。工作流成功后可从 Actions 的 Artifacts 下载：

| Artifact | 压缩包内文件 | 说明 |
|---|---|---|
| `fuly-burn-windows-x64-portable` | `fuly-burn-windows-x64-portable.zip` → `fuly-burn.exe` | Windows x64 单文件便携版，解压即可运行，无需安装；常规构建面向现代 Windows，不是 Windows 7 兼容版 |
| `fuly-burn-windows-x64-win7` | `fuly-burn-windows-x64-win7.zip` → `fuly-burn.exe` | Windows 7 x64 实验兼容版（`win7-compat` 特性、静态 CRT、导入表核验）；未在真实 Windows 7 上验证 |
| `fuly-burn-linux-x64` | `fuly-burn-linux-x64.tar.gz` → `fuly-burn` | Linux x64 可执行文件，在 Ubuntu 22.04 构建，最高需要 glibc 2.35；含旧 libxcb 兼容补丁 |
| `fuly-burn-linux-arm64` | `fuly-burn-linux-arm64.tar.gz` → `fuly-burn` | Linux ARM64 可执行文件，在 Ubuntu 22.04 上以 glibc 2.23 为基线交叉链接，打包前用 `readelf` 断言不高于 glibc 2.23；含旧 libxcb 兼容补丁 |

FUI（`ifui/fui`）为公开仓库，工作流直接使用内置的 `GITHUB_TOKEN` 检出，不需要额外 secret；检出提交由工作流里的 `FUI_REF` 固定。2026-12-25 的 [run 51801504152](https://github.com/ifui/fuly-burn/actions/runs/51801504152)（提交 `4c158a7`）四个 job 全部通过：`build (windows-x64-portable)`、`build (linux-x64)` 与 `build (linux-arm64, glibc 2.23)` 完成各自门禁、release 构建与打包，`build (windows-x64-win7)` 完成 nightly release 构建、导入表检查与打包，并生成上表四个 artifact。已下载并核对产物：Windows 两个压缩包各只含一个 `fuly-burn.exe`，Linux 两个压缩包各只含一个 `fuly-burn`；Linux ARM64 为 stripped ELF64 AArch64 PIE，`readelf --version-info` 显示它只引用 `GLIBC_2.17` 与 `GLIBC_2.18` 符号（最高需要 glibc 2.18，在 2.23 上限之内），Linux x64 仍为 x86-64、最高需要 glibc 2.35；Win7 产物导入表只含旧版系统 DLL。当前不产出 MSI / deb / AppImage 安装包，Linux 打包模板尚未接入构建流程。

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
