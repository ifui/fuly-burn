# 更新日志

## [未发布] FUI 原生界面

以下改动尚未打标签、尚未发布；`crates/Cargo.toml` 的版本目前仍为 `0.7.0`，下次发版时再决定版本号。

### 变更

- 桌面界面从 Tauri v1 + Vue 3 重写为 FUI（CPU 自绘的 Rust 原生 UI）：新增 `crates/fuly-burn-fui`，不再需要 WebView2 / WebKitGTK、Node、npm 或 Tauri CLI。
- 界面视觉重做（2026-12-25）：收敛为近白画布 `#F7F8FA` + 单层白色主面板 `#FFFFFF` + 按参考图校正的主蓝 `#0066CC` 的扁平风格。`theme.rs` 重写浅/深色主题与视图配色；侧栏取消大白卡与胶囊式设备选择，改为直接坐在画布上的左对齐设备列表，右侧合并为单层面板并用发丝线分区，文件改用无底座的中性线性图标；标题栏与底部操作条同步收敛，保留 34/40/44px 控件高度与不少于 44px 的可点击目标。四个弹窗改为平整表单分组，并使用 FUI 主题动效（0.17 秒 × 5/3 ≈ 283ms，弹窗使用 EaseInOut 缓动），关闭后继续声明弹窗以绘制完整淡出帧；主操作按钮初版使用 10px 圆角矩形（同日末次微调后底部「开始刻录」改为 50% 胶囊圆角），标题栏窗口按钮使用 34px 小型按钮，侧栏底部品牌三行纵向排列并与设置/关于对齐到底部。此前渐变背景、径向光晕、半透明面板与厚重阴影不再保留。
- 窗口改为无边框透明窗口 + 自绘标题栏：标题、最小化、最大化/还原、关闭按钮由 FUI 绘制；保留标题栏拖动、双击最大化、右键窗口菜单与 Windows 11 贴靠布局按钮提示。FUI 目前没有系统背景模糊，界面由纯 CPU 的不透明中性色画布与卡片绘制。
- 新增 `fuly-burn-dev` 与 `cargo dev`（在 `crates/` 目录下运行）：监听本仓库界面/内核源码与同级 FUI 的 `crates/*/src`，保存后增量重建并重启调试版；仍是重启应用，不是进程内热补丁，界面状态不保留。
- 作者元数据由 `xiaofu` 改为 `ifui`（`fuly-burn-core`、`fuly-burn-fui`、`fuly-burn-dev` 的 `authors`）。
- 原 `src-tauri` 的业务逻辑抽到 `crates/fuly-burn-core`（设备/光盘探测、暂存归档、刻录、擦除、授权），公开函数与原 Tauri 命令一一对应；业务规则未改。
- 删除 Tauri / Vue 外壳：`src-tauri/`（含 `kylin-v4` 的 WebView 运行时适配）、`src/`、`package.json`、`package-lock.json`、`vite.config.ts`、`index.html`、旧的 `scripts/bump-version.mjs`。
- 归档设置从 WebView `localStorage` 改为用户配置目录中的 `fuly-burn/archive-settings.json`，仅在用户保存设置时写入。
- 工作流 `.github/workflows/build.yml` 改为原生 Rust：Windows x64 / Linux x64 各自格式化检查、Clippy、测试与 release 构建；移除 MSI / NSIS / AppImage / deb 打包步骤。
- 版本号唯一来源改为 `crates/Cargo.toml` 的 `[workspace.package] version`，三个 crate 使用 `version.workspace = true`。
- Linux 的 udev / sudoers / 特权助手 / desktop 模板迁移到 `crates/fuly-burn-fui/packaging/linux/`，尚未接入新的打包流程。
- 新增内嵌的 512×512 应用图标（PNG）与窗口 `app_id`。
- 主界面布局再修订（2026-12-25）：右栏分为「待刻录内容」与「光盘原有内容」两个独立滚动区。带文件系统的光盘即使尚未添加文件也会显示原有内容，原有内容区最高约占右栏三分之一，超出时可滚动查看。底部品牌三行加大纵向间距并与「设置 / 关于」对齐到底部；「读取光盘中…」提示居中；初版按钮统一为 10px 圆角矩形，底部「开始刻录」主按钮随后按用户澄清改为 50% 胶囊圆角。
- 写入选项记忆（2026-12-25）：封盘、卷标、速度、完成后弹出与隐藏原有内容写入用户配置目录的 `fuly-burn/burn-options.json`，下次启动加载并校验；旧配置缺失或非法时回退默认值。移除原有内容列表的逐项隐藏与「全部隐藏 / 全部恢复」按钮，仍可在刻录设置中切换「隐藏原有内容」。
- 侧栏细节修订（2026-12-25）：左下品牌标缩小为 48px 并叠加主题轻阴影；设备选中项改用浅蓝底与主蓝文字，悬停/点击时不再叠加灰色胶囊底，文字左缘与未选中项保持对齐。
- 主按钮圆角与快捷选项修订（2026-12-25）：底部「开始刻录」主按钮改为高度一半（44px 高对应 22px）的 50% 胶囊圆角，其他按钮保持 10px 圆角矩形。右栏日期归档提示条移除，「待刻录」标题行在「清空」左侧提供「日期归档」「隐藏文件」两个普通复选框；日期归档即时切换并保存归档设置，隐藏选项随写入选项在开始刻录时保存。原提示条使用的 `accent_tint_soft` 着色一并移除。
- 持续集成（2026-12-25）：`ifui/fui` 已设为公开仓库，工作流检出 FUI 不再需要 `FUI_REPO_TOKEN` secret，直接使用内置的 `github.token`。FUI 固定提交由 `470d8d07` 更新为 `e9185fec29707b4620df35abcaae20ca7adeeec5`（仅把分层窗口覆盖判断折行，无行为变化），避免 `cargo fmt --all --check` 因同时检查路径依赖 FUI 而失败。
- 界面主题设置（2026-12-25）：在「设置」弹窗新增「界面主题」分段控件，可选「自动跟随」（默认，随系统明暗）、「亮色」、「暗色」。打开设置时切换即时预览，取消或关闭恢复已保存偏好；点「保存」后立即应用并写入用户配置目录的 `fuly-burn/appearance-settings.json`，下次启动恢复，缺失或非法配置回退「自动跟随」。复用 FUI 现有 `Appearance` 与 `theme.rs` 令牌，无新增依赖或硬编码颜色。
- 多平台产物（2026-12-25）：CI 常规矩阵扩展为 Windows x64 单文件便携版（`fuly-burn-windows-x64-portable.zip`）、Linux x64（`fuly-burn-linux-x64.tar.gz`）与 Linux ARM64（`fuly-burn-linux-arm64.tar.gz`）；Linux ARM64 在 `ubuntu-22.04` 上用 Zig 0.13 与 `cargo-zigbuild` 0.25.1 交叉链接到 `aarch64-unknown-linux-gnu.2.23`，工作区同时通过 `[patch.crates-io]` 应用 FUI 的 `vendor/x11rb` 补丁（让旧 libxcb 缺少 `xcb_send_request_with_fds64` 时仍可加载 X11，仅发送带文件描述符的请求时才报缺少该符号）。新增 Windows 7 x64 实验兼容版（`fuly-burn-windows-x64-win7.zip`），通过 `fuly-burn-fui` 的 `win7-compat` 特性、FUI 的 `vendor/windows-core` 补丁、nightly `x86_64-win7-windows-msvc` + `build-std` + 静态 CRT 构建，并在 CI 检查导入表。Windows 常规构建面向现代 Windows，不是 Windows 7 兼容版；Linux x64 最高需要 glibc 2.35，Linux ARM64 的目标基线为 glibc 2.23、产物最高只引用 `GLIBC_2.18` 符号（CI 断言不高于 2.23）。Windows 7 兼容版仅完成构建侧验证，未在真实 Windows 7 上运行。
- （历史记录：初版 Windows 安装器方案，已由下一条 cargo-packager / NSIS 方案整体取代；保留此条用于说明此前的 Inno Setup 尝试。）Windows x64 安装器（2026-12-26）：新增 `crates/fuly-burn-fui/packaging/windows/fuly-burn.iss`、`build-installer.ps1` 与随包的 Inno Setup 简体中文语言文件 `ChineseSimplified.isl`。打包脚本读取 workspace 版本、调用 Inno Setup 6 生成 `fuly-burn-windows-x64-setup.exe`，默认以当前用户权限（`PrivilegesRequired=lowest`）安装到 `%LOCALAPPDATA%\Programs\fuly-burn`，不请求管理员授权，创建当前用户的开始菜单快捷方式、卸载入口与可选安装后启动；构建前若输出目录继承了 Low/Untrusted 标签会将其恢复为 Medium，并在生成后拒绝低完整性标签的安装器，避免安装器继承受限终端的标签后无法在 `%TEMP%` 解包。CI 的 Windows job 安装 Inno Setup、构建并上传 `fuly-burn-windows-x64-installer` artifact。安装器的应用负载仍是同一个 release `fuly-burn.exe`（保留启动时的 `requireAdministrator` 清单），安装器本身不提权，不新增运行时依赖。
- Windows x64 安装器迁移到 cargo-packager / NSIS（2026-12-26）：删除 `fuly-burn.iss` 与 `ChineseSimplified.isl`，由 cargo-packager `0.11.8` 的维护版 NSIS 模板与 `crates/fuly-burn-fui/Cargo.toml` 的 `[package.metadata.packager.nsis]` 生成安装器。`installMode = "perMachine"` 按计算机安装、创建所有用户的开始菜单快捷方式与 HKLM 卸载入口；安装器自身使用 `highestAvailable` 清单，管理员账户启动安装时请求 UAC，完成页默认启动应用时沿用已提升的令牌，不再由普通权限安装器进程直接创建当时仍带 `requireAdministrator` 清单的 `fuly-burn.exe`。`build-installer.ps1` 校验 `cargo-packager 0.11.8`、恢复低完整性输出目录并在打包后核对安装器标签，再把产物复制到 `dist\fuly-burn-windows-x64-setup.exe`；`sign-artifact.ps1` 保持为可选签名步骤。`preinstall-section` 在安装前检查早期开发版遗留的固定路径 `%LOCALAPPDATA%\Programs\fuly-burn\unins000.exe`，结束旧进程并静默卸载旧副本后再安装，不删除 `%APPDATA%\fuly-burn` 用户配置。工作流改为 `cargo install cargo-packager --version 0.11.8 --locked`，不再安装 Inno Setup；新安装器尚未在 GitHub Actions 运行验证。该阶段应用本体一度仍内嵌 `requireAdministrator`，随后已改为普通权限启动；安装器继续按计算机安装并只在安装阶段请求授权。
- Windows Authenticode 签名入口（2026-12-26）：新增 `crates/fuly-burn-fui/packaging/windows/sign-artifact.ps1`，支持导出为 PFX 的代码签名证书（密码取自环境变量或参数，临时导入的证书在 `finally` 中移除）或已安装且私钥可访问的证书；使用 SHA-256 摘要、RFC 3161 时间戳并核验签名链、签名者指纹与时间戳。工作流支持可选仓库 secret `WINDOWS_CODESIGN_PFX_BASE64` 与 `WINDOWS_CODESIGN_PFX_PASSWORD`，仅在非 PR 的 `main` / `v*` 运行中执行，顺序为签 release exe、打包与构建安装器、签安装器、签 Windows 7 兼容 exe；未配置 secret 时保持未签名构建。仓库不含任何证书或私钥；受信任签名需发布方自行配置，自签名不解决 SmartScreen。

