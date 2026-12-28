# fuly刻录

轻量跨平台光盘刻录工具。Windows 与 Linux 共用 Rust 业务内核，桌面界面基于 FUI（CPU 自绘的 Rust 原生 UI 栈）——不再依赖 WebView、Tauri、Node 或 GPU。

> **状态**：0.7.0 是 FUI 原生界面的开发版本。工作流为 Windows x64 提供单文件便携版与 cargo-packager / NSIS 安装版（均未签名；便携版与安装后的应用以普通用户权限启动，不内嵌强制提权清单；按计算机安装的 NSIS 安装器只在安装阶段请求管理员授权），为 Linux x64（需 glibc ≥ 2.35）与 Linux ARM64（需 glibc ≥ 2.23）分别配置 `.deb` 与 `.AppImage` 两种分发形式（内嵌应用菜单入口与 16–512px 图标，不再提供便携 tar 或安装/桌面集成脚本；`.deb` 安装时额外部署免密 sudoers 白名单、受限提权助手与 udev 规则，安装后读写光驱不再反复弹授权；`.AppImage` 不写系统目录，缺少权限时仍走界面内 `pkexec`），并额外构建 Windows 7 x64 实验兼容版；Windows x64 常规版已完成本机 `fmt` / `clippy` / 无窗口交互测试 / release 构建。界面已收敛为近白画布、单层白色主面板、发丝描边与参考图主蓝 `#0066CC` 的扁平风格，含自绘标题栏与窗口按钮、线性图标、浅色/深色主题，并提供 `cargo dev` 本地开发监听。主界面会常驻显示原光盘内容，写入选项与界面主题偏好会恢复上次操作；超长文件名在待刻录与光盘原有内容列表内单行省略，不再挤走底部「开始刻录」。真实刻录机、真实光盘读写与真实桌面的物理键鼠交互尚未验证；Linux x64 的 `.deb` / `.AppImage` 已在 WSL 上本地重打并检查 desktop 入口、首次启动复制桌面快捷方式以及 X11 窗口 `WM_CLASS` / `_NET_WM_ICON`；Linux ARM64 产物还没有在对应设备上运行验证，新的工作流尚未在 GitHub Actions 重跑，也未在麒麟等真实 ARM64 桌面目视验证菜单、启动器、任务栏或桌面图标；Windows 7 兼容版已收到真实启动反馈，并修复了默认 Windows PowerShell 2.0 下的 IMAPI2 探测失败，修复后的真机复测仍待完成。

## 功能

