use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;

use crate::model::{PathInfo, PrivilegeInfo};

/// 在 PATH 中查找可执行文件。
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn which(program: &str) -> Option<PathBuf> {
    let direct = Path::new(program);
    if direct.components().count() > 1 {
        return if direct.is_file() {
            Some(direct.to_path_buf())
        } else {
            None
        };
    }
    // 桌面会话启动的应用 PATH 可能很短（甚至没有 /bin），补上系统标准目录
    let path = std::env::var_os("PATH").unwrap_or_default();
    // Windows 下没有下面的 unix 补目录分支，mut 只在 unix 编译时用到
    #[allow(unused_mut)]
    let mut dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    #[cfg(unix)]
    {
        for dir in [
            "/usr/local/bin",
            "/usr/bin",
            "/bin",
            "/usr/local/sbin",
            "/usr/sbin",
            "/sbin",
        ] {
            let dir = PathBuf::from(dir);
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
    }
    // Homebrew（Apple Silicon 在 /opt/homebrew）与 MacPorts 的工具不在桌面应用
    // 默认的精简 PATH 里；查找刻录工具时一并搜索。
    #[cfg(target_os = "macos")]
    {
        for dir in [
            "/opt/homebrew/bin",
            "/opt/homebrew/sbin",
            "/opt/local/bin",
            "/opt/local/sbin",
        ] {
            let dir = PathBuf::from(dir);
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
    }
    for dir in dirs {
        let plain = dir.join(program);
        if plain.is_file() {
            return Some(plain);
        }
        #[cfg(windows)]
        {
            for ext in ["exe", "cmd", "bat", "com"] {
                let cand = dir.join(format!("{program}.{ext}"));
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    None
}

/// 从一组候选工具里挑第一个存在的。
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn pick(tools: &[&str]) -> Option<String> {
    tools
        .iter()
        .find(|t| which(t).is_some())
        .map(|t| (*t).to_string())
}

fn base_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW：避免刻录时弹出一连串控制台窗口。
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(unix)]
    {
        cmd.env("LC_ALL", "C").env("LANG", "C");
    }
    #[cfg(target_os = "macos")]
    {
        // growisofs 会自己再调用 genisoimage / mkisofs，cdrecord 等工具也可能调用
        // 同目录的辅助程序；给子进程补上 Homebrew / MacPorts 的目录。
        cmd.env("PATH", macos_tool_path());
    }
    cmd
}

/// 生成 macOS 子进程（包括 root 侧的包装脚本）需要的 PATH：
/// 桌面应用的精简 PATH 里没有 Homebrew / MacPorts，而 growisofs 还会再调用
/// 同目录下的 mkisofs 等辅助程序。
#[cfg(target_os = "macos")]
pub(crate) fn macos_tool_path() -> String {
    let mut dirs: Vec<PathBuf> = [
        "/opt/homebrew/bin",
        "/opt/homebrew/sbin",
        "/usr/local/bin",
        "/usr/local/sbin",
        "/opt/local/bin",
        "/opt/local/sbin",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
    }
    std::env::join_paths(dirs)
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// 生成 POSIX shell 能安全解析的单引号字面量（macOS 的管理员包装脚本使用）。
#[cfg(any(target_os = "macos", test))]
pub(crate) fn sh_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// 把字符串转成 AppleScript 双引号字面量的内容（`do shell script` 使用）。
#[cfg(any(target_os = "macos", test))]
pub(crate) fn applescript_string(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

/// 同步执行命令并合并 stdout / stderr。
pub fn run_capture(program: &str, args: &[&str]) -> Option<(String, i32)> {
    // 桌面会话的精简 PATH 可能找不到 Homebrew 工具；先按 which 的搜索范围解析成
    // 绝对路径再启动（run_stream 的调用方已自行解析路径）。
    let resolved = if program.contains('/') {
        program.to_string()
    } else {
        which(program)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| program.to_string())
    };
    let mut cmd = base_command(&resolved);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let out = cmd.output().ok()?;
    let mut text = String::from_utf8_lossy(&out.stdout).to_string();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    Some((text, out.status.code().unwrap_or(-1)))
}

fn spawn_reader<R: Read + Send + 'static>(mut reader: R, tx: Sender<String>) {
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        let mut pending: Vec<u8> = Vec::new();
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    for &b in &buf[..n] {
                        // growisofs / cdrecord 用 \r 刷新进度，两种换行都要切。
                        if b == b'\n' || b == b'\r' {
                            if !pending.is_empty() {
                                let line = String::from_utf8_lossy(&pending).to_string();
                                pending.clear();
                                let _ = tx.send(line);
                            }
                        } else {
                            pending.push(b);
                        }
                    }
                }
                Err(_) => break,
            }
        }
        if !pending.is_empty() {
            let _ = tx.send(String::from_utf8_lossy(&pending).to_string());
        }
    });
}