- Linux `.deb` / `.AppImage` 改用上游 cargo-packager（2026-12-26，取代下方自研打包器与脚本记录）：用户反馈自研 `.deb` 安装后没有开始菜单或桌面入口、AppImage 仍不显示图标，要求不再自研而采用现成的 Rust 打包解决方案。删除 `crates/fuly-burn-package` 与 `packaging/linux` 下旧的 `com.fu.fuly-burn.desktop`；`fuly-burn-fui` 的 `[package.metadata.packager]` 现在配置 `icons`、desktop 模板 `fuly-burn.desktop.hbs` 与 `deb` 的包名、`libc6` 依赖、`utils` 分区和 `optional` 优先级。通过 `cargo-packager 0.11.8` 生成 `.deb` 与 `.AppImage`，不再调用仓库内的打包脚本：`.deb` 安装 `/usr/bin/fuly-burn`、`/usr/share/applications/fuly-burn.desktop` 和 `/usr/share/icons/hicolor/` 下八尺寸 `fuly-burn.png`；AppImage 使用相同 desktop 模板与完整图标集；`Exec=fuly-burn`、`Icon=fuly-burn`、`StartupWMClass=fuly-burn` 与窗口 `app_id` 及 desktop 文件名保持一致。Linux CI 改为安装固定版本 cargo-packager 并调用 `cargo packager --formats deb,appimage`，校验归档内的二进制、desktop 入口和图标后上传四个单文件 artifact。ARM64 改为在 `ubuntu-22.04-arm` 原生 ARM64 runner 上用 Zig 0.13 + `cargo-zigbuild` 0.25.1 链接到 glibc 2.23 基线，因为 cargo-packager 的 AppImage 工具链按目标架构执行，不支持 x86_64 宿主交叉制作 ARM64 AppImage。上游 0.11.8 在全新缓存中把下载的 AppRun/脚本写成 `0764`，会被当前 appimagetool 拒绝；Linux CI 在首次打包失败后只修正 cargo-packager 下载缓存的权限、清空输出目录并重试（已模拟全新缓存验证）。README 同步改写 Linux 打包、运行与 CI 说明；真实麒麟桌面菜单、桌面图标、任务栏和 ARM64 产物仍未经实机验证，工作流未在 GitHub Actions 重跑。
- （历史记录：Linux 自研 `.deb` / `.AppImage` 打包器与 `fuly-burn-package` 已由上方 cargo-packager 条目取代，crate 与相关打包/安装脚本已删除；以下保留当时的实现。）Linux 分发改为 `.deb` 与 `.AppImage`（2026-12-26）：按用户决定不再提供 Linux 的 sh 打包或安装脚本。删除 `crates/fuly-burn-fui/packaging/linux/` 下的 `package-portable.sh`、`verify-portable.sh`、`install-desktop.sh`、`uninstall-desktop.sh`、`postinst`、`postrm`、`fuly-helper`、`70-fuly-burn.rules` 与 `sudoers-fuly-burn`，只保留 desktop 与 16–512px 八种尺寸的图标作为打包资源；应用仍优先尝试管理员另行部署的受限提权助手，缺失时回退到 `pkexec`，不再随仓库或包分发助手和 sudoers/udev 模板。新增纯 Rust crate `fuly-burn-package`：Linux x64 与 ARM64 各自生成 `.deb`（`amd64` / `arm64`，安装 `/usr/bin/fuly-burn`、`/usr/share/applications/com.fu.fuly-burn.desktop` 与 `/usr/share/icons/hicolor/...`）和 `.AppImage`（`x86_64` / `aarch64`，AppDir 根目录含 `AppRun`、`.desktop`、`.DirIcon` 与图标链接，内部有完整 hicolor 图标集）。打包器直接调用 `dpkg-deb --root-owner-group` 和固定版本、固定 SHA-256 的 `appimagetool` / 对应架构的 type2 runtime；x64 CI runner 也可把 AArch64 二进制、AppRun 与 AArch64 runtime 组合成 ARM64 AppImage。两套 Linux CI job 改为上传 `fuly-burn-linux-x64-deb`、`fuly-burn-linux-x64-appimage`、`fuly-burn-linux-arm64-deb`、`fuly-burn-linux-arm64-appimage` 四个单文件 artifact，不再上传 tar 或 staging 目录；`Exec=fuly-burn` 的 desktop 模板仍与 app_id、`Icon`、`StartupWMClass` 保持一致。README 同步更新安装/运行/本地打包说明；新工作流与真实 ARM64 桌面上的图标显示尚未实机验证。
- （历史记录：Linux 便携包及其脚本方案已由本页「Linux 分发改为 `.deb` 与 `.AppImage`」取代；Windows 单文件 exe 仍直接上传，下列仅保留 Windows 与当时 Linux 便携方案的记录。）Actions 下载产物改为单层 zip（2026-12-26）：此前 Windows 便携版与 Windows 7 兼容版先打成 zip、Linux 便携版先打成 `.tar.gz`，再由 `actions/upload-artifact` 包一层 zip，用户需要解压两次。现在工作流直接上传 Windows exe；Linux 在 `verify-portable.sh` 自检通过后把中间 `.tar.gz` 解压到 staging 目录并上传目录内容；下载得到的 artifact zip 解压一次即得到下表中的文件，不再包含内层 zip 或 tar.gz。Actions artifact zip 由服务端重新生成，不保留 Unix 可执行位，因此 Linux 解压后需先 `chmod u+x fuly-burn`，或直接运行 `sh install-desktop.sh`（会自动为程序补上执行位并注册菜单/图标）；本地 `package-portable.sh` 生成的 `.tar.gz` 仍保留权限。该调整尚未在 GitHub Actions 重跑，也未重新下载远端 artifact 核对。

### Linux cargo-packager 打包验证（2026-12-26，WSL x86_64，Rust 1.91.1）

- 在 `crates/` 执行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` 与 `cargo test --workspace --all-features --locked --no-fail-fast` 全部通过：`fuly-burn-core` 21 项、`fuly-burn-dev` 3 项、`fuly-burn-fui` 37 项通过（另有 1 项 `#[ignore]` 的视觉审查快照用例未运行）。
- 用 `cargo-packager 0.11.8` 在 WSL x86_64 生成 `fuly-burn_0.7.0_amd64.deb` 与 `fuly-burn_0.7.0_x86_64.AppImage`。`.deb` 的 `dpkg-deb --info/--contents` 显示 `Architecture: amd64`，含 `/usr/bin/fuly-burn`、`/usr/share/applications/fuly-burn.desktop` 与八尺寸 `fuly-burn.png`，归档属主为 root/root；`desktop-file-validate` 通过，在 Debian bookworm 容器内 `dpkg -i` 成功并核对上述文件。AppImage 的 `--appimage-extract` 确认 `AppRun`、根 desktop、`.DirIcon`（512×512 PNG）与八尺寸图标齐全；全新下载缓存下曾复现上游 AppRun 权限 `0764` 导致首次失败，`chmod -R a+rX` 修正缓存并清空输出后重跑成功。随后复测发现 FUI 的窗口 `app_id` 仍是 `com.fu.fuly-burn`（与 cargo-packager 的 desktop 文件名 `fuly-burn.desktop` 不一致），且窗口没有 `_NET_WM_ICON` 属性，任务栏因此仍无图标；修复后已重打 x64 两包并核对：`.deb` desktop 的 `Exec`、`Icon`、`StartupWMClass` 均为 `fuly-burn`，AppImage 内嵌 `.desktop` 也同步一致；用 `gtk-launch fuly-burn`（以解包出的 `/usr/share` 作为 `XDG_DATA_DIRS`）可按该入口启动 `.deb` 解出的程序，窗口 `WM_CLASS` 为 `"fuly-burn"` 且有 128×128 `_NET_WM_ICON`。AppImage 以 `APPIMAGE_EXTRACT_AND_RUN=1` 在 WSLg X11 下启动后也报告同名窗口类与 128×128 图标。另在隔离 HOME 中从模拟安装路径 `/usr/bin/fuly-burn` 启动 `.deb` 程序，确认首次启动会向 `~/Desktop` 复制 0755 的 `fuly-burn.desktop` 并写入 `~/.local/share/fuly-burn/desktop-shortcut`；WSL 的 GIO metadata 后端不支持本次 `metadata::trusted` 信任属性，真实桌面上的展示、信任提示与鼠标启动仍未验证。若 appimagetool 在线下载 type2 runtime 失败，可为其设置 `APPIMAGETOOL_RUNTIME_FILE` 指向本地下载的对应架构 runtime（本次已用该上游支持的环境变量验证打包成功）。ARM64 产物未在本机生成或运行，真实麒麟 V10 / UKUI 及 GTK 桌面上的菜单、桌面图标、任务栏图标与文件管理器图标显示未目视验证，GitHub Actions 新流程未重跑。

### （历史记录：自研 `fuly-burn-package` 时代，已由上方 cargo-packager 取代）Linux .deb / .AppImage 打包验证（2026-12-26，WSL x86_64，Rust 1.91.1）