- **CD / DVD / 蓝光** 数据刻录，ISO9660 / Joliet / UDF 文件系统
- **续刻**：默认勾选。空白盘自动走首次写入，已有数据的盘追加新会话，原内容保留。续刻要求盘上已有可续写的 ISO9660 会话（Joliet 是它的扩展）；Linux 上 UDF-only 盘（例如由 Windows 直接格式化写入的盘）或读不出文件系统的盘会显示“不可续刻”并自动取消续刻：可擦写盘取消「续刻」后可擦除重刻，一次性盘需换空白盘。Linux 续刻若发现旧会话中的空目录与本次待写入项目同名（麒麟版 `genisoimage` 合并 UDF 时会崩溃），会在开始前提示改名或启用日期归档，不再等刻录工具以退出码 255 失败
- **光盘状态识别**：空白 / 可续刻 / 已封盘，跨平台统一判定口径；识别盘上原有文件系统
- **日期归档**：可按设置把新内容放进当天的日期文件夹，默认从 `122301` 这种“日期 + 两位编号”起步，后续依次 `122302`、`122303`…，也可关闭或修改格式
- **快捷选项**：右栏「待刻录」标题行在「清空」左侧提供「日期归档」「隐藏文件」两个复选框；日期归档切换即保存归档设置，隐藏选项随写入选项在开始刻录时保存
- **原有内容常驻**：带文件系统的光盘在右侧同时列出刻录内容与光盘根目录已有文件；两个区域各自滚动，原有内容区最高约占右栏的三分之一。刻录设置里的「隐藏原有内容」让新会话不再带上原文件，数据仍保留在盘上。侧栏容量条用蓝色表示盘上原有占用、琥珀色表示本次新增，按叠加后的预计占用显示百分比并在预计超出时转红；底部摘要只显示待刻录项数与大小
- **刻录选项**：封盘、卷标、速度、完成后弹出、隐藏原有内容
- **界面主题**：默认「自动跟随」系统明暗，也可在「设置」中固定为「亮色」或「暗色」。打开设置时切换即时预览，取消恢复已保存偏好，点「保存」后立即应用并持久化，下次启动恢复
- **权限**：Windows 走 IMAPI2，应用与便携版默认以普通用户权限启动，不主动请求管理员授权；若系统对当前账户拒绝访问刻录机（例如 `0x80070005`），界面会在侧栏与底部显示错误原因，并建议以管理员身份运行、重新插拔后刷新。按计算机安装的 NSIS 安装器只在安装阶段请求管理员授权。Linux 非 root 可用：安装 `.deb` 时会随安装管理员授权一次性部署 udev 光驱权限规则、受 sudoers 白名单约束的提权助手（`growisofs` / `dvd+rw-format` / `cdrecord` / `cdrskin` / `wodim` / 探测工具 / 擦盘参数与光驱挂载点卸载），之后无需管理员密码；`.AppImage` 或未部署上述配置时，缺少设备权限仍可在界面内点「授权」（`pkexec`）

归档设置与界面主题偏好保存在本机用户配置目录（Windows 为 `%APPDATA%`，Linux 为 `$XDG_CONFIG_HOME` 或 `~/.config`）下的 `fuly-burn/archive-settings.json` 与 `fuly-burn/appearance-settings.json`，只在用户点「保存」时写入；主题配置缺失或内容非法时回到「自动跟随」。写入选项保存在同一目录的 `fuly-burn/burn-options.json`，在开始刻录时记录，下次启动时恢复并校验。应用不联网、无遥测。

## 新盘刻录问题的修复

原 shell 脚本对所有盘统一使用 `growisofs -M`（续刻），空白盘必须用 `-Z`（写首个会话），导致新盘刻录失败。本项目按光盘状态自动选择模式：

| 光盘 | Linux | Windows |
|---|---|---|
| 空白盘 | `growisofs -Z` / `cdrecord -data`（不带 `-msinfo`） | IMAPI2 常规写入 |
| 已有数据 | `growisofs -M` / `cdrecord -msinfo` + `-C last,next` | `MultisessionInterfaces` + `ImportFileSystem` |
| 已封盘 | 明确报错，不写入 | 明确报错，不写入 |

Windows 端 IMAPI2 媒体状态按 MSDN 位定义判定（0x2 空白 / 0x10 已封 / 0x40+0x80 可续刻），并以扇区占用做兜底推断。

Linux 上 `growisofs -M` 只能续在 ISO9660 会话之后，对 UDF-only 或未识别文件系统的盘会在开始前说明“不可续刻”并给出下一步，而不再调用 `growisofs` 后以退出码 255 失败；`growisofs` 因生成镜像的 `genisoimage` 出错而退出（255）时，界面会提示展开日志查看 `genisoimage` 的具体报错。

## 平台实现

