# fuly刻录

轻量跨平台光盘刻录工具。Windows 与 Linux 共用 Rust 业务内核，桌面界面基于 FUI（CPU 自绘的 Rust 原生 UI 栈）——不再依赖 WebView、Tauri、Node 或 GPU。

> **状态**：0.7.0 是 FUI 原生界面的开发版本。GitHub Actions 为 Windows x64 提供单文件便携版与 cargo-packager / NSIS 安装版（均未签名；便携版与安装后的应用以普通用户权限启动，不内嵌强制提权清单；按计算机安装的 NSIS 安装器只在安装阶段请求管理员授权），为 Linux x64（需 glibc ≥ 2.35）与 Linux ARM64（需 glibc ≥ 2.23）提供解压即用的便携包（另含可选的应用菜单与图标注册脚本），并额外构建 Windows 7 x64 实验兼容版；Windows x64 常规版已完成本机 `fmt` / `clippy` / 无窗口交互测试 / release 构建。界面已收敛为近白画布、单层白色主面板、发丝描边与参考图主蓝 `#0066CC` 的扁平风格，含自绘标题栏与窗口按钮、线性图标、浅色/深色主题，并提供 `cargo dev` 本地开发监听。主界面会常驻显示原光盘内容，写入选项与界面主题偏好会恢复上次操作。真实刻录机、真实光盘读写与真实桌面的物理键鼠交互尚未验证；Linux ARM64 产物还没有在对应设备上运行验证；Windows 7 兼容版已收到真实启动反馈，并修复了默认 Windows PowerShell 2.0 下的 IMAPI2 探测失败，修复后的真机复测仍待完成。

## 功能

- **CD / DVD / 蓝光** 数据刻录，ISO9660 / Joliet / UDF 文件系统
- **续刻**：默认勾选。空白盘自动走首次写入，已有数据的盘追加新会话，原内容保留
- **光盘状态识别**：空白 / 可续刻 / 已封盘，跨平台统一判定口径；识别盘上原有文件系统
- **日期归档**：可按设置把新内容放进当天的日期文件夹，默认从 `122301` 这种“日期 + 两位编号”起步，后续依次 `122302`、`122303`…，也可关闭或修改格式
- **快捷选项**：右栏「待刻录」标题行在「清空」左侧提供「日期归档」「隐藏文件」两个复选框；日期归档切换即保存归档设置，隐藏选项随写入选项在开始刻录时保存
- **原有内容常驻**：带文件系统的光盘在右侧同时列出刻录内容与光盘根目录已有文件；两个区域各自滚动，原有内容区最高约占右栏的三分之一。刻录设置里的「隐藏原有内容」让新会话不再带上原文件，数据仍保留在盘上。侧栏容量条用蓝色表示盘上原有占用、琥珀色表示本次新增，按叠加后的预计占用显示百分比并在预计超出时转红；底部摘要只显示待刻录项数与大小
- **刻录选项**：封盘、卷标、速度、完成后弹出、隐藏原有内容
- **界面主题**：默认「自动跟随」系统明暗，也可在「设置」中固定为「亮色」或「暗色」。打开设置时切换即时预览，取消恢复已保存偏好，点「保存」后立即应用并持久化，下次启动恢复
- **权限**：Windows 走 IMAPI2，应用与便携版默认以普通用户权限启动，不主动请求管理员授权；若系统对当前账户拒绝访问刻录机（例如 `0x80070005`），界面会在侧栏与底部显示错误原因，并建议以管理员身份运行、重新插拔后刷新。按计算机安装的 NSIS 安装器只在安装阶段请求管理员授权。Linux 非 root 可用，缺少设备权限时可在界面内点「授权」（`pkexec`）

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
- **Windows**：PowerShell + IMAPI2 COM（`MsftDiscMaster2` / `MsftDiscFormat2Data` / `IMAPI2FS`），脚本以 UTF-8 BOM 内嵌，无需额外依赖。IMAPI2 脚本兼容 Windows 7 自带的 Windows PowerShell 2.0（旧版回退到 .NET 3.5 的 `JavaScriptSerializer` 处理 JSON，新版本仍使用内置 cmdlet）。发布版使用 GUI 子系统，不创建控制台窗口，子进程也已隐藏控制台；可执行文件内嵌应用图标及 `fuly刻录` 版本资源。`release` 不内嵌 `requireAdministrator` 等执行级别清单，便携版与安装后的应用均以普通用户权限启动，不因启动本身弹出 UAC；`debug` / `dev` / 测试构建同样保持普通权限。Windows 能找到刻录设备但拒绝 IMAPI2 访问时，侧栏与底部提示仍会显示设备数量、访问被拒原因及以管理员身份运行、重新插拔后刷新的建议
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