- 在 `crates/` 执行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`cargo test --workspace --all-features --locked --no-fail-fast` 全部通过：`fuly-burn-core` 21 项、`fuly-burn-dev` 3 项、`fuly-burn-fui` 37 项、`fuly-burn-package` 2 项通过（另有 FUI 1 项 `#[ignore]` 的视觉审查快照用例未运行）；Windows 上另以隔离的 target 目录执行 `cargo check -p fuly-burn-package --locked --offline`，非 Unix 入口可编译。
- 用新打包器在 WSL x86_64 生成两种架构的四个本地样本。`dpkg-deb --info` / `--contents` 核对 x64 样本的 `Architecture: amd64`、ARM64 样本的 `Architecture: arm64`，均含 `/usr/bin/fuly-burn`（0755）、`.desktop` 与 8 个 hicolor PNG，归档属主为 root/root。x64 AppImage 的 `--appimage-extract` 与 ARM64 AppImage 的 squashfs 检查确认 `AppRun`、根 desktop、`.DirIcon`、根图标链接、完整图标集和对应 ELF 架构；在 WSLg 以 `APPIMAGE_EXTRACT_AND_RUN=1` 启动 x64 AppImage 后存活到 8 秒超时（退出码 124，日志为空）。ARM64 样本仅做结构与 ELF 检查，未在 x86_64 主机运行；`.deb` 未做真实系统安装，真实麒麟 V10 ARM64 / UKUI 的菜单、任务栏与桌面图标显示未目视验证，GitHub Actions 新流程未重跑。

### 修复

- Linux `.deb` / `.AppImage` 打包后的应用图标与桌面入口（2026-12-26）：窗口选项原先传入 512×512 PNG，xprop 复测发现窗口没有 `_NET_WM_ICON`；现使用 128×128 PNG 作为窗口图标，cargo-packager 在 x64 重打后的 `.deb` 与 AppImage 都观察到 `_NET_WM_ICON(CARDINAL) = Icon (128 x 128)`。同时桌面入口文件名与图标主题名是 `fuly-burn`，窗口 `app_id` / `StartupWMClass` 却仍是旧 Tauri 的 `com.fu.fuly-burn`，现统一为 `fuly-burn`，`WM_CLASS` 与 desktop 入口在 X11 复测一致。`.deb` 还恢复了原 Tauri 版有、迁移到 FUI 后遗漏的首次启动桌面快捷方式创建：只由安装到 `/usr/bin/fuly-burn` 的可执行文件调用 `ensure_desktop_shortcut`，复制 `/usr/share/applications/fuly-burn.desktop` 到用户桌面（支持 `~/桌面`），设为 0755，并以正确的 `metadata::trusted` 尝试标记可信；一次性标记避免删除后重建，从源码目录或 AppImage 启动不会误触发。真实麒麟桌面上的显示、信任提示与文件管理器行为仍未目视验证。
- 取消按钮的图标改为 X（2026-12-26）：用户澄清「取消」旁的小方块是图标而非按钮外形。刻录进行中，进度弹窗与主界面底部操作条的「取消」按钮原先使用 `IconName::Stop`（方形停止符号），现统一改用 `IconName::Close`（叉号）；文案、按钮高度、胶囊圆角与点击行为均未改。
- （历史记录：Linux 便携包脚本方案已由本页「Linux 分发改为 `.deb` 与 `.AppImage`」取代，脚本已删除；以下保留当时的问题背景与脚本自检记录。）Linux 便携包没有应用图标（2026-12-26）：用户反馈 Linux ARM64 环境运行发布包后没有图标，并希望保留免安装直接运行。此前 Linux `.tar.gz` 只含裸可执行文件；窗口虽内嵌 512×512 PNG 图标，但桌面环境（尤其 Wayland）还需要与窗口 app_id 对应的 `.desktop` 文件与图标主题条目。现在 `packaging/linux/package-portable.sh` 为 x64 与 ARM64 构建统一的便携包（`fuly-burn`、`install-desktop.sh`、`uninstall-desktop.sh`、`share/icons/hicolor/` 下 16–512px 的 8 个尺寸图标），两个 Linux CI job 都已接入并在打包后运行 `verify-portable.sh` 自检。本地 `.tar.gz` 解压后仍可直接 `./fuly-burn`；需要菜单图标时在解压目录执行一次 `./install-desktop.sh`（Actions 下载的 zip 解压一次后可用 `sh install-desktop.sh`；无需 root、不复制可执行文件；GitHub artifact zip 丢弃执行位时脚本会自动为程序补上 `u+x`），脚本只为当前用户在 `$XDG_DATA_HOME` 写入带绝对路径 `Exec` 的 `com.fu.fuly-burn.desktop` 与图标（`Icon` / `StartupWMClass` 与 app_id 一致）；移动解压目录后重新运行即可，`sh uninstall-desktop.sh` 只清理当前用户入口与图标。脚本自检已在本机 WSL Linux 和带空格、`$`、`%`、引号、反斜杠等特殊字符的路径下通过（含 zip 丢失执行位的模拟、重复安装、卸载清理，以及 `gio` 实际启动假程序确认路径还原）；尚未在真实 ARM64 或 X11/Wayland 桌面会话中目视验证图标显示，也未在 GitHub Actions 重跑。
- （历史记录：Linux 便携包脚本方案已由本页「Linux 分发改为 `.deb` 与 `.AppImage`」取代，脚本已删除；以下保留当时的问题背景与脚本自检记录。）麒麟 V10 仍看不到 Linux 应用图标、脚本不生成桌面快捷方式（2026-12-26）：用户运行 ARM64 便携包后反馈应用没有图标，安装脚本也没有在桌面生成快捷方式。Linux 可执行文件本身不能像 Windows `.exe` 那样携带桌面图标；菜单、桌面快捷方式和 Wayland 任务栏图标需要 `.desktop` 入口、PNG 与桌面环境匹配，上一版脚本只写入应用菜单入口，`Icon` 使用主题名，在未建立用户级 hicolor 索引的旧桌面上可能无法解析。现在 `install-desktop.sh` 默认还在当前用户的桌面目录创建 `com.fu.fuly-burn.desktop` 快捷方式（优先 `xdg-user-dir DESKTOP`，兼容 `~/桌面`；`--no-desktop` 只注册菜单），设置可执行位并尽力用 `gio` 写入 `metadata::trusted`；菜单和桌面快捷方式的 `Icon` 改为已安装 256×256 PNG 的绝对路径，并保留绝对路径 `Exec`、`StartupWMClass` 与 app_id 匹配。`uninstall-desktop.sh` 同步清理菜单入口、桌面快捷方式和图标。自检已在 WSL 覆盖中文桌面目录、快捷方式与菜单入口一致、可执行位、`--no-desktop`、重复安装与卸载清理；真实麒麟 V10 ARM64 / UKUI 上的菜单、任务栏与桌面图标显示，以及快捷方式信任提示后的右键允许启动流程，仍未实机目视验证。
- Windows 7 默认 Windows PowerShell 2.0 下 IMAPI2 探测失败（2026-12-26）：真实 Windows 7 启动反馈先显示「IMAPI2 探测失败」且错误含 `[ordered]`，原因是脚本使用了 PowerShell 3.0 才有的 `[ordered]@{}`、`ConvertTo-Json` / `ConvertFrom-Json` 与 `Get-Content -Raw`；随后反馈调用 `Serialize` 时在 `System.Management.Automation.PSParameterizedProperty` 上检测到循环引用，原因是 PS2 把哈希表按 `PSObject` 交给 `JavaScriptSerializer` 后遍历了它的属性。脚本现改用普通哈希表；PowerShell 3.0+ 继续使用内置 cmdlet，旧版写 JSON 改为手工遍历哈希表、数组与标量（含字符串转义与非 ASCII 的 `\uXXXX` 输出），读任务 JSON 仍回退到 .NET 3.5 的 `JavaScriptSerializer`，任务文件由 .NET 按 UTF-8 读取；旧版反序列化得到的是通用字典，再转成普通哈希表，确保脚本的字段访问不依赖 PowerShell 2 的字典适配。本机 Windows PowerShell 5.1 下原路径与强制回退路径的 `imapi.ps1 -Action devices` 均退出码 0、脚本语法解析无错误；强制回退输出可被解析（空数组、嵌套哈希表、中文、引号、换行与代理对往返正确），刻录任务 JSON 反序列化字段正确。修复后的产物尚未在真实 Windows 7（PowerShell 2.0）上复测。
- 操作按钮圆角统一（2026-12-26）：底部操作条的「开始刻录 / 取消」与四个弹窗页脚的「取消 / 开始 / 保存 / 关闭 / 恢复默认」都通过 `view.rs::capsule_button` 的作用域主题取高度一半的胶囊圆角（40px→20px，44px→22px）；小号按钮、chip 与输入控件仍保持 10px 圆角，按钮高度、文案与状态机未改。
- 修复 Linux 构建门禁（2026-12-25）：补齐 Linux 专属刻录路径的 Clippy 告警（`needless_borrow`、`question_mark`、`redundant_closure`、`too_many_arguments`、`collapsible_if`），并将 FUI 固定提交更新为 `51caf83f2bfb9165e0cf4e46357a7a737e5b1d35`，修复 FUI 平台目录拆分后 Linux 模块的可见性与导入，恢复 Linux 编译。
- Windows 下并发调用 IMAPI2 脚本释放时会读到被截断的文件：改为 `OnceLock`，每个进程只释放一次。
- `cargo dev` 在系统临时目录不可写的终端里编译依赖时会报 rustc `couldn't create a temp dir ... (os error 5)`：`fuly-burn-dev` 现在把构建子进程与调试版的 `TEMP`/`TMP`/`TMPDIR` 指向 Cargo 目标目录内的 `dev-tmp`，`crates/.cargo/config.toml` 也让工作区 rustc 使用 `crates/target`，无需手动重定向。
- 设备探测失败不再显示成“未发现刻录机”：刷新设备失败时，侧栏显示“无法检测刻录机”、具体错误与“请检查连接与权限后点击刷新”，不再伪装成空列表。2026-12-26 起，Windows 探测也会保留每台刻录机的初始化错误；若找到设备但全部无法打开，会报告设备数量及访问被拒（`0x80070005`）或原始错误，并提示以管理员身份运行、重新插拔后刷新。
- Windows 便携版没有程序图标、发布后出现黑色控制台窗口（2026-12-26）：新增 `crates/fuly-burn-fui/build.rs`，通过 `winresource` 把 `assets/icon.ico` 以及 `FileDescription` / `ProductName`（`fuly刻录`）、`OriginalFilename`（`fuly-burn.exe`）等版本资源写入可执行文件；发布版启用 `windows_subsystem = "windows"`，调试版保留控制台。PowerShell 子进程继续使用 `CREATE_NO_WINDOW`，不会在每次探测设备时弹出控制台。
- 撤销 Windows 应用的强制提权（2026-12-26）：迁移到 FUI 后曾把“普通权限下 IMAPI2 拒绝访问”当作所有机器的通用限制，在 `build.rs` 中为 `release` 嵌入 `requireAdministrator`，结果应用每次启动都要求 UAC，并和启动它的安装器父进程权限耦合。核对 Git 历史确认迁移前的 Tauri 0.6.0 并未给应用本体嵌入管理员清单；旧版以普通权限也能打开主界面（只是遇到普通权限访问被拒时静默显示“未发现刻录机”）。现在 `build.rs` 只嵌入应用图标与版本资源，不再写入 `requestedExecutionLevel` / `requireAdministrator`；`release`、便携版和安装后的应用均以普通权限启动，保留之前的图标、版本信息、Windows GUI 子系统与无控制台行为。安装器仍是 cargo-packager `0.11.8` 的 perMachine NSIS 包，安装阶段请求一次 UAC，完成页由安装器发起的那次应用启动可能继承其令牌；用户之后从快捷方式或可执行文件启动均为普通权限。普通权限下若 IMAPI2 返回 `E_ACCESSDENIED (0x80070005)`，界面继续显示设备数量、原始拒绝原因及以管理员身份运行／重新插拔后刷新的建议，不改变刻录业务逻辑，也不把管理员运行说成唯一可用的启动方式。
- 收紧标题栏与底部操作条留白、让容量显示更聚焦（2026-12-26）：标题栏右内边距在上一轮 16px 留白的基础上收紧为 12px，窗口按钮仍保留 44px 点击宽度、`aria_label`、提示文本与恢复对齐的 `tooltip_with(..., Align::End)`；底部操作条使用左右 24px、上 14px、下 18px 内边距，让「开始刻录」与右下圆角保持更均衡的间距。底部摘要改为常规字重 14px 的「N 项 · 大小」，不再重复「/ 容量」。侧栏容量条用主蓝显示盘上原有占用、琥珀色显示本次待刻录内容（两者按同一比例叠加）；若刻录后预计超过容量，新增段转红并显示红色「刻录后预计占 N%」，可容纳时使用琥珀色圆点与中性色文字，无待刻录内容时不额外占行。纯逻辑新增 `projected_disc_bytes()` 统一预计占用计算并补单元测试，容量条的无障碍值同步说明原有、待刻录与预计百分比。
- 修复 Windows 安装完成后启动应用报 `CreateProcess 失败；错误代码 740。请求的操作需要提升。`（2026-12-26）：初始 Inno Setup 安装器以 `PrivilegesRequired=lowest` 运行，却要启动带 `requireAdministrator` 清单的应用；普通权限进程不能靠 `CreateProcess` 直接启动需提权的可执行文件，于是安装本身成功但完成页启动失败。安装器已改用 cargo-packager / NSIS 的 perMachine 模式：安装器自身请求管理员授权，安装后的应用由同一提权安装器进程在完成页启动。此修复取代此前“按当前用户安装、安装器不请求授权”的设计。
- 修复受限终端启动的调试版看不到真实刻录机：低完整性进程会被 Windows IMAPI2 拒绝打开刻录机。`cargo dev` 启动前会把调试版恢复为 Medium 完整性级别；构建目录本身继承 Low 标签时，需要从普通权限终端把目标目录树恢复为 Medium。
- 修复最大化窗口后界面空白：同步 FUI 提交 `470d8d076f9b9b7e117a2a38b7e9f51e48fe7621`，分层窗口在最大化时按外框尺寸重建并复用帧缓存、覆盖不可见边框，工作流 `FUI_REF` 与 README 的验证提交同步更新。
- 改善弹窗淡入淡出的顿挫：弹层使用 EaseInOut 缓动，应用关闭弹窗后仍声明该弹窗直到淡出结束；同时降低弹窗阴影权重并修正底部品牌行距。
- 主题蓝按参考图从 `#3F6EE8` 校正为 `#0066CC`（暗色主题主蓝为 `#4D9FFF`），并同步悬停、按下、焦点、选中与视图层的语义色。
- 修复 Windows 原有光盘内容列表把文件夹显示成普通文件的问题：IMAPI2 根目录返回的目录条目缺少 `/` 后缀时，按已挂载的光盘盘符读取文件系统属性补齐目录标记，不覆盖已有标记；界面据此恢复文件夹图标与名称。