- **界面**：FUI 原生自绘窗口，自绘标题栏与控制按钮、左对齐设备列表、单层内容面板、平整弹窗与 FUI 淡入/淡出；同时提供无窗口 Harness 交互测试
- **Windows**：PowerShell + IMAPI2 COM（`MsftDiscMaster2` / `MsftDiscFormat2Data` / `IMAPI2FS`），脚本以 UTF-8 BOM 内嵌，无需额外依赖。IMAPI2 脚本兼容 Windows 7 自带的 Windows PowerShell 2.0：新版本仍使用内置 cmdlet；旧版写 JSON 时手工遍历哈希表与数组，避免 .NET 3.5 的 `JavaScriptSerializer` 遍历 `PSObject` 属性导致循环引用，读任务 JSON 仍回退到该序列化器，并把结果转成普通哈希表供脚本读取字段。发布版使用 GUI 子系统，不创建控制台窗口，子进程也已隐藏控制台；可执行文件内嵌应用图标及 `fuly刻录` 版本资源。`release` 不内嵌 `requireAdministrator` 等执行级别清单，便携版与安装后的应用均以普通用户权限启动，不因启动本身弹出 UAC；`debug` / `dev` / 测试构建同样保持普通权限。Windows 能找到刻录设备但拒绝 IMAPI2 访问时，侧栏与底部提示仍会显示设备数量、访问被拒原因及以管理员身份运行、重新插拔后刷新的建议
- **Linux**：非 root 运行。`.deb` 安装时由 `postinst` 部署并立即启用 udev 规则（`sr[0-9]*` → `MODE=0666`）、sudoers 白名单（精确到 `/usr/bin/growisofs` 等工具及 `xorriso` 擦盘参数）与受限助手 `/usr/lib/fuly-burn/fuly-helper`（只允许把 `/dev/srN` 授权给用户、卸载确由 `/dev/srN` 挂载的挂载点、只读列出 `/dev/srN` 的 UDF 目录树），安装后不再反复弹授权；`/etc/sudoers.d/50-fuly-burn` 可手动删除以撤销免密。`.AppImage` 不安装系统级文件，缺少权限时由界面通过 `pkexec` 授权。`growisofs`、`genisoimage`/`mkisofs`、`cdrecord`/`cdrskin`/`wodim`、`xorriso`（状态探测与文件列表，可选）、`dvd+rw-mediainfo`、`blkid`、`eject`、`udisks2` 等外部工具仍需系统提供，不会随 `.deb` / `.AppImage` 一起打包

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

输出位于 `crates/target/x86_64-win7-windows-msvc/release/fuly-burn.exe`。该构建通过 `fuly-burn-fui` 的 `win7-compat` 特性启用 FUI 的兼容路径，并在工作区 `crates/Cargo.toml` 中用 `[patch.crates-io]` 指向同级 FUI 的 `vendor/windows-core` 补丁（让 COM 导入改为经 `ole32` 运行时解析）。CI 会核对产物导入表不出现 `combase.dll`、`GetPointerType`、`WaitOnAddress` 或 `ProcessPrng`。内嵌的 IMAPI2 脚本兼容 Windows 7 自带的 Windows PowerShell 2.0，不再依赖 PowerShell 3.0 才有的 `[ordered]`、`ConvertTo-Json` / `ConvertFrom-Json` 与 `Get-Content -Raw`，旧版输出 JSON 也不使用会把 `PSObject` 属性序列化并报循环引用的 `JavaScriptSerializer.Serialize`，读任务时则把该序列化器的结果转成普通哈希表供字段访问。这是实验性兼容版本：据真实 Windows 7 启动反馈修复了默认 PowerShell 2.0 下的 `IMAPI2 探测失败` 与旧版 JSON 序列化循环引用，修复后尚未在真实 Windows 7 上复测；也未验证 Windows 7 下的输入法、剪贴板、拖放与弹窗行为。

### Linux ARM64（glibc 2.23 基线）

Linux ARM64 产物在 GitHub 的 `ubuntu-22.04-arm` 原生 ARM64 runner 上用 Zig 0.13 与 `cargo-zigbuild` 0.25.1 链接，`--target aarch64-unknown-linux-gnu.2.23` 要求所需的 glibc 符号版本不高于 2.23。该构建同时使用上文的 FUI `vendor/x11rb` 补丁，以兼容只有旧 libxcb 的系统（例如麒麟 V4）。使用原生 ARM64 runner 也是因为 `cargo-packager` 的 AppImage 工具链按目标架构运行，不支持在 x86_64 宿主上制作 ARM64 AppImage。在 ARM64 Linux 上安装 Zig 0.13 与 `cargo-zigbuild` 0.25.1、添加 `aarch64-unknown-linux-gnu` 目标后，可在 `crates/` 目录复现：

