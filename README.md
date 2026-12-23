# fuly刻录

轻量跨平台光盘刻录工具，基于 Tauri v1 + Vue 3。为 Windows 与 Linux（含 arm64 架构国产系统）打造，自动识别光盘状态，续刻一步到位。

## 功能

- **CD / DVD / 蓝光** 数据刻录，ISO9660 / Joliet / UDF 文件系统
- **续刻**：默认勾选。空白盘自动走首次写入，已有数据的盘追加新会话，原内容保留
- **光盘状态识别**：空白 / 可续刻 / 已封盘，跨平台统一判定口径；识别盘上原有文件系统（悬停 ⓘ 查看详情）
- **日期归档**：可按设置把新内容放进当天的日期文件夹，默认从 `122301` 这种“日期 + 两位编号”起步，后续依次 `122302`、`122303`…，也可关闭或修改格式
- **原有内容管理**：列出光盘根目录已有文件，可逐项或一键全部隐藏（新会话中不再出现，数据仍保留在盘上）
- **刻录选项**：封盘、卷标、速度、完成后弹出
- **权限**：安装需管理员，日常运行无需提权（Windows 走 IMAPI2；Linux 非 root 可用，支持 pkexec 授权设备）

## 新盘刻录问题的修复

原 shell 脚本对所有盘统一使用 `growisofs -M`（续刻），空白盘必须用 `-Z`（写首个会话），导致新盘刻录失败。本项目按光盘状态自动选择模式：

| 光盘 | Linux | Windows |
|---|---|---|
| 空白盘 | `growisofs -Z` / `cdrecord -data`（不带 `-msinfo`） | IMAPI2 常规写入 |
| 已有数据 | `growisofs -M` / `cdrecord -msinfo` + `-C last,next` | `MultisessionInterfaces` + `ImportFileSystem` |
| 已封盘 | 明确报错，不写入 | 明确报错，不写入 |

Windows 端 IMAPI2 媒体状态按 MSDN 位定义判定（0x2 空白 / 0x10 已封 / 0x40+0x80 可续刻），并以扇区占用做兜底推断。

## 平台实现

- **Windows**：PowerShell + IMAPI2 COM（`MsftDiscMaster2` / `MsftDiscFormat2Data` / `IMAPI2FS`），脚本以 UTF-8 BOM 内嵌发布，无需额外依赖
- **Linux**：`growisofs`、`genisoimage`/`mkisofs`、`cdrecord`/`cdrskin`/`wodim`、`xorriso`（状态探测与文件列表，可选）、`dvd+rw-mediainfo`、`blkid`、`eject`、`udisks2`

## 构建

```bash
npm install          # 安装依赖
npm run desktop:dev  # 开发调试
npm run desktop:build  # 打包（Windows 产出 MSI/NSIS，Linux 产出 deb/AppImage）
```

Linux 打包使用 `src-tauri/tauri.linux.conf.json`（ASCII 包名 `fuly-burn`），桌面显示名仍为「fuly刻录」。

## 持续集成

`.github/workflows/build.yml` 推送 `v*` 标签或手动触发，产出：

- `FulyBurn_<版本>_windows-x64.msi` / `-setup.exe`
- `FulyBurn_<版本>_linux-x64.deb` / `.AppImage`
- `FulyBurn_<版本>_linux-arm64.deb` / `.AppImage`（Ubuntu 20.04 arm64 容器 + Rust 1.77.2，glibc 要求低，适配麒麟/统信）

## 发版前改版本号

版本号以 `package.json` 为唯一来源，一条命令同步其余各处：

```bash
npm run bump -- patch   # 递增补丁号，也可以写 minor / major
npm run bump -- 0.7.0   # 直接指定版本号
```

加 `--dry-run` 可以先看哪些文件会变而不写入。

脚本会同步更新 `package-lock.json`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock` 和 `src-tauri/tauri.conf.json`；界面上的版本号在构建时从 `package.json` 注入，CI 产物名读取 `tauri.conf.json`。确认改动无误后提交并打 `v<版本>` 标签即可触发发布构建。

## 目录结构

```
src/                    # Vue 3 前端（单文件打包）
src-tauri/src/main.rs   # Tauri 命令入口
src-tauri/src/linux.rs  # Linux 刻录与探测
src-tauri/src/windows.rs# Windows IMAPI2 封装
src-tauri/src/staging.rs# 刻录前准备目录（硬链接优先，自动清理）
src-tauri/scripts/imapi.ps1  # Windows IMAPI2 脚本（UTF-8 BOM）
.github/workflows/      # 跨平台构建流水线
```

## 说明

- 刻录原盘上已删除的文件只是在新会话中不再显示，数据物理上仍留在盘上（光盘特性）
- 安装（NSIS perMachine / MSI）需要管理员权限；安装后日常使用不需要
- Linux 首次使用若无设备权限，界面内点「授权」即可（`pkexec setfacl/chmod`）
- Linux 安装脚本会校正 `/usr/lib/fuly-burn/fuly-helper` 的执行权限，日常卸载/刻录优先走免密授权，不再反复弹 root 授权框
- 从桌面图标启动时，Linux 的启动日志写入 `~/.local/share/fuly-burn/launch.log`；UOS/Deepin 下若 WebKit 启动失败可先查看该文件