Windows 构建时，`crates/fuly-burn-fui/build.rs` 会调用 `winresource` 将 `assets/icon.ico` 与版本元数据写入可执行文件，因此需要可用的 MSVC 工具链与 Windows SDK 资源编译器（`rc.exe`）。发布版启用 Windows GUI 子系统，不创建控制台窗口；带调试断言的开发构建仍保留控制台输出。`build.rs` 不写入执行级别或请求管理员权限的清单，普通权限启动不再因整窗口提权而受完整性隔离；该构建步骤不涉及 Linux 产物。

### Windows x64 安装器（cargo-packager / NSIS）

先按上文在 `crates/` 构建 release 可执行文件，并安装固定版本的 `cargo-packager`（`0.11.8`）：

```powershell
cargo install cargo-packager --version 0.11.8 --locked
```

再在仓库根目录执行：

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\crates\fuly-burn-fui\packaging\windows\build-installer.ps1
```

脚本读取 `crates/Cargo.toml` 的唯一版本号，调用 `cargo-packager --release --packages fuly-burn-fui --formats nsis`，由 cargo-packager 0.11.8 管理的 NSIS 模板生成安装器并复制到 `dist\fuly-burn-windows-x64-setup.exe`；可用 `-Packager` 指定固定版本的可执行文件、用 `-OutputDir` 指定输出目录。NSIS 编译器由 cargo-packager 解析/获取，本机构建使用的模板生成的是 `Nullsoft Install System v3.09` 安装器。写入前若发现输出目录继承了 Low/Untrusted 完整性标签，脚本会先把该输出目录树恢复为 Medium，并在打包后核对安装器不再带低完整性标签。

安装设置位于 `crates/fuly-burn-fui/Cargo.toml` 的 `[package.metadata.packager]` 与 `[package.metadata.packager.nsis]`：使用简体中文界面、LZMA 压缩与应用图标，并以 `installMode = "perMachine"` 按计算机安装到程序目录、写入 HKLM 卸载信息、创建所有用户的开始菜单快捷方式。安装器外层使用 `highestAvailable` 清单，管理员账户启动安装时会先请求一次 UAC；cargo-packager 0.11.8 的默认模板会在提升后的安装器进程里运行完成页勾选的应用启动（静默安装带 `/R` 时同理），因此这次由安装器发起的启动可能沿用安装器令牌；安装完成后从开始菜单、桌面快捷方式或直接双击 exe 启动，则恢复为普通用户权限。安装器只负责安装，应用本体不内嵌 `requireAdministrator`，不会因为父进程为普通权限而报 `CreateProcess` 失败、错误代码 740（`ERROR_ELEVATION_REQUIRED`）。

`preinstall-section` 额外处理 2026-12-26 早先开发版的按用户 Inno Setup 残留：若固定路径 `%LOCALAPPDATA%\Programs\fuly-burn\unins000.exe` 存在，安装前会结束旧的 `fuly-burn.exe`、调用旧卸载器静默移除旧副本与快捷方式，然后再安装；不会删除 `%APPDATA%\fuly-burn` 中的用户配置。早期开发版曾让应用本体也请求管理员权限，现已撤销：安装器与应用的权限职责不同，只有前者在安装阶段提权。若便携版或安装后的程序仍被 SmartScreen 拦截，那是因为发布产物尚未做受信任的 Authenticode 签名；这与安装器的提权清单、Low 完整性目录问题无关。

### Windows Authenticode 代码签名（可选，发布前推荐）

仓库不包含代码签名证书、私钥或密码；未配置签名时，便携版、安装器与 Windows 7 兼容版保持未签名。`crates/fuly-burn-fui/packaging/windows/sign-artifact.ps1` 使用 Windows SDK 的 `signtool.exe` 为单个 PE 文件添加 SHA-256 Authenticode 签名与 RFC 3161 时间戳，并校验签名者指纹、证书链状态与时间戳。发布时顺序是：先签 `fuly-burn.exe`，再上传该已签名的 exe 并用它构建安装器，最后签 `fuly-burn-windows-x64-setup.exe`。

使用导出为 PFX 的代码签名证书（密码仅在本机会话或 CI secret 中提供，不要写进命令历史、脚本或仓库）：

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\crates\fuly-burn-fui\packaging\windows\sign-artifact.ps1 `
  -Path .\crates\target\release\fuly-burn.exe `
  -PfxPath D:\secure\fuly-burn-codesign.pfx
```