```bash
rustup target add aarch64-unknown-linux-gnu
cargo zigbuild --release -p fuly-burn-fui --locked --target aarch64-unknown-linux-gnu.2.23
```

产物位于 `crates/target/aarch64-unknown-linux-gnu/release/fuly-burn`。CI 在打包前用 `readelf` 核对 AArch64 架构，并断言所有 `GLIBC_*` 符号版本不高于 2.23。这只是构建与加载兼容性检查，未在 ARM64 设备或旧发行版上实际运行本应用。

### Linux 安装包（x64 / ARM64）

Linux x64 与 ARM64 各自产出 `.deb` 与 `.AppImage` 两种形式，统一由上游 `cargo-packager 0.11.8` 生成（与 Windows NSIS 安装器使用同一工具），仓库不再维护自研打包器或安装脚本。打包配置在 `crates/fuly-burn-fui/Cargo.toml` 的 `[package.metadata.packager]`；桌面入口模板是 `packaging/linux/fuly-burn.desktop.hbs`，图标来自 `packaging/linux/icons/hicolor/` 的 16–512 八种 PNG。两种包都内嵌同一份 release 可执行文件、`fuly-burn.desktop` 与完整图标集；`Exec=fuly-burn`、`Icon=fuly-burn`、`StartupWMClass=fuly-burn` 与 FUI 的窗口 `app_id` 一致。窗口还内嵌解码后的 128×128 PNG 图标，启动时由窗口系统设置，因此 AppImage 直接运行也有任务栏窗口图标。旧的 `.tar.gz` 便携包、自研 `fuly-burn-package` 与旧安装/桌面集成脚本已删除。因为 cargo-packager 0.11.8 不支持 deb 的 `postinst`/`postrm` 且不保留特权文件权限，`.deb` 生成后会由 `packaging/linux/finalize-deb.sh` 再注入 `fuly-helper`（0755 root:root）、`/etc/sudoers.d/50-fuly-burn`（0440）、`/usr/lib/udev/rules.d/70-fuly-burn.rules`（0644）与可执行维护者脚本，并重算 `md5sums` / `Installed-Size`；`.AppImage` 不包含这些系统级权限配置。

`.deb` 适合 Debian、Ubuntu 及使用 dpkg/apt 的衍生版。下载与架构对应的文件后执行：

```bash
sudo dpkg -i fuly-burn_<version>_amd64.deb   # Linux x64
sudo dpkg -i fuly-burn_<version>_arm64.deb   # Linux ARM64
```

若系统提示依赖未满足，可先补齐依赖再运行 `sudo dpkg -i ...`，或在支持 apt 的系统上执行 `sudo apt-get install -f`。`.deb` 把程序安装到 `/usr/bin/fuly-burn`，把菜单入口 `fuly-burn.desktop` 与八尺寸 `fuly-burn` 图标安装到 `/usr/share/applications/` 和 `/usr/share/icons/hicolor/`，并安装上述免密提权助手、sudoers 白名单与 udev 规则，不需要额外运行注册脚本。`postinst` 在安装时校验 sudoers、强制特权文件为 `root:root` 与安全权限（助手 0755、sudoers 0440），然后 `udevadm control --reload-rules` 并触发 `sr*` 设备重新应用权限；因此装完即可直接刻录，不必重启或每次输入管理员密码。`postrm` 在卸载/升级后同样重载 udev 规则，并在卸载时清理应用创建的桌面入口。安装后从 `/usr/bin/fuly-burn` 首次启动时还会把这份菜单入口复制到当前用户的桌面（按 `user-dirs.dirs` 解析，兼容 `~/桌面`，设为 0755 并尝试通过 `gio` 标记 `metadata::trusted`），然后写入 `~/.local/share/fuly-burn/desktop-shortcut` 一次标记；用户之后手动删除桌面图标不会被重新创建。卸载用 `sudo dpkg -r fuly-burn`，不会删除用户配置。包的 `Depends` 为 `libc6`、`sudo`，上列刻录外部工具与 `pkexec` 仍需系统自行提供。

