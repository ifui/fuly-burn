//! `cargo dev`：监听本仓库与同级 FUI 源码，增量重建并重启调试版。
//!
//! 这不是进程内热补丁：每次保存会结束旧的调试版窗口，重新运行
//! `cargo build --package fuly-burn-fui`，再启动新的调试版窗口；界面里的
//! 运行状态（已选文件、设置草稿等）不会保留。

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, SystemTime};

/// 两次扫描之间的间隔。
const POLL_INTERVAL: Duration = Duration::from_millis(250);
/// 检测到改动后，等待写入停止的最长时间；编辑器连续保存多个文件时会用到。
const SETTLE_LIMIT: Duration = Duration::from_millis(2_000);

type Snapshot = BTreeMap<PathBuf, (u64, Option<SystemTime>)>;

fn main() {
    if let Err(error) = run() {
        eprintln!("[dev] 无法继续：{error}");
        std::process::exit(1);
    }
}

fn run() -> io::Result<()> {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or_else(|| io::Error::other("找不到 crates 目录"))?
        .to_path_buf();
    let repo = workspace
        .parent()
        .ok_or_else(|| io::Error::other("找不到仓库根目录"))?
        .to_path_buf();
    let cargo = env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"));
    let exe = app_path(&workspace);
    let temp = dev_temp_dir(&workspace);
    fs::create_dir_all(&temp).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("无法创建临时目录 {}：{error}", temp.display()),
        )
    })?;
    let roots = watch_roots(&workspace, &repo);
    let mut snapshot = scan(&roots);

    println!("[dev] fuly-burn 开发模式");
    println!(
        "[dev] 监听 {} 个文件（本仓库源码 + 同级 FUI 的 crates/*/src）",
        snapshot.len()
    );
    println!("[dev] 保存改动后自动重建并重启调试版；关闭应用窗口或按 Ctrl+C 结束。");

    let mut app: Option<Child> = None;
    if build(&cargo, &workspace, &temp) {
        match spawn_app(&exe, &workspace, &temp) {
            Ok(child) => app = Some(child),
            Err(error) => eprintln!("[dev] 启动失败（{}）：{error}", exe.display()),
        }
    } else {
        println!("[dev] 首次构建失败，修正并保存后会重试。");
    }
    // 构建可能新增 Cargo.lock 或其它文件；以构建后的状态作为基线，避免刚启动就重建。
    snapshot = scan(&roots);

    loop {
        if let Some(child) = app.as_mut()
            && let Some(status) = child.try_wait()?
        {
            println!("[dev] 应用已退出（{status}），停止监听。");
            return Ok(());
        }

        let current = scan(&roots);
        let changes = changed(&snapshot, &current);
        if changes.is_empty() {
            snapshot = current;
            thread::sleep(POLL_INTERVAL);
            continue;
        }

        println!("[dev] 检测到改动：{}", changes[0].display());
        let mut stable = current;
        let mut waited = Duration::ZERO;
        while waited < SETTLE_LIMIT {
            thread::sleep(POLL_INTERVAL);
            waited += POLL_INTERVAL;
            let next = scan(&roots);
            if next == stable {
                break;
            }
            stable = next;
        }

        stop(&mut app);
        if build(&cargo, &workspace, &temp) {
            match spawn_app(&exe, &workspace, &temp) {
                Ok(child) => {
                    app = Some(child);
                    println!("[dev] 已启动调试版：{}", exe.display());
                }
                Err(error) => eprintln!("[dev] 启动失败（{}）：{error}", exe.display()),
            }
        } else {
            println!("[dev] 构建失败，修正并保存后会重试。");
        }
        snapshot = scan(&roots);
    }
}

/// 需要监听的文件与目录：本仓库界面/内核源码与 assets，再加同级 FUI 的各 crate 源码。
fn watch_roots(workspace: &Path, repo: &Path) -> Vec<PathBuf> {
    let mut roots = vec![
        workspace.join("Cargo.toml"),
        workspace.join("Cargo.lock"),
        workspace.join("fuly-burn-fui/src"),
        workspace.join("fuly-burn-fui/assets"),
        workspace.join("fuly-burn-fui/Cargo.toml"),
        workspace.join("fuly-burn-core/src"),
        workspace.join("fuly-burn-core/Cargo.toml"),
    ];
    if let Ok(entries) = fs::read_dir(workspace) {
        for entry in entries.flatten() {
            let manifest = entry.path().join("Cargo.toml");
            if manifest.is_file() {
                roots.push(manifest);
            }
        }
    }

    let fui = repo.parent().map(|project| project.join("fui"));
    match fui {
        Some(fui) if fui.is_dir() => {
            roots.push(fui.join("Cargo.toml"));
            roots.push(fui.join("Cargo.lock"));
            if let Ok(entries) = fs::read_dir(fui.join("crates")) {
                for entry in entries.flatten() {
                    let src = entry.path().join("src");
                    if src.is_dir() {
                        roots.push(src);
                    }
                }
            }
        }
        Some(fui) => eprintln!(
            "[dev] 未找到同级 FUI 仓库（{}），只监听本仓库源码。",
            fui.display()
        ),
        None => {}
    }
    roots.retain(|root| root.exists());
    roots
}

/// 递归记录每个文件的长度与修改时间；进入目标目录前的任何改动都算变化。
fn scan(roots: &[PathBuf]) -> Snapshot {
    let mut snapshot = Snapshot::new();
    for root in roots {
        let Ok(meta) = fs::metadata(root) else {
            continue;
        };
        if meta.is_dir() {
            walk(root, &mut snapshot);
        } else if meta.is_file() {
            snapshot.insert(root.clone(), stamp(&meta));
        }
    }
    snapshot
}