脚本从 `WINDOWS_CODESIGN_PFX_PASSWORD` 环境变量读取 PFX 密码（也可用 `-PfxPassword` 显式传入）；导入到 `Cert:\CurrentUser\My` 的临时证书会在结束时移除。若签名证书已安装在 `CurrentUser\My` 或 `LocalMachine\My` 且私钥可访问，可改用 `-CertificateThumbprint <40 位 SHA-1 指纹>`（硬件令牌/HSM 可能要求 PIN）。可选 `-TimestampUrl` 修改 RFC 3161 时间戳地址；`-AllowUntrustedTest` 仅用于本地自签测试，正式发布不得使用，自签名证书不能解决 SmartScreen 警告。

GitHub Actions 可配置两个仓库 secret：`WINDOWS_CODESIGN_PFX_BASE64`（PFX 文件的 Base64）与 `WINDOWS_CODESIGN_PFX_PASSWORD`。在仓库 `Settings → Secrets and variables → Actions` 中添加；生成 Base64 可执行 `[Convert]::ToBase64String([IO.File]::ReadAllBytes('D:\secure\fuly-burn-codesign.pfx'))`，不要把输出写入日志。配置后，`main` / `v*` 的非 PR 运行会依次签 Windows x64 release exe、构建并签安装器、签 Windows 7 兼容 exe；未配置时记录跳过并继续生成未签名产物，PR 不执行签名步骤。现代公开受信任代码签名证书的私钥通常须存放在 HSM/云服务且不能导出为 PFX；若 CA 不提供可导出 PFX，应接入该 CA 的云签名服务，或在可访问已安装证书的环境中用 `-CertificateThumbprint`。受信任签名只证明发布者身份与文件完整性，SmartScreen 声誉仍取决于证书类型与发布者历史；签名不会改变可执行文件所在目录的完整性标签，也不能解决从 Low/Untrusted 目录启动时无法写入 `%TEMP%` 的问题，因此仍需保证产物目录为 Medium。

### Windows 7 x64 实验兼容版

常规 `cargo build --release` 面向现代 Windows，依赖较新的系统 API，不能直接在 Windows 7 上运行。需要低版本兼容时，可以用 FUI 的 `win7-compat` 特性单独构建（需要 Rust nightly 的 `x86_64-win7-windows-msvc` 目标、`build-std` 与静态 CRT）：