/// 流式执行命令：边读输出边回调，同时允许取消。
pub fn run_stream<F>(
    program: &str,
    args: &[String],
    cancel: &AtomicBool,
    mut on_line: F,
) -> Result<i32, String>
where
    F: FnMut(String),
{
    let mut cmd = base_command(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("无法启动 {program}：{e}"))?;
    let stdout = child.stdout.take().ok_or("无法读取进程输出")?;
    let stderr = child.stderr.take().ok_or("无法读取进程输出")?;
    let (tx, rx) = mpsc::channel::<String>();
    spawn_reader(stdout, tx.clone());
    spawn_reader(stderr, tx.clone());
    drop(tx);

    let mut code: Option<i32> = None;
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("已取消".into());
        }
        match rx.recv_timeout(Duration::from_millis(120)) {
            Ok(line) => on_line(line),
            Err(RecvTimeoutError::Timeout) => {
                if code.is_none() {
                    if let Ok(Some(status)) = child.try_wait() {
                        code = Some(status.code().unwrap_or(-1));
                    }
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    while let Ok(line) = rx.try_recv() {
        on_line(line);
    }
    let exit = match code {
        Some(c) => c,
        None => child
            .wait()
            .map_err(|e| format!("等待进程结束失败：{e}"))?
            .code()
            .unwrap_or(-1),
    };
    Ok(exit)
}

/// 从一行输出里提取百分比，例如 " 12.3% done"。
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn extract_percent(line: &str) -> Option<f64> {
    let idx = line.find('%')?;
    let bytes = line.as_bytes();
    let mut start = idx;
    while start > 0 {
        let c = bytes[start - 1];
        if c.is_ascii_digit() || c == b'.' {
            start -= 1;
        } else {
            break;
        }
    }
    if start == idx {
        return None;
    }
    line[start..idx]
        .parse::<f64>()
        .ok()
        .filter(|v| (0.0..=100.0).contains(v))
}

/// 把卷标转成 ISO9660 可接受的 ASCII 形式。
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn ascii_label(label: &str) -> String {
    let upper = label.trim().to_uppercase();
    let mut out = String::with_capacity(upper.len());
    let mut last_us = false;
    for ch in upper.chars() {
        let c = if ch.is_ascii_alphanumeric() || ch == '-' {
            ch
        } else {
            '_'
        };
        if c == '_' {
            if last_us {
                continue;
            }
            last_us = true;
        } else {
            last_us = false;
        }
        out.push(c);
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "FULY_DISC".to_string()
    } else if trimmed.len() > 32 {
        trimmed[..32].to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn privilege_info() -> PrivilegeInfo {
    #[cfg(target_os = "linux")]
    {
        let uid = run_capture("id", &["-u"])
            .and_then(|(text, _)| text.trim().parse::<u32>().ok())
            .unwrap_or(1);
        let is_admin = uid == 0;
        PrivilegeInfo {
            is_admin,
            platform: "linux".into(),
            detail: if is_admin {
                "当前以 root 权限运行，可直接访问刻录机".into()
            } else {
                "当前为普通用户；若读不到刻录机，可点击“授予访问权限”".into()
            },
            can_elevate: which("pkexec").is_some(),
        }
    }
    #[cfg(target_os = "windows")]
    {
        let script = "([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)";
        let is_admin = run_capture(
            "powershell.exe",
            &["-NoProfile", "-NonInteractive", "-Command", script],
        )
        .map(|(text, _)| text.trim().eq_ignore_ascii_case("true"))
        .unwrap_or(false);
        PrivilegeInfo {
            is_admin,
            platform: "windows".into(),
            detail: if is_admin {
                "已以管理员身份运行".into()
            } else {
                "安装程序默认以管理员权限写入；日常刻录通过 IMAPI2 完成，无需提权".into()
            },
            can_elevate: false,
        }
    }
    #[cfg(target_os = "macos")]
    {
        let is_admin = run_capture("id", &["-u"])
            .and_then(|(text, _)| text.trim().parse::<u32>().ok())
            .map(|uid| uid == 0)
            .unwrap_or(false);
        PrivilegeInfo {
            is_admin,
            platform: "macos".into(),
            detail: if is_admin {
                "当前以管理员身份运行，可直接访问刻录机".into()
            } else {
                "开始刻录或擦除时会弹出系统授权框，需要输入管理员密码".into()
            },
            can_elevate: false,
        }
    }
}

pub fn inspect_paths(paths: &[String]) -> Vec<PathInfo> {
    paths.iter().map(|p| inspect_one(Path::new(p))).collect()
}

fn inspect_one(path: &Path) -> PathInfo {
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string());
    match fs::metadata(path) {
        Ok(meta) if meta.is_dir() => PathInfo {
            path: path.to_string_lossy().to_string(),
            name,
            is_dir: true,
            size: dir_size(path, 0),
            exists: true,
        },
        Ok(meta) => PathInfo {
            path: path.to_string_lossy().to_string(),
            name,
            is_dir: false,
            size: meta.len(),
            exists: true,
        },
        Err(_) => PathInfo {
            path: path.to_string_lossy().to_string(),
            name,
            is_dir: false,
            size: 0,
            exists: false,
        },
    }
}

fn dir_size(path: &Path, depth: u32) -> u64 {
    if depth > 64 {
        return 0;
    }
    let mut total = 0u64;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let child = entry.path();
            match entry.file_type() {
                Ok(ft) if ft.is_dir() => total += dir_size(&child, depth + 1),
                Ok(ft) if ft.is_file() => total += entry.metadata().map(|m| m.len()).unwrap_or(0),
                Ok(ft) if ft.is_symlink() => {
                    // 符号链接只统计目标文件大小，目录不递归，避免环。
                    if let Ok(meta) = fs::metadata(&child) {
                        if meta.is_file() {
                            total += meta.len();
                        }
                    }
                }
                _ => {}
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_progress_percent() {
        assert_eq!(extract_percent("  0.4% done, estimate finish"), Some(0.4));
        assert_eq!(
            extract_percent("Track 01: 100 of 700 MB written ( 14.3%)"),
            Some(14.3)
        );
        assert_eq!(extract_percent("no progress here"), None);
        assert_eq!(extract_percent("150.0%"), None);
    }

    #[test]
    fn sanitizes_volume_labels() {
        assert_eq!(ascii_label("My Disc 2024"), "MY_DISC_2024");
        assert_eq!(ascii_label("   "), "FULY_DISC");
        assert_eq!(ascii_label("小付 刻录"), "FULY_DISC");
        assert_eq!(ascii_label("a".repeat(40).as_str()).len(), 32);
    }

    #[test]
    fn shell_quotes_paths_with_spaces_and_apostrophes() {
        assert_eq!(sh_quote("plain"), "'plain'");
        assert_eq!(sh_quote("a b"), "'a b'");
        assert_eq!(sh_quote("it's"), "'it'\\''s'");
        assert_eq!(sh_quote(""), "''");
    }

    #[test]
    fn escapes_applescript_string_literals() {
        assert_eq!(
            applescript_string(r#"say "hi" \ bye"#),
            r#"say \"hi\" \\ bye"#
        );
    }
}