`.AppImage` 无需安装，适合直接运行。以下载到的 x64 文件为例（ARM64 使用 `aarch64` 文件名）：

```bash
chmod u+x fuly-burn_<version>_x86_64.AppImage
./fuly-burn_<version>_x86_64.AppImage
```

GitHub Actions 下载的 artifact zip 不保留 Unix 可执行位，所以解压后需要一次 `chmod`；本地生成的 AppImage 已带执行位。AppImage 根目录内嵌 `.desktop`、`AppRun`、`.DirIcon` 与图标链接，并带有同一套八尺寸 `hicolor` 图标，不会向用户主目录写入脚本安装的入口。是否把运行过的 AppImage 自动加入应用菜单、生成桌面快捷方式或调用其文件图标，由桌面环境或 AppImage 集成工具决定；包本身不自动创建桌面快捷方式。例如，只把 AppImage 文件放在目录中时，GIO 仍把它识别为通用的 `application/vnd.appimage` 图标，不会因为内嵌 `.DirIcon` 就自动显示应用自己的文件图标。如果系统缺少可用的 FUSE2，可尝试 `APPIMAGE_EXTRACT_AND_RUN=1 ./fuly-burn_<version>_x86_64.AppImage`。AppImage 内的 desktop 入口、图标与窗口 `app_id` 已对齐，直接运行时的 128×128 窗口图标已在本机 X11 下核对；但真实麒麟 V10 ARM64 等桌面上的应用菜单、任务栏、文件图标与启动器显示仍未经目视验证。

在 Linux 上可本地构建安装包：先在 `crates/` 执行上文的 `cargo build --release -p fuly-burn-fui --locked`，安装 `cargo install cargo-packager --version 0.11.8 --locked`，然后在同一目录运行：

```bash
cargo packager --release --packages fuly-burn-fui \
  --formats deb,appimage --out-dir ../dist
sh fuly-burn-fui/packaging/linux/finalize-deb.sh ../dist/fuly-burn_*.deb
```

`finalize-deb.sh` 需要系统有 `dpkg-deb`，会就地改写该 `.deb`；`.AppImage` 无需此步。ARM64 使用上文的 `cargo zigbuild --target aarch64-unknown-linux-gnu.2.23`，再在 ARM64 Linux 上用 `cargo packager ... --target aarch64-unknown-linux-gnu --out-dir ../dist` 生成，同样对该 `.deb` 运行 `finalize-deb.sh`。`cargo-packager` 的 AppImage 工具链按宿主/目标架构执行，不能在 x86_64 机器上直接替 ARM64 打包。首次生成 AppImage 会下载对应架构的工具到 `~/.cache/.cargo-packager`，需要网络与 `mksquashfs`（`squashfs-tools`）；CI 还用 `desktop-file-utils` 校验 `.deb` 内的 desktop 入口。上游 0.11.8 首次下载的 AppRun 与脚本权限为 `0764`，当前 appimagetool 会拒绝；本地可在第一次构建失败后执行 `chmod -R a+rX ~/.cache/.cargo-packager`，删除输出目录并重跑同一命令（CI 已自动处理）。若在线下载 AppImage type2 runtime 失败或卡住，可先下载对应架构的 runtime，再在运行 `cargo packager` 时设置 `APPIMAGETOOL_RUNTIME_FILE=/path/to/runtime`；该环境变量由上游 appimagetool 读取。用户运行安装包或 AppImage 不需要这些打包工具，也不需要安装脚本。