```powershell
rustup toolchain install nightly-2026-12-23 --component rust-src
$env:RUSTFLAGS = '-C target-feature=+crt-static'
cargo +nightly-2026-12-23 build --release -p fuly-burn-fui --locked --target x86_64-win7-windows-msvc --features win7-compat -Z build-std=std,panic_abort
```

输出位于 `crates/target/x86_64-win7-windows-msvc/release/fuly-burn.exe`。该构建通过 `fuly-burn-fui` 的 `win7-compat` 特性启用 FUI 的兼容路径，并在工作区 `crates/Cargo.toml` 中用 `[patch.crates-io]` 指向同级 FUI 的 `vendor/windows-core` 补丁（让 COM 导入改为经 `ole32` 运行时解析）。CI 会核对产物导入表不出现 `combase.dll`、`GetPointerType`、`WaitOnAddress` 或 `ProcessPrng`。内嵌的 IMAPI2 脚本兼容 Windows 7 自带的 Windows PowerShell 2.0，不再依赖 PowerShell 3.0 才有的 `[ordered]`、`ConvertTo-Json` / `ConvertFrom-Json` 与 `Get-Content -Raw`。这是实验性兼容版本：据真实 Windows 7 启动反馈修复了默认 PowerShell 2.0 下的 `IMAPI2 探测失败`，修复后尚未在真实 Windows 7 上复测；也未验证 Windows 7 下的输入法、剪贴板、拖放与弹窗行为。

### Linux ARM64（glibc 2.23 基线）

Linux ARM64 产物在 Ubuntu 22.04 x86_64 上用 Zig 0.13 与 `cargo-zigbuild` 0.25.1 交叉链接，`--target aarch64-unknown-linux-gnu.2.23` 要求所需的 glibc 符号版本不高于 2.23。该构建同时使用上文的 FUI `vendor/x11rb` 补丁，以兼容只有旧 libxcb 的系统（例如麒麟 V4）。在 `crates/` 目录、已安装 Zig 0.13 与 `cargo-zigbuild` 0.25.1 且已添加 `aarch64-unknown-linux-gnu` 目标时，可本地复现：

```bash
rustup target add aarch64-unknown-linux-gnu
cargo zigbuild --release -p fuly-burn-fui --locked --target aarch64-unknown-linux-gnu.2.23
```

产物位于 `crates/target/aarch64-unknown-linux-gnu/release/fuly-burn`。CI 在打包前用 `readelf` 核对 AArch64 架构，并断言所有 `GLIBC_*` 符号版本不高于 2.23。这只是构建与加载兼容性检查，未在 ARM64 设备或旧发行版上实际运行本应用。

### Linux 便携包（x64 / ARM64）

两个 Linux artifact 下载后都只有一个 zip，里面直接是便携包的 `fuly-burn`、两个脚本与 `share/` 图标目录，不再套第二层 `.tar.gz`。不需要 root，不必安装 deb 或 AppImage，也不必先运行安装脚本。把 Actions 下载的 zip 解压一次后先补上可执行位，再直接启动（以 ARM64 为例，x64 将文件名换为 `fuly-burn-linux-x64.zip`）：

```bash
unzip fuly-burn-linux-arm64.zip -d fuly-burn-linux-arm64
chmod u+x fuly-burn-linux-arm64/fuly-burn
./fuly-burn-linux-arm64/fuly-burn
```

GitHub Actions 的 artifact zip 由服务端重新生成，不保留 Unix 可执行位，因此解压后需要一次 `chmod`；本地 `package-portable.sh` 生成的 `.tar.gz` 仍保留权限。zip 内还有 `install-desktop.sh`、`uninstall-desktop.sh` 与 `share/icons/hicolor/<尺寸>x<尺寸>/apps/com.fu.fuly-burn.png`（16 / 24 / 32 / 48 / 64 / 128 / 256 / 512）。直接运行可执行文件不会写入桌面入口。若希望在应用菜单里看到「fuly刻录」的图标并从菜单启动，在解压目录执行一次（普通用户即可，不复制可执行文件）：

