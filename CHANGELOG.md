# 更新日志

## [未发布] FUI 原生界面

以下改动尚未打标签、尚未发布；`crates/Cargo.toml` 的版本目前仍为 `0.7.0`，下次发版时再决定版本号。

### 变更

- 桌面界面从 Tauri v1 + Vue 3 重写为 FUI（CPU 自绘的 Rust 原生 UI）：新增 `crates/fuly-burn-fui`，不再需要 WebView2 / WebKitGTK、Node、npm 或 Tauri CLI。
- 界面视觉重做：新增 `theme.rs` 的浅色「晴空」/深色「暮蓝」两套 FUI 主题与配色（随系统明暗切换），改为渐变背景、径向光晕、半透明面板与卡片；侧栏、文件列表、刻录机/光盘状态与关于页使用 FUI 图标集。配色与布局气质参考 Winc 的设计，未使用其代码或资源（Winc 为 GPL-3.0）。
- 窗口改为无边框透明窗口 + 自绘标题栏：标题、最小化、最大化/还原、关闭按钮由 FUI 绘制；保留标题栏拖动、双击最大化、右键窗口菜单与 Windows 11 贴靠布局按钮提示。FUI 目前没有系统背景模糊，「毛玻璃」观感由纯 CPU 的渐变、光晕和半透明色层合成。
- 新增 `fuly-burn-dev` 与 `cargo dev`（在 `crates/` 目录下运行）：监听本仓库界面/内核源码与同级 FUI 的 `crates/*/src`，保存后增量重建并重启调试版；仍是重启应用，不是进程内热补丁，界面状态不保留。
- 作者元数据由 `xiaofu` 改为 `ifui`（`fuly-burn-core`、`fuly-burn-fui`、`fuly-burn-dev` 的 `authors`）。
- 原 `src-tauri` 的业务逻辑抽到 `crates/fuly-burn-core`（设备/光盘探测、暂存归档、刻录、擦除、授权），公开函数与原 Tauri 命令一一对应；业务规则未改。
- 删除 Tauri / Vue 外壳：`src-tauri/`（含 `kylin-v4` 的 WebView 运行时适配）、`src/`、`package.json`、`package-lock.json`、`vite.config.ts`、`index.html`、旧的 `scripts/bump-version.mjs`。
- 归档设置从 WebView `localStorage` 改为用户配置目录中的 `fuly-burn/archive-settings.json`，仅在用户保存设置时写入。
- 工作流 `.github/workflows/build.yml` 改为原生 Rust：Windows x64 / Linux x64 各自格式化检查、Clippy、测试与 release 构建；移除 MSI / NSIS / AppImage / deb 打包步骤。
- 版本号唯一来源改为 `crates/Cargo.toml` 的 `[workspace.package] version`，三个 crate 使用 `version.workspace = true`。
- Linux 的 udev / sudoers / 特权助手 / desktop 模板迁移到 `crates/fuly-burn-fui/packaging/linux/`，尚未接入新的打包流程。
- 新增内嵌的 512×512 应用图标（PNG）与窗口 `app_id`。

### 修复

- Windows 下并发调用 IMAPI2 脚本释放时会读到被截断的文件：改为 `OnceLock`，每个进程只释放一次。
- `cargo dev` 在系统临时目录不可写的终端里编译依赖时会报 rustc `couldn't create a temp dir ... (os error 5)`：`fuly-burn-dev` 现在把构建子进程与调试版的 `TEMP`/`TMP`/`TMPDIR` 指向 Cargo 目标目录内的 `dev-tmp`，`crates/.cargo/config.toml` 也让工作区 rustc 使用 `crates/target`，无需手动重定向。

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

### 未验证 / 未完成

- 未用真实刻录机、真实光盘验证读取、写入、续刻、擦除、封盘、弹出、授权等硬件行为。
- 未在真实桌面会话中目视界面或做鼠标/键盘交互验证：本机会话处于锁屏，只核对了窗口元数据与离屏快照；自绘标题栏按钮、透明窗口的真实观感仍待实机确认。
- Linux 尚未在本机构建或运行；GitHub Actions 新工作流尚未实际运行（需要 `FUI_REPO_TOKEN` secret）。
- 未产出安装包；Linux 打包资产尚未接入构建。

更早的发布历史见 Git 标签与提交记录。