### 主界面容量预估与留白修订验证（2026-12-26，Windows x64，Rust 1.91.1）

- 在 `crates/` 执行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`cargo test --workspace --all-features --locked` 全部通过：`fuly-burn-core` 28 项、`fuly-burn-dev` 3 项、`fuly-burn-fui` 37 项通过（另有 1 项 `#[ignore]` 的视觉审查快照用例由人工触发）。新增的单元测试覆盖盘上原有占用与本次待刻录空间的叠加、可容纳与超容量分支，以及不续刻的盘不叠加保留数据；Harness 用例断言底部摘要的精确文案与预计百分比的最小 1% 下限。
- 以 `FUI_UPDATE_SNAPSHOTS=1` 运行 `render_review_snapshots` 通过，并人工查看了主界面浅色、暗色、最小窗口、标题栏气泡以及新增的浅色／暗色预计超容量快照：底部摘要为常规字重 14px「N 项 · 大小」且不再带容量分母；浅色下蓝色原有占用后接琥珀色新增占用，预计超出时新增段与「刻录后预计占 N%」转红；暗色下同样可读，文字与控件无裁切或重叠，开始刻录按钮距右侧卡片边框 24px、距底边 18px，标题栏按钮组右内边距 12px。这些是无窗口 Harness 离屏渲染快照，不是本轮真实桌面鼠标操作截图。
- 重新执行 `cargo build --release -p fuly-burn-fui --locked` 与 cargo-packager `0.11.8` 打包，并刷新便携包：`crates/target/release/fuly-burn.exe`（与 `dist\fuly-burn-windows-x64-portable\fuly-burn.exe` 相同）为 6,357,504 字节，SHA-256 `0462279673028D917489827D683012CD6F4808B40F5BC36CCC5AB1E436FD2A46`；`dist\fuly-burn-windows-x64-setup.exe` 为 3,485,310 字节，SHA-256 `035AB006ADD972281D0F1FF39315531292BA1016E8FE9AE9C69388263A3256B0`；`dist\fuly-burn-windows-x64-portable.zip` 为 2,777,357 字节，SHA-256 `AA92E10767151F5BE2F5930B3E103B92B7667A8F823DF1CF7A8B5D0603F8033B`，解压只含对应的 `fuly-burn.exe`。安装器与便携 exe 仍为未签名（`NotSigned`）且标签为 Medium；本轮没有重新点击运行安装器，也没有真实刻录、擦除、封盘、弹出或 Linux／Windows 7 复测。

### 标题栏按钮留白与 Windows 重新打包验证（2026-12-26，Windows x64，Rust 1.91.1）

- 在 `crates/` 执行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`cargo test --workspace --all-features --locked` 与 `cargo build --release -p fuly-burn-fui --locked` 全部通过：`fuly-burn-core` 28 项、`fuly-burn-dev` 3 项、`fuly-burn-fui` 36 项（另有 1 项 `#[ignore]` 的视觉审查快照用例由人工触发）、文档测试 0 项。
- 以 `FUI_UPDATE_SNAPSHOTS=1` 运行 `render_review_snapshots` 重新生成并人工查看主界面浅／深色、最小窗口与标题栏气泡快照：三枚窗口按钮在各自 44px 宽度内居中，按钮组右内边距为 16px，关闭按钮悬停气泡与按钮右对齐且完整显示，无裁切、重叠或挤压；最小窗口 720×560 下同样正常。这些是无窗口 Harness 渲染快照，不是本轮真实鼠标操作截图。
- 用 cargo-packager `0.11.8` 重新打包：`dist\fuly-burn-windows-x64-setup.exe` 为 3,484,642 字节，SHA-256 `B18C6015EE76DA09A3F001C8963B61F9096F5F28B0B18FA6F9CB83CF121DC85B`；安装阶段仍请求一次 UAC，应用与便携版保持普通权限清单。重新生成的 `dist\fuly-burn-windows-x64-portable.zip` 为 2,773,238 字节，SHA-256 `27FE82A51CAAF931F6E7FFCC47B8DB7D6F93F8A03A86EDDF3C6E0C21D1BFCB76`，解压只含 6,350,336 字节的 `fuly-burn.exe`，其 SHA-256 `C4A1CF2A2D61DF72821B30ED1A05D06BBA2CCF0952D7B5A1E354AE5AC86B8A06` 与 release 及便携目录副本一致；安装器与便携 exe 仍未签名。
- 权限边界不变：本机普通权限仍然报告“检测到 2 个刻录设备，但 Windows 拒绝访问（0x80070005）”。核对 v0.6.0 源码与运行表现后确认 Tauri 版并未给应用嵌入管理员清单，而是同样的 IMAPI2 调用失败时被旧脚本吞掉并显示“未发现刻录机”；去掉 FUI 的强制提权清单并不绕过 Windows 对普通权限访问刻录机的拒绝。本轮没有用管理员令牌重测，也没有执行真实刻录、读取、擦除、封盘、弹出或新安装器的点击安装。

### Windows 普通权限启动恢复与安装器重新打包验证（2026-12-26，Windows x64，Rust 1.91.1）