```bash
sh install-desktop.sh
```

脚本只写当前用户的 `$XDG_DATA_HOME/applications/com.fu.fuly-burn.desktop` 与 `$XDG_DATA_HOME/icons/hicolor/`（默认 `~/.local/share`）；从 artifact zip 解压时若程序丢了执行位，脚本会为它补上 `u+x`。`Exec` 指向解压目录中当前可执行文件的绝对路径，`Icon`、`StartupWMClass` 与窗口的 app_id `com.fu.fuly-burn` 一致，以兼顾 X11 与 Wayland 的图标匹配。之后可以从应用菜单搜索「fuly刻录」。若移动或重命名了解压目录，需在新位置重新运行 `sh install-desktop.sh`（本地 `.tar.gz` 解压后可直接运行 `./install-desktop.sh`）。`sh uninstall-desktop.sh` 只移除当前用户的应用入口和图标，不删除可执行文件与用户配置。这些脚本不注册 udev / sudoers 等系统级特权，也不安装 `fuly-helper`。

工作流的 Linux x64 与 Linux ARM64 打包步骤共用 `crates/fuly-burn-fui/packaging/linux/package-portable.sh`，随后用 `verify-portable.sh` 解压到带空格和特殊字符的临时路径，检查 `Exec` 参数转义、8 个图标、重复安装与卸载清理，并在系统有 `gio` 时实际启动假程序确认路径准确还原。该自检不等于桌面环境验收：安装后的菜单/任务栏图标显示尚未在真实 ARM64 或 X11/Wayland 桌面会话中目视验证。

Linux 跑测试需要系统字体 `fonts-dejavu-core fonts-noto-cjk fonts-noto-color-emoji`；实际启动还需要图形会话（X11 下依赖桌面自带的 Xlib / libxcb / Xcursor / XInput2 / xkbcommon-x11）。细节见 FUI 的 `docs/building.md`。

## 本地开发

在 `crates/` 目录执行：

```powershell
cargo dev
```

`fuly-burn-dev` 会构建调试版 `fuly-burn-fui` 并启动；之后保存本仓库界面/内核源码或同级 FUI 的 `crates/*/src` 改动，会等写入稳定后增量重建并重启调试窗口。它不是进程内热补丁：重启后已选文件、设置草稿等界面状态不会保留。关闭应用窗口或按 Ctrl+C 结束监听。等价命令为 `cargo run --package fuly-burn-dev`（同样在 `crates/` 目录下）。该工具只用于本地开发，不进入 release 产物。

`fuly-burn-dev` 会把构建子进程和调试版的 `TEMP`、`TMP`、`TMPDIR` 指向 Cargo 目标目录（默认 `crates/target`）内的 `dev-tmp`；`crates/.cargo/config.toml` 也把工作区 rustc 的临时目录指向 `crates/target`。系统临时目录不可写时无需手动重定向。

## 持续集成

`.github/workflows/build.yml`（原生 Rust 构建）在推送 `main`、带 `v*` 标签、拉取请求或手动触发时运行。常规矩阵在 `windows-latest` 与 `ubuntu-22.04` 上分别构建 Windows x64 单文件便携版、cargo-packager / NSIS x64 安装器与 Linux x64，并执行格式化检查、Clippy、测试、release 构建与打包；Linux ARM64 单独在 `ubuntu-22.04` 上以 Zig 0.13 + `cargo-zigbuild` 0.25.1 交叉链接到 `aarch64-unknown-linux-gnu.2.23`，打包前用 `readelf` 核对 AArch64 架构并断言所需的 `GLIBC_*` 符号版本不高于 2.23；另行在 `windows-latest` 上执行 Windows 7 x64 实验兼容构建（nightly + `build-std` + 静态 CRT + 导入表检查）。Windows job 安装固定版本 `cargo-packager 0.11.8`，再调用 `build-installer.ps1` 生成 NSIS 安装器。两个 Linux job 都用 `package-portable.sh` 生成中间 `.tar.gz` 并运行 `verify-portable.sh` 自检，随后把便携包解压到 staging 目录；上传 artifact 时 Windows 直接上传 exe，Linux 上传已解开的目录内容。Actions 生成的下载 zip 解压一次即可得到下表中的文件，不再包含内层 zip 或 tar.gz。工作流成功后可从 Actions 的 Artifacts 下载：