Linux 跑测试需要系统字体 `fonts-dejavu-core fonts-noto-cjk fonts-noto-color-emoji`；实际启动还需要图形会话（X11 下依赖桌面自带的 Xlib / libxcb / Xcursor / XInput2 / xkbcommon-x11）。细节见 FUI 的 `docs/building.md`。

## 本地开发

在 `crates/` 目录执行：

```powershell
cargo dev
```

`fuly-burn-dev` 会构建调试版 `fuly-burn-fui` 并启动；之后保存本仓库界面/内核源码或同级 FUI 的 `crates/*/src` 改动，会等写入稳定后增量重建并重启调试窗口。它不是进程内热补丁：重启后已选文件、设置草稿等界面状态不会保留。关闭应用窗口或按 Ctrl+C 结束监听。等价命令为 `cargo run --package fuly-burn-dev`（同样在 `crates/` 目录下）。该工具只用于本地开发，不进入 release 产物。

`fuly-burn-dev` 会把构建子进程和调试版的 `TEMP`、`TMP`、`TMPDIR` 指向 Cargo 目标目录（默认 `crates/target`）内的 `dev-tmp`；`crates/.cargo/config.toml` 也把工作区 rustc 的临时目录指向 `crates/target`。系统临时目录不可写时无需手动重定向。

## 持续集成

`.github/workflows/build.yml`（原生 Rust 构建）在推送 `main`、带 `v*` 标签、拉取请求或手动触发时运行。常规矩阵在 `windows-latest` 与 `ubuntu-22.04` 上分别构建 Windows x64 便携版、cargo-packager / NSIS x64 安装器与 Linux x64，并执行格式化检查、Clippy、测试、release 构建与打包；Linux ARM64 单独在 `ubuntu-22.04-arm` 原生 ARM64 runner 上用 Zig 0.13 + `cargo-zigbuild` 0.25.1 链接到 `aarch64-unknown-linux-gnu.2.23`，打包前用 `readelf` 核对 AArch64 架构并断言所需的 `GLIBC_*` 符号版本不高于 2.23；另行在 `windows-latest` 上执行 Windows 7 x64 实验兼容构建（nightly + `build-std` + 静态 CRT + 导入表检查）。三个构建 job 都安装固定版本 `cargo-packager 0.11.8`；Windows 调用 `build-installer.ps1` 生成 NSIS 安装器，两个 Linux job 用 `cargo packager` 生成同架构的 `.deb` 与 `.AppImage`，再对 `.deb` 运行 `finalize-deb.sh` 注入免密助手、sudoers/udev 与维护者脚本，并校验包内容、文件权限/属主、`Depends` 与 desktop 入口，上传这两种单文件产物，不再生成或上传便携 tar/staging 目录。Actions 生成的下载 zip 解压一次即可得到下表中的文件，不再包含内层 zip 或 tar.gz。工作流成功后可从 Actions 的 Artifacts 下载：