- 复核旧版与权限边界：从桌面便携包运行 0.6.0 旧 Tauri 版，只读 Windows UI Automation 能读到普通权限主窗口标题「fuly刻录」及版本 `v0.6.0 · CD / DVD`，侧栏实际显示“未发现刻录机”，没有证据表明它成功打开过任意一台刻录机。旧版源码的 `tauri.conf.json` 只把 `installMode = "perMachine"` 交给安装器，未配置应用本体管理员清单；此前记录的“整个应用都必须管理员启动”是 FUI 迁移排查阶段加入的限制，不是 Tauri 或 IMAPI2 的普遍要求。当前本机普通权限下，旧版静默隐藏了错误，FUI 版则报告“检测到 2 个刻录设备，但 Windows 拒绝访问（0x80070005）”；管理员模式下可列出设备仍是用户报告，本轮没有用管理员令牌复测，也没有执行真实刻录、读取、擦除、封盘或弹出。
- 最终代码与门禁：`crates/fuly-burn-fui/build.rs` 仅保留 winresource 图标、版本资源与 `rerun-if-changed`；`Cargo.toml` 的打包注释同步为安装阶段提权、应用与便携版普通权限。重新执行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`cargo test --workspace --all-features --locked` 全部通过：`fuly-burn-core` 28 项、`fuly-burn-dev` 3 项、`fuly-burn-fui` 35 项通过（另有 1 项 `#[ignore]` 视觉审查快照未运行）、文档测试 0 项。未修改 Rust 业务代码。
- 最终 release：`cargo build --release -p fuly-burn-fui --locked` 产物 `crates/target/release/fuly-burn.exe` 为 6,347,264 字节，SHA-256 `348B2E09BE3A12A7FFD9C2C3994F8701B4FD51D87523D45B74152623755E62A5`；版本资源为 `FileDescription=ProductName=fuly刻录`、`FileVersion=ProductVersion=0.7.0`、`OriginalFilename=fuly-burn.exe`，仍为未签名（`NotSigned`）。本轮以普通权限真实启动该 release，窗口标题「Fuly刻录」、响应正常，实际截图/可访问性显示白底主界面、侧栏“无法检测刻录机”与 `0x80070005` 提示、开始刻录因未选设备禁用；启动进程处于 Medium 完整性、非提升状态。未运行安装器产生的继承提权完成页启动，也未验证真实桌面鼠标键盘拖放。
- 打包结果：用 `cargo-packager 0.11.8` 重新执行 `build-installer.ps1`，`dist\fuly-burn-windows-x64-setup.exe` 为 3,482,875 字节，SHA-256 `CD0418A07F75714D2B85A2637FEA2DD6D96FB1C66D967C1AAED254BC1CE43F99`，外层清单仍为安装器的 `highestAvailable`，生成脚本的 `MAINBINARYSRCPATH` 指向本轮不带提权清单的 release；原生构建/打包通过不代表已在新一轮交互安装中验证。同步生成 `dist\fuly-burn-windows-x64-portable.zip`，2,772,361 字节，SHA-256 `FF6419F04DBAE0F4E066419527F215C24FA890C2805791082C3C1FA61110DFF8`；解压仅有 `fuly-burn.exe`，大小与 SHA-256 均与最终 release 相同，`dist` 与 `dist-artifacts` 两处副本一致且为 Medium 完整性。上一轮 NSIS 安装器已由用户确认可以完成安装，本轮改动后重打包的安装器尚未再次点击安装；仍未做受信任 Authenticode 签名，未在 GitHub Actions 重跑，也未重测 Windows 7 兼容构建、Linux 产物或真实硬件。

### Windows 便携版修复验证（2026-12-26，Windows x64，Rust 1.91.1）

- 在 `crates/` 执行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`cargo test --workspace --all-features --locked` 全部通过：`fuly-burn-core` 28 项、`fuly-burn-dev` 3 项、`fuly-burn-fui` 35 项（另有 1 项手动触发的视觉审查快照用例 `#[ignore]`）。`cargo build --release -p fuly-burn-fui --locked` 通过，产物 `crates/target/release/fuly-burn.exe` 为 6,347,264 字节，SHA-256 `ABCAA38A0AF0F3974A1FB4AAA32824F877BB89E46DDCD66E11F092E9F6DCDE0E`。
- 核对最终 PE：Subsystem 为 Windows GUI（2）；版本资源含 `FileDescription=fuly刻录`、`ProductName=fuly刻录`、`ProductVersion=FileVersion=0.7.0`、`OriginalFilename=fuly-burn.exe`；提取的关联图标为正确的 32×32 黄黑光盘图标；最终 PowerShell 子进程仍由 `CREATE_NO_WINDOW` 启动。
- 真实启动最终 release：UI Automation 读到窗口「Fuly刻录」有响应，侧栏与底部提示显示“无法检测刻录机”“检测到 2 个刻录设备，但 Windows 拒绝访问（0x80070005）”及管理员运行／重新插拔后刷新建议；离屏窗口截图人工查看确认页头图标、提示换行完整、无文字遮挡或截断。该截图只验证本机错误态，不是正常识别设备或刻录成功截图。
- 本机病因与边界：独立 PowerShell 对两个 `MsftDiscRecorder2.InitializeDiscRecorder` 调用均收到 `E_ACCESSDENIED (0x80070005)`，同时 `Win32_CDROMDrive` 与 `Get-Volume` 未枚举出可访问的光驱卷；`Get-PnpDevice` 能看到 ZTE 与 HL-DT-ST 两个 CD-ROM。最终 release 在普通权限会话中展示上述可操作提示，但本轮没有验证提权运行、重新插拔后的真实设备识别，也没有进行真实刻录、擦除、封盘或弹出；Linux 构建与 Windows 7 兼容版未在本轮重测。

### Windows 提权启动与 x64 安装器验证（2026-12-26，Windows x64，Rust 1.91.1）

- `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`cargo test --workspace --all-features --locked` 全部通过：`fuly-burn-core` 28 项、`fuly-burn-dev` 3 项、`fuly-burn-fui` 35 项（另有 1 项 `#[ignore]` 视觉审查快照用例）。`cargo build --release -p fuly-burn-fui --locked` 通过，最终 `crates/target/release/fuly-burn.exe` 为 6,347,776 字节，SHA-256 `57294FFBBEFDA4C470BD81D56ACB19023C77CD1CB70ACAA8E8691A120290F04B`。
- 以 `mt.exe` 提取 PE 资源确认：release 可执行文件的清单包含 `requestedExecutionLevel level="requireAdministrator"`，而 `cargo build -p fuly-burn-fui --locked` 的 debug 产物不含该清单资源（`mt.exe` 报映像文件不包含资源区域）；调试版因此不请求 UAC，release 在普通权限下双击会先由系统显示 UAC 提示。本轮没有实际完成 UAC 同意后以管理员身份启动的桌面交互验证；用户在管理员模式下能列出刻录机的现象为问题报告，不以本轮离线清单检查代替该真机复测。
- 在本机用 Inno Setup 6.7.3 与随包简体中文语言文件实际编译，`build-installer.ps1` 生成 `dist-artifacts\fuly-burn-windows-x64-setup.exe`（4,094,049 字节，SHA-256 `FF306D5219AB7233BF6C38E21885861FB37121C3F9DE8F41F7DD22D1F952C439`）；安装器外层 PE 版本信息为产品 `fuly刻录`、说明 `fuly刻录 Setup`、版本 `0.7.0`，内嵌应用与最终 release 字节一致。最终便携 zip 也更新为含同一 release exe。
- 默认 `PrivilegesRequired=lowest` 安装器静默安装到真正的每用户默认目录 `%LOCALAPPDATA%\Programs\fuly-burn` 退出码为 0，无需管理员授权；安装后 `fuly-burn.exe` 与 release 的 SHA-256 一致，开始菜单快捷方式指向安装目录，`HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{5F4B3120-0F5C-4766-B5B7-ACBAC12733C5}_is1` 的 `InstallLocation` 与 `DisplayVersion=0.7.0` 正确。静默卸载退出码为 0，安装目录、开始菜单快捷方式与该注册表项均已移除。当前工作区代理直接从 `dist-artifacts` 启动安装器时停在创建子进程之前（无安装、进程或日志产生），因此实际执行的是字节完全相同的 `crates/target/tools` 副本（源与副本 SHA-256 均为 `FF306D5219AB7233BF6C38E21885861FB37121C3F9DE8F41F7DD22D1F952C439`）；另以该副本验证了隔离 `/DIR=` 安装与卸载。以上验证了每用户安装、中文语言文件、应用负载与卸载逻辑；没有复测用户最初报 Error 5 的桌面交互环境，没有关闭或更改任何安全软件设置，也没有验证应用启动后的 UAC 同意、真实刻录或读取设备。
- 本机没有可用于发布的受信任代码签名证书。使用临时自签名代码签名证书与 PFX 路径运行 `sign-artifact.ps1 -AllowUntrustedTest`，`signtool.exe` 成功附加 Authenticode 签名与 DigiCert RFC 3161 时间戳，脚本校验到预期签名者与时间戳；因自签根不受信任，验证状态为 `UnknownError`，这只验证签名流程与清理，不代表受信任签名。测试后临时证书、PFX 与签名副本均已移除。最终 `dist-artifacts` 中的便携 exe、安装器与 Win7 兼容包仍未 Authenticode 签名，SmartScreen 警告未消除；可信签名需发布方配置真实证书。GitHub Actions 的签名步骤未在远端运行。
- 本轮高危操作仅限隔离目录与本机每用户测试安装/卸载，没有执行真实刻录、擦除、封盘、弹出或授权验证；Linux 与 Windows 7 兼容版未在本轮重测。

### Windows 安装器 Error 5 修复与代码签名验证（2026-12-26，Windows x64，Rust 1.91.1）

- 问题报告：在受限终端环境生成的安装器出现 Inno Setup 错误“安装程序无法创建目录 `…\AppData\Local\Temp\is-…tmp`。错误 5: 拒绝访问。”最初的排查将原因归为管理员保护或火绒拦截，这一归因**不正确**；继续做同哈希副本对照后确认真正根因是**产物目录继承了 Low 强制完整性标签**，不是 `%TEMP%` 的普通 ACL 缺失，也不是签名或安装器框架问题。
- 根因证据：工作区根目录及新建的 `dist-artifacts` 子目录继承了 `Mandatory Label\Low Mandatory Level:(OI)(CI)(NW)`；`crates\target` 和早期已修复的 `crates\target\tools` 是 Medium。直接启动 `dist-artifacts` 里的原始安装器会卡在创建 `%TEMP%\is-…tmp`；复制到 `tools` 的同 SHA-256 副本可以正常启动并进入中文安装向导，而复制后换名但放在 Low 目录的副本仍失败。Low 进程无法在 Medium 的 `%TEMP%` 创建目录，故“错误 5”。这与此前记录的工作区 Low 标签导致 IMAPI2 拒绝访问属于同一类环境继承问题。
- 修复：已对现有 `dist-artifacts` 目录及其便携版/安装器产物执行 `icacls … /setintegritylevel "(OI)(CI)Medium" /T /C`，复检均为 Medium，文件字节与 SHA-256 未变，源码根目录仍保持原状。`build-installer.ps1` 增加防回归：输出目录若为 Low/Untrusted，先在构建前恢复为 Medium 并复检；编译后若安装器仍是 Low/Untrusted 则直接报错。安装器仍采用 `PrivilegesRequired=lowest` 的每用户安装，方便常规安装，但不再将其描述为解决本错误的原因；应用本体保留 `requireAdministrator` 清单以在启动后访问 IMAPI2。
- 验证：在修复标签后的原路径 `dist-artifacts\fuly-burn-windows-x64-setup.exe` 直接运行静默安装到隔离目录，退出码 0、耗时约 1.09 秒，日志记录 `User privileges: None` 与 `Installation process succeeded`，安装的 `fuly-burn.exe` 为 6,347,776 字节、SHA-256 `57294FFBBEFDA4C470BD81D56ACB19023C77CD1CB70ACAA8E8691A120290F04B`，与 release 一致；静默卸载后隔离目录与 `HKCU` 卸载注册表项均已清除。另在 `crates\target\tools\low-integrity-build-test` 故意设置 Low 标签后运行修改后的构建脚本，脚本自动恢复 Medium 并重新编译出相同 SHA-256 的安装器；该测试目录、日志及临时文件均已清理。未复测交互式安装向导中的点击流程，也未关闭或更改任何安全软件。
- 签名边界：安装器仍为未签名，`Get-AuthenticodeSignature` 不会因修复完整性标签而改变；SmartScreen 发布者警告与 Error 5 是两件事。此前的自签流程验证只确认脚本可附加签名与时间戳，临时证书和产物已移除；真实受信任签名与 CI 签名步骤仍未验证。此次修复不改变 Rust 业务代码或设备权限规则；真实刻录、读取、擦除仍不在本轮验证范围。

