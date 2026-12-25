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

### 修复

- 修复 Linux 构建门禁（2026-12-25）：补齐 Linux 专属刻录路径的 Clippy 告警（`needless_borrow`、`question_mark`、`redundant_closure`、`too_many_arguments`、`collapsible_if`），并将 FUI 固定提交更新为 `51caf83f2bfb9165e0cf4e46357a7a737e5b1d35`，修复 FUI 平台目录拆分后 Linux 模块的可见性与导入，恢复 Linux 编译。
- Windows 下并发调用 IMAPI2 脚本释放时会读到被截断的文件：改为 `OnceLock`，每个进程只释放一次。
- `cargo dev` 在系统临时目录不可写的终端里编译依赖时会报 rustc `couldn't create a temp dir ... (os error 5)`：`fuly-burn-dev` 现在把构建子进程与调试版的 `TEMP`/`TMP`/`TMPDIR` 指向 Cargo 目标目录内的 `dev-tmp`，`crates/.cargo/config.toml` 也让工作区 rustc 使用 `crates/target`，无需手动重定向。
- 设备探测失败不再显示成“未发现刻录机”：刷新设备失败时，侧栏显示“无法检测刻录机”、具体错误与“请检查连接与权限后点击刷新”，不再伪装成空列表。
- 修复受限终端启动的调试版看不到真实刻录机：低完整性进程会被 Windows IMAPI2 拒绝打开刻录机。`cargo dev` 启动前会把调试版恢复为 Medium 完整性级别；构建目录本身继承 Low 标签时，需要从普通权限终端把目标目录树恢复为 Medium。
- 修复最大化窗口后界面空白：同步 FUI 提交 `470d8d076f9b9b7e117a2a38b7e9f51e48fe7621`，分层窗口在最大化时按外框尺寸重建并复用帧缓存、覆盖不可见边框，工作流 `FUI_REF` 与 README 的验证提交同步更新。
- 改善弹窗淡入淡出的顿挫：弹层使用 EaseInOut 缓动，应用关闭弹窗后仍声明该弹窗直到淡出结束；同时降低弹窗阴影权重并修正底部品牌行距。
- 主题蓝按参考图从 `#3F6EE8` 校正为 `#0066CC`（暗色主题主蓝为 `#4D9FFF`），并同步悬停、按下、焦点、选中与视图层的语义色。
- 修复 Windows 原有光盘内容列表把文件夹显示成普通文件的问题：IMAPI2 根目录返回的目录条目缺少 `/` 后缀时，按已挂载的光盘盘符读取文件系统属性补齐目录标记，不覆盖已有标记；界面据此恢复文件夹图标与名称。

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
- 未产出 MSI / deb / AppImage 等安装包：Windows 产物是内含单个 exe 的便携 zip，Linux 是 tar.gz；Linux 打包资产尚未接入构建。

更早的发布历史见 Git 标签与提交记录。
