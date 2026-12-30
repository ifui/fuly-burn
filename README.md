# fuly刻录

fuly刻录是一款轻量、跨平台的光盘刻录工具，支持 Windows 与 Linux，可把文件和文件夹刻录到 CD、DVD、蓝光数据光盘。使用 Rust 编写，界面为 FUI 原生自绘，不依赖 WebView、浏览器或 GPU；应用不联网、无遥测。

## 主要功能

- 支持 CD / DVD / 蓝光数据刻录（ISO9660 / Joliet / UDF）
- 自动识别空白盘、可续刻光盘与已封盘；已有数据的盘可续刻并保留原内容
- 列出光盘原有内容，刻录时可选择隐藏
- 日期归档：新内容自动归入当天的日期文件夹
- 可设置卷标、写入速度、封盘、完成后弹出等刻录选项
- 支持浅色 / 深色 / 跟随系统主题，并记住上次使用的写入选项

## 下载

在 [GitHub Releases](https://github.com/ifui/fuly-burn/releases) 下载对应平台的版本（同一 Release 还附带 `SHA256SUMS.txt` 校验文件）：

| 平台 | 下载文件 | 说明 |
| --- | --- | --- |
| Windows x64 | `fuly-burn_<version>_windows-x64-portable.exe` | 便携版，运行即用 |
| Windows x64 | `fuly-burn_<version>_windows-x64-setup.exe` | 安装版，仅在安装阶段请求管理员权限 |
| Windows 7 x64 | `fuly-burn_<version>_windows-x64-win7-compat.exe` | 实验兼容版 |
| Linux x64 | `fuly-burn_<version>_amd64.deb` / `fuly-burn_<version>_x86_64.AppImage` | `.deb` 安装包或免安装 AppImage |
| Linux ARM64 | `fuly-burn_<version>_arm64.deb` / `fuly-burn_<version>_aarch64.AppImage` | 同上，适用于 ARM64 设备 |

发布产物尚未做受信任的代码签名：Windows 可能弹出 SmartScreen 提示，请确认文件来源后再运行。

## 快速上手

1. 下载并启动对应平台的版本。
2. 插入空白或可续写的 CD / DVD / 蓝光光盘，在左侧列表选择刻录机。
3. 把要刻录的文件或文件夹直接拖进窗口，加入「待刻录内容」。
4. 在待刻录标题行可按需勾选「日期归档」「隐藏文件」。
5. 点击「开始刻录」，在「刻录设置」中确认卷标、速度、封盘等选项，再点「开始」等待刻录完成。

Linux 下安装或运行：

```bash
# Debian / Ubuntu 等（ARM64 把 amd64 换成 arm64）
sudo dpkg -i fuly-burn_<version>_amd64.deb

# 或直接运行 AppImage（ARM64 把 x86_64 换成 aarch64）
chmod u+x fuly-burn_<version>_x86_64.AppImage
./fuly-burn_<version>_x86_64.AppImage
```

`.deb` 安装时会一并配置光驱权限与受限提权助手，之后刻录无需反复输入管理员密码；AppImage 缺少设备权限时，可在界面内点击「授权」。Linux 需要系统已安装 `growisofs`、`genisoimage`/`mkisofs`、`cdrecord`/`cdrskin`/`wodim`、`xorriso`、`eject` 等刻录工具。

## 说明

- 续刻时选择「隐藏原有内容」，只是让原文件不在新会话中显示，数据仍保留在光盘上。
- Linux 上由 Windows 格式化写入的 UDF-only 光盘无法续刻，界面会在开始前提示；可擦写盘取消「续刻」后可擦除重刻。
- macOS 版本的适配与构建暂时停用，当前只提供 Windows 与 Linux 版本。
- 真实刻录机、真实光盘读写与真实桌面环境尚未完成全部平台的实机验证，请先备份重要数据。

## 许可

本项目采用 [Apache License 2.0](LICENSE) 许可。