### Windows 安装器迁移 cargo-packager / NSIS 验证（2026-12-26，Windows x64，Rust 1.91.1）

- 问题报告：用户运行旧 Inno Setup 安装器后，安装完成页启动应用弹出“无法执行文件：`C:\Users\fu\AppData\Local\Programs\fuly-burn\fuly-burn.exe`；CreateProcess 失败；错误代码 740。请求的操作需要提升。”根因是旧安装器不提权（`PrivilegesRequired=lowest`），而应用带 `requireAdministrator` 清单，普通权限安装器进程不能直接 `CreateProcess` 一个需要提升的可执行文件。此前“正确清单就能从安装器启动”的判断不完整：直接双击 exe 时系统可弹 UAC，但从普通权限父进程发起 `CreateProcess` 会直接得到 740。
- 迁移实现：删除 Inno Setup `.iss` 与 `ChineseSimplified.isl`；`build-installer.ps1` 改用 cargo-packager `0.11.8`（`cargo install cargo-packager --version 0.11.8 --locked` 安装），调用 `--release --packages fuly-burn-fui --formats nsis`，将受管模板生成的安装器复制到 `dist\fuly-burn-windows-x64-setup.exe`。`Cargo.toml` 配置 `formats=["nsis"]`、`installMode="perMachine"`、`languages=["SimpChinese"]`、`compression="lzma"` 与应用图标；工作流安装 cargo-packager 0.11.8 后调用同一脚本。脚本仍校验/恢复输出目录的 Medium 完整性标签。`sign-artifact.ps1` 未改动，仍为可选 Authenticode 步骤；本机最终产物仍未签名（`NotSigned`）。
- 迁移后门禁：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`cargo test --workspace --all-features --locked` 与 `git diff --check` 全部通过；测试为 `fuly-burn-core` 28 项、`fuly-burn-dev` 3 项、`fuly-burn-fui` 35 项通过（另有 1 项 `#[ignore]` 视觉审查快照用例）。`build-installer.ps1` 通过 PowerShell 语法解析，`cargo metadata --no-deps` 能解析新的打包元数据。此次没有改动 Rust 业务代码或新增运行时依赖。
- 本地构建证据：先按旧命令直接执行脚本遇到 PowerShell 执行策略拒绝，改用 `powershell.exe -NoProfile -ExecutionPolicy Bypass -File ...` 后构建成功。最终 `dist\fuly-burn-windows-x64-setup.exe` 为 3,484,258 字节，SHA-256 `DB7E1C3ABC9262DAD446AE70074407393EB0F0AEFD04AFED86858694AD7378D0`，icacls 为 Medium。`mt.exe` 提取外层清单为 `requestedExecutionLevel level="highestAvailable"`；cargo-packager 生成脚本含 `!define INSTALLMODE "perMachine"`、`RequestExecutionLevel highest`（perMachine 分支）、简体中文 MUI 与完成页 `MUI_FINISHPAGE_RUN "$INSTDIR\${MAINBINARYNAME}.exe"`。`makensis` 编译退出码 0；这是语法/构建验证，不等于已点击并完成新安装器流程。
- 旧残留处置：本机发现用户先前运行旧安装器留下的真实每用户副本 `%LOCALAPPDATA%\Programs\fuly-burn`（含旧 exe、`unins000.exe`、`unins000.dat`）、旧用户开始菜单快捷方式与 HKCU 卸载项，且无 `fuly-burn` 进程。先执行其静默卸载参数 `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP-`，退出码 0；随后旧目录、旧快捷方式、HKCU 卸载项均确认不存在，未改用户配置目录。最终 NSIS 配置加入 `preinstall-section`：固定路径存在旧 `unins000.exe` 时先结束旧进程、调用该卸载器，再安装新版本；重跑包装脚本成功，检查生成脚本确认 PreInstall 段已插入，最终安装器 SHA-256 如上。该钩子的 NSIS 编译通过，且其调用的旧卸载器命令已手工实测成功，但钩子自身未在提权的新安装器运行中端到端执行。
- 本轮验证边界：本机会话为 Medium，审批提示不可用，无法在此点击 UAC 完成新 NSIS 安装器的真实安装；因此新的 per-machine 安装目录、所有用户快捷方式、HKLM 卸载器及完成页启动应用在本轮**尚未实测**。先前已验证的是旧 Inno 安装器的每用户安装/卸载历史，不应当作新安装器的验证。真实受信任代码签名证书不在本机，SmartScreen 仍可能警告；未下载或修改安全软件设置。Linux、Windows 7 真机、真实刻录/读取/擦除、GitHub Actions 新工作流均未在本次迁移中验证。

### 验证（2026-12-24，Windows x64，Rust 1.91.1）

- `cargo fmt --all --check` 通过。
- `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` 通过。
- `cargo test --workspace --all-features --locked` 通过：`fuly-burn-core` 23 项、`fuly-burn-dev` 2 项、`fuly-burn-fui` 25 项（其中 1 项是手动触发的视觉审查快照用例，已执行并通过；快照图未提交）。本机测试时把 `TEMP`/`TMP` 指向了工作区 `target` 内的目录，因为直接写系统临时目录时 Rust 测试进程收到 os error 5。
- `cargo build --release -p fuly-burn-fui --locked` 通过，产物 `fuly-burn.exe` 5.94 MB（6,226,432 字节，SHA-256 `DB732285C6D8E02D7BBA25F86E89995A46A3B96B750F62A0A48D8072206CBF39`）。
- `cargo dev` 本机实测：在 `crates/` 下构建并启动了调试版；更新 `theme.rs` 的时间戳后，监听端输出检测到的改动、增量构建 5.28 秒并重启调试版（应用 PID 42056 → 42268，标题「fuly刻录」，进程有响应）。同样需要可写的 `TEMP`/`TMP`（沿用上面的目录重定向）。

### 修复验证（2026-12-25，Windows x64，Rust 1.91.1）

2026-12-24 记录中的手动临时目录重定向现已由 `fuly-burn-dev` 和 `crates/.cargo/config.toml` 接管，不再需要。

- 把 `TEMP`/`TMP`/`TMPDIR` 设为本机不可写的系统临时目录后，`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`cargo test --workspace --all-features --locked` 全部通过：`fuly-burn-core` 23 项、`fuly-burn-dev` 3 项、`fuly-burn-fui` 25 项；1 项 `#[ignore]` 的视觉审查快照用例本轮未运行。
- 在该不可写临时目录环境下清掉 `fuly-burn-fui` 的构建缓存后，`fuly-burn-dev` 首次构建成功（2.28 秒）并启动调试版（PID 46668，标题「fuly刻录」，有响应）；更新 `theme.rs` 时间戳触发监听的增量构建 2.70 秒并重启（PID 47084）。临时文件写入 `crates/target/dev-tmp`。另以不可写的 `TEMP` 强制 `cargo build --package fuly-burn-fui --locked` 重编成功（3.32 秒），确认 Cargo 配置会覆盖环境变量。
- 本轮只验证本机临时目录修复、构建和窗口启动/重启；没有重测真实光盘写入或桌面交互。

### 界面重做验证（2026-12-25，Windows x64，Rust 1.91.1）

- 在 `crates/` 执行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`cargo test --workspace --all-features --locked` 全部通过：`fuly-burn-core` 23 项、`fuly-burn-dev` 3 项、`fuly-burn-fui` 25 项（另有 1 项人工触发的视觉审查快照用例 `#[ignore]`）。
- 以 `FUI_UPDATE_SNAPSHOTS=1` 运行 `render_review_snapshots` 通过，并人工查看了主界面浅/暗、最小窗口、空态、刻录设置、归档设置与进度共 7 张离屏快照；快照仅生成在本地忽略目录，不入库。
- `cargo build --release -p fuly-burn-fui --locked` 通过，产物 `crates/target/release/fuly-burn.exe` 为 6,233,600 字节，SHA-256 `E1B2CADABDC673342718F91D89944065EAFFFBB74D0AED5F969B6CB9CF14BDE9`。
- 本轮没有真实桌面（鼠标/键盘）交互验证，也没有重测真实刻录机、光盘写入或 Linux 构建。### 

### 交互修订与真实设备探测验证（2026-12-25，Windows x64，Rust 1.91.1）