| Artifact | 解压一次后的内容 | 说明 |
|---|---|---|
| `fuly-burn-windows-x64-portable` | `fuly-burn.exe` | Windows x64 单文件便携版，解压即可以普通用户权限运行，无需安装、不强制请求管理员授权；常规构建面向现代 Windows，不是 Windows 7 兼容版；配置签名 secrets 后 exe 已签名 |
| `fuly-burn-windows-x64-installer` | `fuly-burn-windows-x64-setup.exe` | Windows x64 cargo-packager / NSIS 安装器，按计算机安装并创建所有用户的开始菜单与卸载入口，仅在安装阶段请求管理员授权；应用本体与便携版使用同一 release 可执行文件，以普通用户权限启动，若 IMAPI2 拒绝访问则显示可操作错误；配置签名 secrets 后本体与安装器均已签名 |
| `fuly-burn-windows-x64-win7` | `fuly-burn.exe` | Windows 7 x64 实验兼容版（`win7-compat` 特性、静态 CRT、导入表核验）；未在真实 Windows 7 上验证；配置签名 secrets 后 exe 已签名 |
| `fuly-burn-linux-x64-deb` | `fuly-burn_<version>_amd64.deb` | cargo-packager 生成并经 `finalize-deb.sh` 注入的 Linux x64 安装包，用 `sudo dpkg -i` 安装到 `/usr/bin`、`/usr/share/applications` 和 `/usr/share/icons/hicolor`，并部署免密 sudoers/受限助手/udev 规则（装完不再反复弹授权）；内嵌 `fuly-burn.desktop` 与八尺寸图标；在 Ubuntu 22.04 构建，最高需要 glibc 2.35；含旧 libxcb 兼容补丁 |
| `fuly-burn-linux-x64-appimage` | `fuly-burn_<version>_x86_64.AppImage` | 上游 cargo-packager 生成的 Linux x64 免安装 AppImage；根目录内嵌 desktop、`AppRun`、`.DirIcon` 与图标链接，另含八尺寸 `hicolor` 图标；artifact zip 不保留执行位，解压后先 `chmod u+x`；在 Ubuntu 22.04 构建，内嵌程序最高需要 glibc 2.35；含旧 libxcb 兼容补丁 |
| `fuly-burn-linux-arm64-deb` | `fuly-burn_<version>_arm64.deb` | cargo-packager 生成并经 `finalize-deb.sh` 注入的 Linux ARM64 安装包，布局、图标与免密助手/udev 规则同 x64 的 `.deb`；在 `ubuntu-22.04-arm` 原生 ARM64 runner 上以 glibc 2.23 为基线链接，打包前用 `readelf` 断言不高于 glibc 2.23；含旧 libxcb 兼容补丁 |
| `fuly-burn-linux-arm64-appimage` | `fuly-burn_<version>_aarch64.AppImage` | 上游 cargo-packager 生成的 Linux ARM64 免安装 AppImage，布局与图标同 x64 的 AppImage；artifact zip 不保留执行位，解压后先 `chmod u+x`；在 `ubuntu-22.04-arm` 原生 ARM64 runner 上以 glibc 2.23 为基线链接，打包前用 `readelf` 断言不高于 glibc 2.23；含旧 libxcb 兼容补丁 |