fn walk(dir: &Path, snapshot: &mut Snapshot) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if !skipped(&path) {
                walk(&path, snapshot);
            }
        } else if kind.is_file() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            snapshot.insert(path, stamp(&meta));
        }
    }
}

fn stamp(meta: &fs::Metadata) -> (u64, Option<SystemTime>) {
    (meta.len(), meta.modified().ok())
}

fn skipped(dir: &Path) -> bool {
    matches!(
        dir.file_name().and_then(|name| name.to_str()),
        Some("target" | ".git" | "node_modules")
    )
}

/// 返回相对于 `before` 被修改、删除或新增的文件路径。
fn changed(before: &Snapshot, after: &Snapshot) -> Vec<PathBuf> {
    let mut paths = BTreeSet::new();
    for (path, stamp) in before {
        if after.get(path) != Some(stamp) {
            paths.insert(path.clone());
        }
    }
    for path in after.keys() {
        if !before.contains_key(path) {
            paths.insert(path.clone());
        }
    }
    paths.into_iter().collect()
}

fn build(cargo: &OsString, workspace: &Path, temp: &Path) -> bool {
    println!("[dev] 构建 fuly-burn-fui（debug）…");
    let mut command = Command::new(cargo);
    command
        .args(["build", "--package", "fuly-burn-fui"])
        .current_dir(workspace);
    redirect_temp(&mut command, temp);
    let result = command.status();
    match result {
        Ok(status) => status.success(),
        Err(error) => {
            eprintln!("[dev] 无法执行 cargo：{error}");
            false
        }
    }
}

fn app_path(workspace: &Path) -> PathBuf {
    target_dir(workspace)
        .join("debug")
        .join(["fuly-burn", env::consts::EXE_SUFFIX].concat())
}

fn target_dir(workspace: &Path) -> PathBuf {
    match env::var_os("CARGO_TARGET_DIR") {
        Some(dir) => {
            let dir = PathBuf::from(dir);
            if dir.is_relative() {
                workspace.join(dir)
            } else {
                dir
            }
        }
        None => workspace.join("target"),
    }
}

/// 构建和调试版都不依赖系统临时目录：它在部分受限终端里不可写，
/// 会让 rustc 报 `couldn't create a temp dir: os error 5`。
fn dev_temp_dir(workspace: &Path) -> PathBuf {
    target_dir(workspace).join("dev-tmp")
}

fn redirect_temp(command: &mut Command, temp: &Path) {
    command
        .env("TEMP", temp)
        .env("TMP", temp)
        .env("TMPDIR", temp);
}

fn spawn_app(exe: &Path, workspace: &Path, temp: &Path) -> io::Result<Child> {
    ensure_app_integrity(exe)?;
    let mut command = Command::new(exe);
    command.current_dir(workspace);
    redirect_temp(&mut command, temp);
    command.spawn()
}

/// Windows 会把低完整性标签继承给由受限终端启动的构建产物，而 IMAPI2 拒绝从低完整性
/// 进程打开刻录机。应用正常以普通（Medium）完整性运行，所以这里只恢复调试版自身的标签。
#[cfg(windows)]
fn ensure_app_integrity(exe: &Path) -> io::Result<()> {
    let output = Command::new("icacls")
        .arg(exe)
        .args(["/setintegritylevel", "Medium"])
        .output()?;
    if output.status.success() {
        Ok(())
    } else {
        let details = String::from_utf8_lossy(&output.stderr);
        Err(io::Error::other(format!(
            "icacls 退出状态 {}：{}",
            output.status,
            details.trim()
        )))
    }
}

#[cfg(not(windows))]
fn ensure_app_integrity(_exe: &Path) -> io::Result<()> {
    Ok(())
}

fn stop(app: &mut Option<Child>) {
    if let Some(mut child) = app.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_reports_added_modified_and_removed_files() {
        let now = SystemTime::UNIX_EPOCH;
        let before = Snapshot::from([
            (PathBuf::from("same"), (1, Some(now))),
            (PathBuf::from("modified"), (1, Some(now))),
            (PathBuf::from("removed"), (1, Some(now))),
        ]);
        let after = Snapshot::from([
            (PathBuf::from("same"), (1, Some(now))),
            (PathBuf::from("modified"), (2, Some(now))),
            (PathBuf::from("added"), (1, Some(now))),
        ]);
        let expected: BTreeSet<PathBuf> = ["added", "modified", "removed"]
            .into_iter()
            .map(PathBuf::from)
            .collect();
        let actual: BTreeSet<PathBuf> = changed(&before, &after).into_iter().collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn changed_is_empty_for_identical_snapshots() {
        let now = SystemTime::UNIX_EPOCH;
        let snapshot = Snapshot::from([(PathBuf::from("same"), (1, Some(now)))]);
        assert!(changed(&snapshot, &snapshot).is_empty());
    }

    #[test]
    fn child_processes_use_workspace_temp() {
        let temp = Path::new("target").join("dev-tmp");
        let mut command = Command::new("cargo");
        redirect_temp(&mut command, &temp);
        for key in ["TEMP", "TMP", "TMPDIR"] {
            let value = command
                .get_envs()
                .find(|(name, _)| name.to_str() == Some(key))
                .and_then(|(_, value)| value);
            assert_eq!(value, Some(temp.as_os_str()), "{key}");
        }
    }
}