- 在 `crates/` 执行 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`cargo test --workspace --all-features --locked` 全部通过：`fuly-burn-core` 23 项、`fuly-burn-dev` 3 项、`fuly-burn-fui` 27 项（另有 1 项人工触发的视觉审查快照用例 `#[ignore]`）。
- 以 `FUI_UPDATE_SNAPSHOTS=1` 重新运行 `render_review_snapshots` 通过，并人工查看主界面浅/暗、最小窗口、空态、刻录设置、归档设置与进度共 7 张快照；小圆点、较小的标题栏按钮、6px 圆角主按钮、纵向底部品牌区与较轻的弹窗阴影在各个尺寸下都没有遮挡或截断。
- 本机真实只读探测：将继承 Low 标签的构建目录树恢复为 Medium 后，`cargo test -p fuly-burn-core probe_returns_json_list -- --nocapture` 检测到 `HL-DT-ST DVDRAM GP70N`（`accessible: true`、`media_present: true`）。通过 Windows UI Automation 触发调试窗口的“刷新”，侧栏显示该刻录机、光盘 `FULY_DISC`、`DVD+R DL`、可续刻、1 个会话与 489 MB / 4.4 GB，主区域显示 DVD+R DL 与未添加内容。本轮只读探测，没有执行写入、擦除、封盘或弹出。
- 上游 FUI 库测试全量中 191 项通过、1 项与本轮无关的 Windows 剪贴板环境测试失败（`OpenClipboard`，HRESULT 0x800401D0）；跳过该项后 191 项通过、1 项被过滤，动效与按钮相关测试通过。
- `cargo build --release -p fuly-burn-fui --locked` 通过，产物 `crates/target/release/fuly-burn.exe` 为 6,236,160 字节，SHA-256 `DC9FE3A5AD78DE6F730FE82C540CB21B6D60AB8C0E9B75C12308DBACF425DD7D`。
- 仍未在真实桌面用鼠标/键盘测试拖动、双击标题栏与拖放文件；未在 Linux 构建或运行；未验证刻录、擦除、封盘、弹出、授权，也未在真实桌面确认动效手感。

### 分区布局与选项记忆验证（2026-12-25，Windows x64，Rust 1.91.1）

- 在 `crates/` 执行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`cargo test --workspace --all-features --locked` 全部通过：`fuly-burn-core` 23 项、`fuly-burn-dev` 3 项、`fuly-burn-fui` 29 项（另有 1 项人工触发的视觉审查快照用例 `#[ignore]`）。
- 以 `FUI_UPDATE_SNAPSHOTS=1` 重新运行 `render_review_snapshots` 通过，并人工查看了主界面浅/暗、最小窗口、空态、刻录设置、归档设置与进度共 7 张快照；核对两个独立列表、原有常驻条目、10px 按钮圆角、底部对齐及弹窗内容均无截断或重叠。快照仅生成在本地忽略目录，不入库。
- 同级 FUI 上游测试：`cargo test -p fui --lib` 192 项通过，`cargo test -p fui-render` 203 项单元测试与 182 项文档测试通过；`cargo fmt --all` 只把上游 `present/layered.rs` 的一处条件拆成多行（仅格式变化，未提交）。
- `cargo build --release -p fuly-burn-fui --locked` 通过，产物 `crates/target/release/fuly-burn.exe` 为 6,266,368 字节，SHA-256 `EE25F655E987E1AA2D1BBB43FBAE400D27F6F20BE78E2F3B1B1CB735FF873F67`。
- 调试构建在本机用 Windows UI Automation 触发最大化与还原：窗口从 980×760 变为 2576×1408，界面仍完整绘制（含「光盘原有 10 项」列表），随后恢复原尺寸。调试窗口只读显示 `HL-DT-ST DVDRAM GP70N`、`FULY_DISC` 与 10 项原有内容；其中「待刻录 0 项」时原有内容仍常驻，且不再出现逐文件隐藏按钮。本轮没有执行写入、擦除、封盘或弹出。
- 本轮未能以真实鼠标拖动验证两个列表的滚动与快速弹窗淡出手感；Linux 构建与运行、CI 工作流仍未验证。

### 主题蓝校正与文件夹识别验证（2026-12-25，Windows x64，Rust 1.91.1）

- 将浅色主题主蓝按参考图从 `#3F6EE8` 校正为 `#0066CC`；暗色主题主蓝为 `#4D9FFF`，悬停、按下、焦点、选中与视图层语义色同步调整，并核对浅色、暗色文字与控件的对比度。
- 修复 Windows 上系统盘原有内容中的文件夹在列表里显示为普通文件图标的问题：探测完成后在 Rust 侧结合挂载盘的文件系统判断目录，保留下来的名称若没有结尾 `/` 就补上，UI 仍按既有规则映射为文件夹图标。新增覆盖已带后缀、普通文件和真实临时目录的单元测试。
- 在 `crates/` 执行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`cargo test --workspace --all-features --locked` 全部通过：`fuly-burn-core` 25 项、`fuly-burn-dev` 3 项、`fuly-burn-fui` 29 项通过（另有 1 项人工触发的视觉审查快照用例 `#[ignore]`）。
- 以 `FUI_UPDATE_SNAPSHOTS=1` 重新生成并人工查看了 7 张快照，确认新主蓝、按钮圆角、布局及原有内容中的文件夹图标显示正常；快照仅生成在本地忽略目录，不入库。
- `cargo build --release -p fuly-burn-fui --locked` 通过，产物 `crates/target/release/fuly-burn.exe` 为 6,267,904 字节，SHA-256 `2C9124067077EB84907B6AD61E3462EBD9624F8C52C3B1255320BD11ECD43DE8`。
- 调试构建的本机界面截图取样确认渲染主蓝为 `(0, 102, 204)`，没有旧色残留。验证期间本机 `HL-DT-ST DVDRAM GP70N` 从 Windows 的 CD-ROM 设备列表暂时消失，该光驱的盘符不可访问；因此本轮无法对真实光盘的原有内容文件夹图标做端到端实测，只以不依赖光驱的单元测试覆盖。未执行写入、擦除、封盘或弹出。

### 侧栏细节修订验证（2026-12-25，Windows x64，Rust 1.91.1）

- 在 `crates/` 执行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`cargo test --workspace --all-features --locked` 全部通过：`fuly-burn-core` 25 项、`fuly-burn-dev` 3 项、`fuly-burn-fui` 29 项通过（另有 1 项人工触发的视觉审查快照用例 `#[ignore]`）。
- 以 `FUI_UPDATE_SNAPSHOTS=1` 重新生成 8 张视觉审查快照，新增 `main-hover`（选中设备被鼠标悬停）并人工查看了主界面浅/暗、最小窗口、空态及该悬停态；确认 48px 品牌标带轻微阴影且不遮挡文字，选中设备行不再出现灰色胶囊，文字左缘位置不变。快照仅生成在本地忽略目录，不入库。
- `cargo build --release -p fuly-burn-fui --locked` 通过，产物 `crates/target/release/fuly-burn.exe` 为 6,273,024 字节，SHA-256 `C5F59B4DDE283DF60767DF0D6F9842841D1B26E21A5A380C46E7CE6CD1CE1CDD`。
- 调试构建启动后以 Windows UI Automation 读取窗口；验证期间本机 `HL-DT-ST DVDRAM GP70N` 的 PnP 状态为 `Unknown`，应用按预期显示「未发现刻录机」，因此选中设备的悬停效果由 Harness 的 `hover` 快照验证，未做本轮真实鼠标点击复测。未执行写入、擦除、封盘、弹出或授权。

### 归档提示条与主按钮圆角验证（2026-12-25，Windows x64，Rust 1.91.1）

- `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`cargo test --workspace --all-features --locked` 全部通过：`fuly-burn-core` 25 项、`fuly-burn-dev` 3 项、`fuly-burn-fui` 29 项通过（另有 1 项人工触发的视觉审查快照用例 `#[ignore]`）。
- 重新生成并人工查看主界面浅色、暗色、最小窗口快照，确认归档提示条底色比选中设备行更浅、文件夹入口与「更改设置」清晰可读；底部「开始刻录」主按钮呈完整胶囊形，图标和文字居中、没有溢出或裁切，禁用态和其他按钮仍保持 10px 圆角。快照仅生成本地忽略目录，不入库。
- `cargo build --release -p fuly-burn-fui --locked` 通过，产物 `crates/target/release/fuly-burn.exe` 为 6,274,048 字节（SHA-256 `1C21CA29E06A4F0709676E3E957ACFD70DACE49CCD0180108C30A7288E495E18`）；本轮未再执行真机刻录、擦除、封盘、弹出或授权，本机光驱的 PnP 状态仍为 `Unknown`。
- 上述归档提示条与「更改设置」入口随后按用户要求移除，改为主界面复选框；下节为最终状态验证。

### 快捷选项与复选框验证（2026-12-25，Windows x64，Rust 1.91.1）

- `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`cargo test --workspace --all-features --locked` 全部通过：`fuly-burn-core` 25 项、`fuly-burn-dev` 3 项、`fuly-burn-fui` 30 项通过（另有 1 项人工触发的视觉审查快照用例 `#[ignore]`）。
- 新增 `main_panel_checkboxes_drive_archive_and_hide_options`，并在既有测试中断言移除日期归档提示条、文件夹入口与「更改设置」按钮，主界面和刻录设置共享同一份选项状态。
- 重新生成并人工查看主界面浅色、暗色、最小窗口和空态快照：日期归档提示条和「更改设置」不再出现，「日期归档」「隐藏文件」复选框位于「清空」左侧，在最小窗口 720×560 下仍完整显示且没有重叠或截断；主界面原有内容和底部胶囊按钮保持正常。快照仅生成本地忽略目录，不入库。
- `cargo build --release -p fuly-burn-fui --locked` 通过，产物 `crates/target/release/fuly-burn.exe` 为 6,254,592 字节（SHA-256 `B219601D3F2BCD6D037457E0AAA1772590F06D98CB3F2F83231E8A1DBB2407EC`）。本轮未执行真实刻录、擦除、封盘、弹出或授权；Linux 构建与运行仍未验证。

### 界面主题切换验证（2026-12-25，Windows x64，Rust 1.91.1）

- 在 `crates/` 执行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`cargo test --workspace --all-features --locked` 全部通过：`fuly-burn-core` 25 项、`fuly-burn-dev` 3 项、`fuly-burn-fui` 35 项通过（另有 1 项人工触发的视觉审查快照用例 `#[ignore]`）。
- 新增主题偏好文件单测 3 项（缺失回退自动跟随、三个取值往返、非法 JSON/取值回退）与无窗口交互测试 2 项（默认跟随系统、在设置中切换草稿只预览不改已保存值、保存后重启状态恢复、取消/恢复默认/保存的边界）；这些测试不读写真实用户配置。
- 以 `FUI_UPDATE_SNAPSHOTS=1` 重新运行 `render_review_snapshots` 通过，并人工查看设置浅色、设置暗色、最小窗口设置与暗色主界面；主题分段控件位于归档分组下方，三选项在 980×760 与最小 720×560 窗口下完整显示、无截断，暗色主界面保持可读。快照仅生成本地忽略目录，不入库。
- 真实桌面调试窗口的 Windows UI Automation 隔离验证：为调试进程设置临时 `APPDATA`（未读取或改写真实用户配置），首次启动为浅色且设置内选中「自动跟随」；打开设置选择「暗色」立即切到暗色预览；保存后临时目录生成 `fuly-burn/appearance-settings.json`，内容为 `"appearance": "dark"`。关闭后用同一临时 `APPDATA` 重启，主界面直接以暗色启动，设置内选中「暗色」；切到「亮色」仅预览，点「取消」回到暗色；再选「自动跟随」并保存回到浅色，文件内容为 `"appearance": "system"`。验证结束关闭隔离窗口并删除临时目录；未操作本机原有的其他 `fuly-burn` 窗口。
- 上述交互通过 Windows UI Automation 完成，不是物理鼠标/键盘操作；未在实机切换 Windows 系统明暗模式验证运行中自动跟随变化（由无窗口测试覆盖 `system_dark` 变更），Linux 构建与运行仍未验证。
- `cargo build --release -p fuly-burn-fui --locked` 通过，产物 `crates/target/release/fuly-burn.exe` 为 6,292,992 字节（SHA-256 `BAE539F7E866D86A3ACB2124BB658BBA709BB4264E6AA24CDCDB4AE149E9B467`）。本轮未执行真实刻录、擦除、封盘、弹出或授权。