FUI（`ifui/fui`）为公开仓库，工作流直接使用内置的 `GITHUB_TOKEN` 检出，不需要额外 secret；检出提交由工作流里的 `FUI_REF` 固定。代码签名 secrets 是可选的，未配置不影响构建。2026-12-25 的 [run 51801504152](https://github.com/ifui/fuly-burn/actions/runs/51801504152)（提交 `4c158a7`）是旧便携包时代的历史记录：四个 job 全部通过，当时下载的 Windows 与 Linux 压缩包各只含一个可执行文件，Linux ARM64 为 stripped ELF64 AArch64 PIE 且最高引用 `GLIBC_2.18` 符号。该运行不代表当前 `.deb` / `.AppImage` 工作流已经验证。2026-12-26 的 Windows 安装器迁移、应用恢复普通权限启动、可选 Authenticode 签名步骤以及 cargo-packager Linux 打包流程仅在本地验证，均尚未在 GitHub Actions 重跑；Windows 当前提供 cargo-packager / NSIS x64 安装器，不产出 MSI。Linux x64 产物已在 WSL 上用 cargo-packager 0.11.8 重打：`.deb` 解包后的 `fuly-burn.desktop` 为 `Exec=fuly-burn`、`Icon=fuly-burn`、`StartupWMClass=fuly-burn`，八尺寸图标齐全；通过 `gtk-launch fuly-burn` 能按该 desktop 入口启动解包出的程序。AppImage 和这个 `.deb` 程序在 WSLg X11 会话中启动后的窗口均报告 `WM_CLASS="fuly-burn"` 与 128×128 的 `_NET_WM_ICON`。另外，在隔离 HOME 中从 `/usr/bin/fuly-burn` 路径启动 `.deb` 解出的程序，会在 `~/Desktop` 生成 0755 的 `fuly-burn.desktop` 并写入一次性标记；WSL 的 GIO 不支持本次 `metadata::trusted` 的 metadata 后端，该属性仍需在真实桌面会话核对。真实桌面的菜单展示、桌面图标信任提示、任务栏显示与鼠标点击尚未目视验证；ARM64 产物需在原生 ARM64 环境构建，本轮未重新生成或运行，GitHub Actions 也未重跑。

## 版本号

版本号唯一来源是 `crates/Cargo.toml` 的 `[workspace.package] version`，`fuly-burn-core`、`fuly-burn-fui`、`fuly-burn-dev` 三个 crate 都使用 `version.workspace = true`。界面显示的版本号来自 crate 版本的编译期常量。旧的 `package.json` 与 `npm run bump` 脚本已随 Tauri 外壳删除。改版本后需同步 `crates/Cargo.lock`、[CHANGELOG.md](CHANGELOG.md) 并重新跑上面的检查。

## 目录结构

```
crates/fuly-burn-core/          # 业务内核：设备/光盘探测、暂存归档、Linux/Windows 刻录、权限
crates/fuly-burn-fui/           # FUI 原生界面（app / view / theme / archive / settings / format）与入口
crates/fuly-burn-dev/           # 本地开发监听：保存后增量重建并重启（cargo dev）
crates/fuly-burn-fui/packaging/ # cargo-packager 的 Linux desktop 模板、图标与 deb 后处理（助手/sudoers/udev/维护者脚本）；Windows 安装器与签名脚本
crates/fuly-burn-fui/assets/    # 应用图标
.github/workflows/build.yml     # 原生 Rust 构建工作流
```

## 说明

- 刻录后“隐藏”的原盘上已有文件只是在新会话中不再显示，数据物理上仍留在盘上（光盘特性）
- Linux 安装 `.deb` 后无需再输入管理员密码：`postinst` 已部署 sudoers 白名单、受限助手与 udev 规则并立即生效。若 `.AppImage` 或旧安装仍缺权限，界面内点「授权」即可（`pkexec`）；也可手动把 `/etc/sudoers.d/50-fuly-burn` 删除来撤销免密，届时同样退回 `pkexec`
- Linux 只分发 `.deb` 与 `.AppImage`；前者由用户显式安装，后者直接运行，不再提供便携 `.tar.gz` 或旧注册脚本。`.deb` 内含并向系统部署受限助手与 udev/sudoers 配置，`.AppImage` 不写系统目录，缺少权限时退回界面内的 `pkexec` 授权
- Windows 应用与便携版默认以普通用户权限启动，不内嵌强制提权清单；安装器只在安装阶段请求管理员授权。IMAPI2 是否允许当前账户打开刻录机取决于系统、驱动与安全策略，界面会区分“未发现设备”和“找到设备但访问被拒”。本机 2026-12-26 的普通权限复核中，先用旧版 Tauri 0.6.0 便携版启动也只能显示“未发现刻录机”，当前 FUI 版则能显示两台刻录机及 `0x80070005` 拒绝原因并建议以管理员身份运行，但两者都没有在普通权限下成功访问本机刻录机。需要排查权限时，可退出应用后右键可执行文件选择“以管理员身份运行”；管理员模式下的真实设备识别、刻录、擦除与封盘仍未经本轮验证
- 本机生成的便携版与安装器目前没有受信任的 Authenticode 代码签名，从互联网下载后 Microsoft Defender SmartScreen 仍可能显示“Windows 已保护你的电脑”。请确认文件来源与 SHA-256 后选择是否运行；正式分发前发布方需配置公开可信的代码签名证书，按上文签署 release exe 与安装器，不能使用自签名证书冒充受信任发布者。即使配置了受信任签名，SmartScreen 声誉也可能需要时间积累
- 旧 Tauri/Vue 前端与 WebKit 运行时适配线已在 2026-12-24 删除，需要回看时使用 Git 历史