| Artifact | 解压一次后的内容 | 说明 |
|---|---|---|
| `fuly-burn-windows-x64-portable` | `fuly-burn.exe` | Windows x64 单文件便携版，解压即可以普通用户权限运行，无需安装、不强制请求管理员授权；常规构建面向现代 Windows，不是 Windows 7 兼容版；配置签名 secrets 后 exe 已签名 |
| `fuly-burn-windows-x64-installer` | `fuly-burn-windows-x64-setup.exe` | Windows x64 cargo-packager / NSIS 安装器，按计算机安装并创建所有用户的开始菜单与卸载入口，仅在安装阶段请求管理员授权；应用本体与便携版使用同一 release 可执行文件，以普通用户权限启动，若 IMAPI2 拒绝访问则显示可操作错误；配置签名 secrets 后本体与安装器均已签名 |
| `fuly-burn-windows-x64-win7` | `fuly-burn.exe` | Windows 7 x64 实验兼容版（`win7-compat` 特性、静态 CRT、导入表核验）；未在真实 Windows 7 上验证；配置签名 secrets 后 exe 已签名 |
| `fuly-burn-linux-x64` | `fuly-burn`、`install-desktop.sh`、`uninstall-desktop.sh`、`share/icons/hicolor/…` | Linux x64 便携包，解压一次后可运行；artifact zip 不保留执行位，先 `chmod u+x fuly-burn` 或运行 `sh install-desktop.sh`（会补执行位并注册菜单/图标）；在 Ubuntu 22.04 构建，最高需要 glibc 2.35；含旧 libxcb 兼容补丁 |
| `fuly-burn-linux-arm64` | `fuly-burn`、`install-desktop.sh`、`uninstall-desktop.sh`、`share/icons/hicolor/…` | Linux ARM64 便携包，解压一次后可运行；artifact zip 不保留执行位，先 `chmod u+x fuly-burn` 或运行 `sh install-desktop.sh`（会补执行位并注册菜单/图标）；在 Ubuntu 22.04 上以 glibc 2.23 为基线交叉链接，打包前用 `readelf` 断言不高于 glibc 2.23；含旧 libxcb 兼容补丁 |