### GitHub Actions 验证（2026-12-25，Windows x64 / Linux x64）

- 提交 `8df3e5c29b239c7922a69100152d05ea2f602a4a` 的 [build run 51792103970](https://github.com/ifui/fuly-burn/actions/runs/51792103970) 在 GitHub 托管 runner 上通过：`build (windows-x64)` 与 `build (linux-x64)` 均成功完成 Format、Clippy（`-D warnings`）、Test、Release build、Package 与 Upload artifact，并生成 `fuly-burn-windows-x64`、`fuly-burn-linux-x64` 两个 artifact。工作流使用公开的 `ifui/fui` 固定提交 `51caf83f2bfb9165e0cf4e46357a7a737e5b1d35` 与内置 `github.token` 检出。未下载或运行 CI 产出的 artifact。
- 同轮在 WSL（Rust 1.91.1）中用同一套源码执行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`cargo test --workspace --all-features --locked` 均通过：`fuly-burn-core` 25 项、`fuly-burn-dev` 3 项、`fuly-burn-fui` 35 项，另有 1 项 `#[ignore]` 视觉快照用例未运行。这是自动化构建与无窗口测试，不是在真实 Linux 桌面启动界面。

### 多平台产物验证（2026-12-25，Windows x64 / Linux x64 / Linux ARM64 / Windows 7 x64）

- （历史记录：ARM64 当时为 `ubuntu-24.04-arm` 原生构建、最高需要 glibc 2.39，已由下节的 glibc 2.23 交叉构建取代。）提交 `5e9f625b89081a1f8bef72bbb41fdda969f0e0c1` 的 [build run 51796426343](https://github.com/ifui/fuly-burn/actions/runs/51796426343) 四个 job 全部成功：`build (windows-x64-portable)`（`windows-latest`）、`build (linux-x64)`（`ubuntu-22.04`）、`build (linux-arm64)`（`ubuntu-24.04-arm`）均通过 Format、Clippy（`-D warnings`）、Test、Release build、Package 与 Upload artifact；`build (windows-x64-win7)`（`windows-latest`）使用 `nightly-2026-12-23` 与 `rust-src`，通过 `cargo build --release -p fuly-burn-fui --locked --target x86_64-win7-windows-msvc --features win7-compat -Z build-std=std,panic_abort`（`RUSTFLAGS=-C target-feature=+crt-static`）、导入表检查、打包与上传。
- 已下载并核对四个 artifact：`fuly-burn-windows-x64-portable` 与 `fuly-burn-windows-x64-win7` 的压缩包各只含一个 `fuly-burn.exe`；前者为 6,294,528 字节（SHA-256 `30EC6E3476DF545A9F583CA077775DE8B07EF96480EA354D72E41DDE94A433AE`），后者为 6,244,864 字节（SHA-256 `5E240EE02E3268EACB751AAEC15865E677580925A6D65F92CD5DE78E841C11F7`）。用 `dumpbin /imports` 检查下载的 Win7 兼容版：DLL 只有 `advapi32`、`comctl32`、`comdlg32`、`dwmapi`、`gdi32`、`imm32`、`kernel32`、`ntdll`、`ole32`、`oleaut32`、`shell32`、`uiautomationcore`、`user32`、`uxtheme`，不含 `combase.dll`、`GetPointerType`、`WaitOnAddress` 或 `ProcessPrng`。
- `fuly-burn-linux-x64.tar.gz` 与 `fuly-burn-linux-arm64.tar.gz` 各只含一个 stripped 的 PIE 可执行文件 `fuly-burn`；`readelf` 确认分别为 ELF64 x86-64 与 ELF64 AArch64，`--version-info` 显示最高需要的 glibc 符号版本分别为 2.35 与 2.39（两者的动态依赖均为 `libgcc_s.so.1`、`libm.so.6`、`libc.so.6`，解释器分别为 `ld-linux-x86-64.so.2` 与 `ld-linux-aarch64.so.1`）。两产物 SHA-256 分别为 `1eb356960255c227baf4a7276f9d13c0372c7154bd4148f44ce33825e65b3cba` 与 `4d9c7370ae6c76a660f2f5f6f560bb6a7b2829acb825f2a5dbdbb55ec01f1680`。
- 同轮本地（Windows x64，Rust 1.91.1）执行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`cargo test --workspace --all-features --locked` 均通过：`fuly-burn-core` 25 项、`fuly-burn-dev` 3 项、`fuly-burn-fui` 35 项，另有 1 项 `#[ignore]` 视觉快照用例未运行。WSL（Rust 1.91.1）执行同样三条命令也通过：`fuly-burn-core` 21 项（Linux 条件编译下的用例数）、`fuly-burn-dev` 3 项、`fuly-burn-fui` 35 项，另有 1 项 `#[ignore]`。
- 本机另以 `rustc 1.103.0-nightly (7e1da703d 2026-12-22)` 按上述 nightly 命令成功构建 Win7 目标（静态 CRT，6,235,136 字节），本机导入表同样只含上述 14 个旧版 DLL。CI 产物与本地构建均未在真实 Windows 7 上运行；Linux ARM64 产物未在 ARM64 设备上执行。

### Linux ARM64 glibc 2.23 兼容验证（2026-12-25）

- 提交 `4c158a76679f4784426f3e908bc73dfcb33ef78a` 的 [build run 51801504152](https://github.com/ifui/fuly-burn/actions/runs/51801504152) 四个 job 全部成功：`build (windows-x64-portable)`、`build (linux-x64)` 通过各自门禁与打包；`build (linux-arm64, glibc 2.23)`（`ubuntu-22.04`）依次通过 Rust 1.91.1 + `aarch64-unknown-linux-gnu`、安装 Zig 0.13 与 `cargo-zigbuild` 0.25.1、`cargo zigbuild --release -p fuly-burn-fui --locked --target aarch64-unknown-linux-gnu.2.23`、AArch64 与 `GLIBC_* ≤ 2.23` 检查、打包与上传；`build (windows-x64-win7)` 继续通过 nightly 构建、导入表检查与打包。
- 已下载 `fuly-burn-linux-arm64` artifact 核对：压缩包内的 `fuly-burn-linux-arm64.tar.gz`（4,962,017 bytes，SHA-256 `c04524c4c76ca92add617e703ecaeae6865262b7e7b4da34412010991531c15b`）只含一个 `fuly-burn`，为 stripped ELF64 AArch64 PIE（解释器 `/lib/ld-linux-aarch64.so.1`），10,711,608 bytes，SHA-256 `bf43e809f6d514271d8579c3931304bdc2c9291955cfb0c66ece069c631c11ca`；`readelf --version-info` 只出现 `GLIBC_2.17` 与 `GLIBC_2.18`，最高需要 glibc 2.18；NEEDED 为 `libm.so.6`、`libpthread.so.0`、`libc.so.6`、`libdl.so.2`，动态符号表不含 `xcb_*`。同轮 `fuly-burn-linux-x64` 产物仍为 ELF64 x86-64、最高需要 glibc 2.35；两个 Windows artifact 的内层压缩包各只含一个 `fuly-burn.exe`。
- 同轮本地 WSL（Rust 1.91.1）用相同的 `cargo zigbuild --release -p fuly-burn-fui --locked --target aarch64-unknown-linux-gnu.2.23` 命令构建成功（2m50s），产物为 10,710,456 bytes（SHA-256 `edce9289f639b06daa53beff87da0fc1a93dc0522deda68eaee7f443ce05f91d`），同样只引用 `GLIBC_2.17`、`GLIBC_2.18`；构建日志确认 `x11rb v0.13.2` 来自同级 FUI 的 `vendor/x11rb`。这些是交叉构建与 ELF 静态检查，未在真实 ARM64 设备或旧发行版上运行。

### 未验证 / 未完成

- 未用真实刻录机、真实光盘验证读取、写入、续刻、擦除、封盘、弹出、授权等硬件行为。
- 未在真实桌面会话中做物理鼠标/键盘交互验证：已通过 Windows UI Automation 在真实调试窗口读取可访问树、触发“刷新”并完成界面主题的切换/保存/重启恢复验证，另有离屏快照人工查看；真实鼠标、键盘、拖放和标题栏在实机的手感与观感仍待确认。
- Linux x64 已在 WSL 中通过格式检查、Clippy、测试，并在 GitHub Actions 的 `ubuntu-22.04` 上通过全部门禁与 release 构建；Linux ARM64 在 `ubuntu-22.04` 上通过 Zig 交叉链接（目标 glibc 2.23，产物最高只引用 `GLIBC_2.18` 符号）以及 AArch64 与符号版本检查，但尚未在真实 Linux 桌面会话中启动并验证界面（含 X11 输入与字体渲染），未在 ARM64 设备或旧发行版上运行，也未在 Linux 上验证刻录硬件行为。
- Windows 7 兼容版只完成构建、导入表检查与打包，尚未在真实 Windows 7 上运行，也未验证其输入法、剪贴板、拖放与弹窗行为。
- Windows x64 安装器已从 Inno Setup 迁移到 cargo-packager / NSIS perMachine；旧 Inno 每用户安装/卸载是历史验证，新 NSIS 安装器仅完成本地点构建与清单/脚本检查，尚未实测 UAC 安装、开始菜单/卸载与完成页启动，安装器与 exe 均未签名。仍未产出 MSI、Linux deb 或 AppImage，Linux 打包资产尚未接入构建。

更早的发布历史见 Git 标签与提交记录。