FUI（`ifui/fui`）为公开仓库，工作流直接使用内置的 `GITHUB_TOKEN` 检出，不需要额外 secret；检出提交由工作流里的 `FUI_REF` 固定。代码签名 secrets 是可选的，未配置不影响构建。2026-12-25 的 [run 51801504152](https://github.com/ifui/fuly-burn/actions/runs/51801504152)（提交 `4c158a7`）四个 job 全部通过：`build (windows-x64-portable)`、`build (linux-x64)` 与 `build (linux-arm64, glibc 2.23)` 完成各自门禁、release 构建与打包，`build (windows-x64-win7)` 完成 nightly release 构建、导入表检查与打包，并生成当时四个 artifact（Windows 安装器在该次运行之后加入）。当时下载并核对的产物：Windows 两个压缩包各只含一个 `fuly-burn.exe`，Linux 两个压缩包各只含一个 `fuly-burn`；Linux ARM64 为 stripped ELF64 AArch64 PIE，`readelf --version-info` 显示它只引用 `GLIBC_2.17` 与 `GLIBC_2.18` 符号（最高需要 glibc 2.18，在 2.23 上限之内），Linux x64 仍为 x86-64、最高需要 glibc 2.35；Win7 产物导入表只含旧版系统 DLL。当前 Windows 另有 cargo-packager / NSIS x64 安装器（`.exe`），但不产出 MSI、Linux deb 或 AppImage；Linux 便携包现已包含可选桌面集成脚本与图标（工作流内自检，尚未在 GitHub Actions 重跑，也未在真实 ARM64 桌面目视验证），系统级特权助手与 udev/sudoers 模板仍未接入构建流程。2026-12-26 的安装器迁移、应用恢复普通权限启动与可选 Authenticode 签名步骤仅在本地验证，尚未在 GitHub Actions 重跑；Actions artifact 改为单层 zip 的调整也尚未在 GitHub Actions 重跑。

## 版本号

版本号唯一来源是 `crates/Cargo.toml` 的 `[workspace.package] version`，`fuly-burn-core`、`fuly-burn-fui`、`fuly-burn-dev` 三个 crate 都使用 `version.workspace = true`。界面显示的版本号来自 crate 版本的编译期常量。旧的 `package.json` 与 `npm run bump` 脚本已随 Tauri 外壳删除。改版本后需同步 `crates/Cargo.lock`、[CHANGELOG.md](CHANGELOG.md) 并重新跑上面的检查。

## 目录结构

```
crates/fuly-burn-core/          # 业务内核：设备/光盘探测、暂存归档、Linux/Windows 刻录、权限
crates/fuly-burn-fui/           # FUI 原生界面（app / view / theme / archive / settings / format）与入口
crates/fuly-burn-dev/           # 本地开发监听：保存后增量重建并重启（cargo dev）
crates/fuly-burn-fui/packaging/ # Linux 便携包脚本、图标与特权模板；Windows 的 cargo-packager 包装脚本与可选签名脚本
crates/fuly-burn-fui/assets/    # 应用图标
.github/workflows/build.yml     # 原生 Rust 构建工作流
```

## 说明

- 刻录后“隐藏”的原盘上已有文件只是在新会话中不再显示，数据物理上仍留在盘上（光盘特性）
- Linux 首次使用若无设备权限，界面内点「授权」即可（`pkexec`）
- Linux 便携包默认解压即用；`install-desktop.sh` 只注册当前用户的应用入口与图标，不复制程序、不需要 root。系统级特权助手模板（`fuly-helper`、udev/sudoers 等）尚未接入打包流程，接入前需要手工部署并按模板校正权限
- Windows 应用与便携版默认以普通用户权限启动，不内嵌强制提权清单；安装器只在安装阶段请求管理员授权。IMAPI2 是否允许当前账户打开刻录机取决于系统、驱动与安全策略，界面会区分“未发现设备”和“找到设备但访问被拒”。本机 2026-12-26 的普通权限复核中，先用旧版 Tauri 0.6.0 便携版启动也只能显示“未发现刻录机”，当前 FUI 版则能显示两台刻录机及 `0x80070005` 拒绝原因并建议以管理员身份运行，但两者都没有在普通权限下成功访问本机刻录机。需要排查权限时，可退出应用后右键可执行文件选择“以管理员身份运行”；管理员模式下的真实设备识别、刻录、擦除与封盘仍未经本轮验证
- 本机生成的便携版与安装器目前没有受信任的 Authenticode 代码签名，从互联网下载后 Microsoft Defender SmartScreen 仍可能显示“Windows 已保护你的电脑”。请确认文件来源与 SHA-256 后选择是否运行；正式分发前发布方需配置公开可信的代码签名证书，按上文签署 release exe 与安装器，不能使用自签名证书冒充受信任发布者。即使配置了受信任签名，SmartScreen 声誉也可能需要时间积累
- 旧 Tauri/Vue 前端与 WebKit 运行时适配线已在 2026-12-24 删除，需要回看时使用 Git 历史
