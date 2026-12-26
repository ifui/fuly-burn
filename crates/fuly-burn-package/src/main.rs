//! Build the Linux `.deb` and `.AppImage` without shell packaging scripts.
//!
//! The AppImage payload is assembled here instead of relying on a target-architecture
//! linuxdeploy plugin: an x86_64 runner can embed the ARM64 runtime and an ARM64 binary.

#[cfg(not(unix))]
fn main() {
    eprintln!("fuly-burn-package 仅支持在 Linux 或 macOS 上运行");
    std::process::exit(1);
}

#[cfg(unix)]
fn main() {
    if let Err(error) = run() {
        eprintln!("fuly-burn-package: {error}");
        std::process::exit(1);
    }
}

#[cfg(unix)]
use std::ffi::OsString;
#[cfg(unix)]
use std::fmt::Write as _;
#[cfg(unix)]
use std::fs::{self, File};
#[cfg(unix)]
use std::io::Read as _;
#[cfg(unix)]
use std::os::unix::fs::{PermissionsExt, symlink};
#[cfg(unix)]
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::Command;
#[cfg(unix)]
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(unix)]
const APP_ID: &str = "com.fu.fuly-burn";
#[cfg(unix)]
const BINARY_NAME: &str = "fuly-burn";
#[cfg(unix)]
const DESKTOP_FILE: &str = "com.fu.fuly-burn.desktop";
#[cfg(unix)]
const ICON_SIZES: &[u32] = &[16, 24, 32, 48, 64, 128, 256, 512];

#[cfg(unix)]
const USAGE: &str = "\
用法：
  fuly-burn-package deb --binary <文件> --target <目标> --resources <目录> --out-dir <目录>
  fuly-burn-package appimage --binary <文件> --target <目标> --resources <目录> --out-dir <目录> [--tools-dir <目录>]

--target 接受 x86_64-* 或 aarch64-*（例如 aarch64-unknown-linux-gnu.2.23）。
--resources 是包含 com.fu.fuly-burn.desktop 和 icons/ 的目录。
AppImage 工具默认缓存到 <out-dir>/.fuly-burn-appimage-tools；需要 curl、sha256sum、
dpkg-deb、mksquashfs、squashfs-tools；构建机上的 appimagetool 与目标架构的解包运行时
来自固定的 AppImage 发布版本，并逐一校验 SHA-256。";

#[cfg(unix)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arch {
    X86_64,
    Aarch64,
}

#[cfg(unix)]
impl Arch {
    fn from_target(target: &str) -> Result<Self, String> {
        if target == "x86_64" || target.starts_with("x86_64-") {
            Ok(Self::X86_64)
        } else if target == "aarch64" || target.starts_with("aarch64-") {
            Ok(Self::Aarch64)
        } else {
            Err(format!(
                "不支持的 --target `{target}`：只支持 x86_64-* 与 aarch64-*"
            ))
        }
    }

    fn deb_arch(self) -> &'static str {
        match self {
            Self::X86_64 => "amd64",
            Self::Aarch64 => "arm64",
        }
    }

    fn appimage_arch(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64",
            Self::Aarch64 => "aarch64",
        }
    }

    fn elf_machine(self) -> u16 {
        match self {
            Self::X86_64 => 0x3e,
            Self::Aarch64 => 0xb7,
        }
    }
}

#[cfg(unix)]
#[derive(Debug)]
struct Options {
    binary: PathBuf,
    target: Arch,
    resources: PathBuf,
    out_dir: PathBuf,
    tools_dir: PathBuf,
}

#[cfg(unix)]
#[derive(Clone, Copy)]
enum Mode {
    Deb,
    AppImage,
}

#[cfg(unix)]
fn parse_args() -> Result<Option<(Mode, Options)>, String> {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if args.is_empty() {
        return Err(format!("缺少子命令\n\n{USAGE}"));
    }
    let first = args[0]
        .to_str()
        .ok_or_else(|| "子命令含非 UTF-8 字符".to_owned())?;
    if first == "-h" || first == "--help" {
        println!("{USAGE}");
        return Ok(None);
    }
    let mode = match first {
        "deb" => Mode::Deb,
        "appimage" => Mode::AppImage,
        other => return Err(format!("未知子命令 `{other}`\n\n{USAGE}")),
    };

    let mut binary = None;
    let mut target = None;
    let mut resources = None;
    let mut out_dir = None;
    let mut tools_dir = None;
    let mut index = 1;
    while index < args.len() {
        let key = args[index]
            .to_str()
            .ok_or_else(|| "选项名含非 UTF-8 字符".to_owned())?;
        if key == "-h" || key == "--help" {
            println!("{USAGE}");
            return Ok(None);
        }
        let value = args
            .get(index + 1)
            .ok_or_else(|| format!("选项 `{key}` 缺少参数值"))?;
        index += 2;
        match key {
            "--binary" => binary = Some(PathBuf::from(value)),
            "--target" => {
                target = Some(Arch::from_target(
                    value
                        .to_str()
                        .ok_or_else(|| "--target 含非 UTF-8 字符".to_owned())?,
                )?);
            }
            "--resources" => resources = Some(PathBuf::from(value)),
            "--out-dir" => out_dir = Some(PathBuf::from(value)),
            "--tools-dir" => tools_dir = Some(PathBuf::from(value)),
            other => return Err(format!("未知选项 `{other}`\n\n{USAGE}")),
        }
    }

    let missing = [
        ("--binary", binary.is_none()),
        ("--target", target.is_none()),
        ("--resources", resources.is_none()),
        ("--out-dir", out_dir.is_none()),
    ];
    let missing: Vec<&str> = missing
        .into_iter()
        .filter_map(|(name, absent)| absent.then_some(name))
        .collect();
    if !missing.is_empty() {
        return Err(format!("缺少必填选项：{}", missing.join("、")));
    }

    let out_dir = out_dir.expect("已检查 --out-dir");
    let tools_dir = tools_dir.unwrap_or_else(|| out_dir.join(".fuly-burn-appimage-tools"));
    Ok(Some((
        mode,
        Options {
            binary: binary.expect("已检查 --binary"),
            target: target.expect("已检查 --target"),
            resources: resources.expect("已检查 --resources"),
            out_dir,
            tools_dir,
        },
    )))
}

#[cfg(unix)]
fn run() -> Result<(), String> {
    let Some((mode, options)) = parse_args()? else {
        return Ok(());
    };
    let binary = fs::canonicalize(&options.binary)
        .map_err(|error| format!("无法读取 --binary {}: {error}", options.binary.display()))?;
    if !binary.is_file() {
        return Err(format!("--binary 不是文件：{}", binary.display()));
    }
    validate_elf_arch(&binary, options.target)?;
    let resources = validate_resources(&options.resources)?;
    fs::create_dir_all(&options.out_dir)
        .map_err(|error| format!("无法创建 --out-dir {}: {error}", options.out_dir.display()))?;
    let out_dir = fs::canonicalize(&options.out_dir)
        .map_err(|error| format!("无法定位 --out-dir {}: {error}", options.out_dir.display()))?;
    let options = Options {
        binary,
        resources,
        out_dir,
        ..options
    };

    let output = match mode {
        Mode::Deb => build_deb(&options)?,
        Mode::AppImage => build_appimage(&options)?,
    };
    let size = fs::metadata(&output)
        .map_err(|error| format!("无法检查产物 {}: {error}", output.display()))?
        .len();
    println!("已生成 {}（{size} 字节）", output.display());
    Ok(())
}

#[cfg(unix)]
fn validate_elf_arch(binary: &Path, target: Arch) -> Result<(), String> {
    let mut file = File::open(binary)
        .map_err(|error| format!("无法打开程序 {}: {error}", binary.display()))?;
    let mut header = [0_u8; 20];
    file.read_exact(&mut header)
        .map_err(|error| format!("无法读取 ELF 文件头 {}: {error}", binary.display()))?;
    if &header[..4] != b"\x7fELF" {
        return Err(format!("程序不是 ELF 文件：{}", binary.display()));
    }
    if header[4] != 2 || header[5] != 1 {
        return Err(format!("程序必须是 64 位小端 ELF：{}", binary.display()));
    }
    let machine = u16::from_le_bytes([header[18], header[19]]);
    if machine != target.elf_machine() {
        return Err(format!(
            "程序的 ELF 架构（e_machine=0x{machine:04x}）与目标架构 {} 不一致",
            target.appimage_arch()
        ));
    }
    Ok(())
}

#[cfg(unix)]
fn desktop_template(resources: &Path) -> PathBuf {
    resources.join(DESKTOP_FILE)
}

#[cfg(unix)]
fn icon_file(resources: &Path, size: u32) -> PathBuf {
    resources
        .join("icons/hicolor")
        .join(format!("{size}x{size}/apps"))
        .join(format!("{APP_ID}.png"))
}

#[cfg(unix)]
fn validate_resources(path: &Path) -> Result<PathBuf, String> {
    let path = fs::canonicalize(path)
        .map_err(|error| format!("无法读取 --resources {}: {error}", path.display()))?;
    if !path.is_dir() {
        return Err(format!("--resources 不是目录：{}", path.display()));
    }
    let desktop = desktop_template(&path);
    if !desktop.is_file() {
        return Err(format!("资源缺少 desktop 模板：{}", desktop.display()));
    }
    for size in ICON_SIZES {
        let icon = icon_file(&path, *size);
        if !icon.is_file() {
            return Err(format!("资源缺少 {size}px 图标：{}", icon.display()));
        }
    }
    Ok(path)
}

#[cfg(unix)]
fn unique_temp_dir(out_dir: &Path, label: &str) -> Result<PathBuf, String> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("系统时间异常：{error}"))?
        .as_nanos();
    let path = out_dir.join(format!(".{label}-{}-{nanos}", std::process::id()));
    fs::create_dir(&path)
        .map_err(|error| format!("无法创建临时目录 {}: {error}", path.display()))?;
    Ok(path)
}

#[cfg(unix)]
struct TemporaryDirectory {
    path: PathBuf,
}

#[cfg(unix)]
impl TemporaryDirectory {
    fn create(out_dir: &Path, label: &str) -> Result<Self, String> {
        Ok(Self {
            path: unique_temp_dir(out_dir, label)?,
        })
    }
}

#[cfg(unix)]
impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[cfg(unix)]
fn copy_file(source: &Path, destination: &Path, mode: u32) -> Result<(), String> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("无法创建目录 {}: {error}", parent.display()))?;
    }
    let size = fs::copy(source, destination).map_err(|error| {
        format!(
            "无法复制 {} 到 {}: {error}",
            source.display(),
            destination.display()
        )
    })?;
    if size == 0 {
        return Err(format!("拒绝复制空的资源文件 {}", source.display()));
    }
    fs::set_permissions(destination, fs::Permissions::from_mode(mode))
        .map_err(|error| format!("无法设置权限 {}: {error}", destination.display()))
}

#[cfg(unix)]
fn add_symlink(link: &Path, target: &str) -> Result<(), String> {
    symlink(target, link)
        .map_err(|error| format!("无法创建符号链接 {} → {target}: {error}", link.display()))
}

#[cfg(unix)]
fn installed_size_kib(root: &Path) -> Result<u64, String> {
    fn walk(path: &Path) -> Result<u64, String> {
        let mut total = 0_u64;
        let entries =
            fs::read_dir(path).map_err(|error| format!("无法读取 {}: {error}", path.display()))?;
        for entry in entries {
            let entry =
                entry.map_err(|error| format!("无法读取 {} 的目录项: {error}", path.display()))?;
            let metadata = fs::symlink_metadata(entry.path())
                .map_err(|error| format!("无法检查目录项 {}: {error}", entry.path().display()))?;
            if metadata.is_dir() {
                total += walk(&entry.path())?;
            } else {
                total += metadata.len();
            }
        }
        Ok(total)
    }
    Ok(walk(root)?.div_ceil(1024))
}

#[cfg(unix)]
fn stage_appdir(directory: &Path, options: &Options) -> Result<(), String> {
    let resources = &options.resources;
    let binary_target = directory.join("usr/bin").join(BINARY_NAME);
    copy_file(&options.binary, &binary_target, 0o755)?;

    let desktop = desktop_template(resources);
    copy_file(
        &desktop,
        &directory.join("usr/share/applications").join(DESKTOP_FILE),
        0o644,
    )?;

    for size in ICON_SIZES {
        let relative = icon_file(resources, *size)
            .strip_prefix(resources)
            .map_err(|_| "图标路径不在资源目录内".to_owned())?
            .to_path_buf();
        copy_file(
            &icon_file(resources, *size),
            &directory.join("usr/share").join(relative),
            0o644,
        )?;
    }
    Ok(())
}

#[cfg(unix)]
fn build_deb(options: &Options) -> Result<PathBuf, String> {
    let temporary = TemporaryDirectory::create(&options.out_dir, "deb-stage")?;
    let root = temporary.path.join("root");
    fs::create_dir_all(root.join("DEBIAN"))
        .map_err(|error| format!("无法创建 deb 暂存目录: {error}"))?;

    let binary = root.join("usr/bin").join(BINARY_NAME);
    copy_file(&options.binary, &binary, 0o755)?;
    let desktop = desktop_template(&options.resources);
    copy_file(
        &desktop,
        &root.join("usr/share/applications").join(DESKTOP_FILE),
        0o644,
    )?;
    for size in ICON_SIZES {
        let relative = PathBuf::from("usr/share").join(
            icon_file(&options.resources, *size)
                .strip_prefix(&options.resources)
                .map_err(|_| "图标路径不在资源目录内")?,
        );
        copy_file(
            &icon_file(&options.resources, *size),
            &root.join(relative),
            0o644,
        )?;
    }

    let version = env!("CARGO_PKG_VERSION");
    let mut control = String::new();
    writeln!(control, "Package: fuly-burn").unwrap();
    writeln!(control, "Version: {version}").unwrap();
    writeln!(control, "Architecture: {}", options.target.deb_arch()).unwrap();
    writeln!(control, "Maintainer: ifui <ifui@users.noreply.github.com>").unwrap();
    writeln!(control, "Installed-Size: {}", installed_size_kib(&root)?).unwrap();
    writeln!(control, "Depends: libc6").unwrap();
    writeln!(control, "Section: utils").unwrap();
    writeln!(control, "Priority: optional").unwrap();
    writeln!(control, "Homepage: https://github.com/ifui/fuly-burn").unwrap();
    writeln!(
        control,
        "Description: Lightweight CD/DVD/Blu-ray burning tool\n fuly刻录 is a native Rust burning utility with\n a CPU-rendered FUI desktop interface."
    )
    .unwrap();
    fs::write(root.join("DEBIAN/control"), control)
        .map_err(|error| format!("无法写入 deb control: {error}"))?;

    let output = options.out_dir.join(format!(
        "fuly-burn_{version}_{}.deb",
        options.target.deb_arch()
    ));
    if output.exists() {
        fs::remove_file(&output)
            .map_err(|error| format!("无法替换已有产物 {}: {error}", output.display()))?;
    }
    let status = Command::new("dpkg-deb")
        .arg("--root-owner-group")
        .arg("--build")
        .arg(&root)
        .arg(&output)
        .status()
        .map_err(|error| format!("无法运行 dpkg-deb（请先安装 dpkg）: {error}"))?;
    if !status.success() {
        let _ = fs::remove_file(&output);
        return Err(format!("dpkg-deb 退出状态为 {status}"));
    }
    if !output.is_file() {
        return Err(format!("dpkg-deb 未生成 {}", output.display()));
    }
    Ok(output)
}

#[cfg(unix)]
struct PinnedDownload {
    name: &'static str,
    url: &'static str,
    sha256: &'static str,
    executable: bool,
}

#[cfg(unix)]
fn appimagetool_for_host() -> Result<PinnedDownload, String> {
    match std::env::consts::ARCH {
        "x86_64" => Ok(PinnedDownload {
            name: "appimagetool-x86_64.AppImage",
            url: "https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage",
            sha256: "ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0",
            executable: true,
        }),
        "aarch64" => Ok(PinnedDownload {
            name: "appimagetool-aarch64.AppImage",
            url: "https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-aarch64.AppImage",
            sha256: "f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158",
            executable: true,
        }),
        other => Err(format!("不支持在 {other} 主机上运行 appimagetool")),
    }
}

#[cfg(unix)]
fn runtime_for_target(target: Arch) -> PinnedDownload {
    match target {
        Arch::X86_64 => PinnedDownload {
            name: "runtime-x86_64",
            url: "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64",
            sha256: "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d",
            executable: false,
        },
        Arch::Aarch64 => PinnedDownload {
            name: "runtime-aarch64",
            url: "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-aarch64",
            sha256: "00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444",
            executable: false,
        },
    }
}

#[cfg(unix)]
fn sha256sum(path: &Path) -> Result<String, String> {
    let output = Command::new("sha256sum")
        .arg("--zero")
        .arg(path)
        .output()
        .map_err(|error| format!("无法运行 sha256sum（请先安装 coreutils）: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "sha256sum 无法读取 {}：{}",
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let stdout =
        std::str::from_utf8(&output.stdout).map_err(|_| "sha256sum 输出不是 UTF-8".to_owned())?;
    // `sha256sum --zero` writes "<hash>  <filename>\0". Only the first 64
    // bytes are our hash; the filename may contain arbitrary UTF-8.
    let record = stdout
        .split('\0')
        .next()
        .ok_or_else(|| "sha256sum 没有返回摘要".to_owned())?;
    let hash = record
        .get(..64)
        .filter(|hash| hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(|| format!("sha256sum 返回了意外输出：{stdout:?}"))?;
    Ok(hash.to_ascii_lowercase())
}

#[cfg(unix)]
fn ensure_download(tools_dir: &Path, download: &PinnedDownload) -> Result<PathBuf, String> {
    fs::create_dir_all(tools_dir).map_err(|error| {
        format!(
            "无法创建 AppImage 工具缓存目录 {}: {error}",
            tools_dir.display()
        )
    })?;
    let path = tools_dir.join(download.name);
    let cached = path.is_file()
        && sha256sum(&path).is_ok_and(|hash| hash.eq_ignore_ascii_case(download.sha256));
    if !cached {
        if path.exists() {
            fs::remove_file(&path)
                .map_err(|error| format!("无法移除校验失败的缓存 {}: {error}", path.display()))?;
        }
        let temporary =
            tools_dir.join(format!("{}.download-{}", download.name, std::process::id()));
        let _ = fs::remove_file(&temporary);
        eprintln!("下载固定版本 AppImage 工具：{}", download.url);
        let status = Command::new("curl")
            .arg("--fail")
            .arg("--location")
            .arg("--silent")
            .arg("--show-error")
            .arg("--retry")
            .arg("3")
            .arg("--retry-all-errors")
            .arg("--retry-delay")
            .arg("2")
            .arg("--connect-timeout")
            .arg("20")
            .arg("--max-time")
            .arg("600")
            .arg("--output")
            .arg(&temporary)
            .arg(download.url)
            .status()
            .map_err(|error| format!("无法运行 curl（请先安装 curl）: {error}"))?;
        if !status.success() {
            let _ = fs::remove_file(&temporary);
            return Err(format!(
                "下载 {} 失败（curl 退出状态 {status}）；可预先放入缓存的固定文件",
                download.name
            ));
        }
        let actual = match sha256sum(&temporary) {
            Ok(actual) => actual,
            Err(error) => {
                let _ = fs::remove_file(&temporary);
                return Err(error);
            }
        };
        if !actual.eq_ignore_ascii_case(download.sha256) {
            let _ = fs::remove_file(&temporary);
            return Err(format!(
                "{} 的 SHA-256 不匹配：期望 {}，实际 {actual}；已删除下载文件",
                download.name, download.sha256
            ));
        }
        fs::rename(&temporary, &path)
            .map_err(|error| format!("无法安装缓存 {}: {error}", path.display()))?;
    }
    let mode = if download.executable { 0o755 } else { 0o644 };
    fs::set_permissions(&path, fs::Permissions::from_mode(mode))
        .map_err(|error| format!("无法设置缓存权限 {}: {error}", path.display()))?;
    Ok(path)
}

#[cfg(unix)]
fn build_appimage(options: &Options) -> Result<PathBuf, String> {
    let appimagetool = ensure_download(&options.tools_dir, &appimagetool_for_host()?)?;
    let runtime = ensure_download(&options.tools_dir, &runtime_for_target(options.target))?;

    let temporary = TemporaryDirectory::create(&options.out_dir, "appimage-stage")?;
    let appdir = temporary.path.join("fuly-burn.AppDir");
    fs::create_dir_all(appdir.join("usr/bin"))
        .map_err(|error| format!("无法创建 AppDir: {error}"))?;
    stage_appdir(&appdir, options)?;
    copy_file(
        &desktop_template(&options.resources),
        &appdir.join(DESKTOP_FILE),
        0o644,
    )?;

    let root_icon = format!("{APP_ID}.png");
    add_symlink(&appdir.join("AppRun"), "usr/bin/fuly-burn")?;
    add_symlink(
        &appdir.join(&root_icon),
        "usr/share/icons/hicolor/256x256/apps/com.fu.fuly-burn.png",
    )?;
    add_symlink(&appdir.join(".DirIcon"), &root_icon)?;

    let version = env!("CARGO_PKG_VERSION");
    let output = options.out_dir.join(format!(
        "fuly-burn_{version}_{}.AppImage",
        options.target.appimage_arch()
    ));
    if output.exists() {
        fs::remove_file(&output)
            .map_err(|error| format!("无法替换已有产物 {}: {error}", output.display()))?;
    }
    let status = Command::new(&appimagetool)
        .arg("--appimage-extract-and-run")
        .arg("--no-appstream")
        .arg("--comp")
        .arg("zstd")
        .arg("--runtime-file")
        .arg(&runtime)
        .arg(&appdir)
        .arg(&output)
        .env("ARCH", options.target.appimage_arch())
        .env("APPIMAGE_EXTRACT_AND_RUN", "1")
        .env("VERSION", version)
        .status()
        .map_err(|error| format!("无法运行 appimagetool: {error}"))?;
    if !status.success() {
        let _ = fs::remove_file(&output);
        return Err(format!("appimagetool 退出状态为 {status}"));
    }
    let metadata = fs::metadata(&output)
        .map_err(|error| format!("appimagetool 未生成 {}: {error}", output.display()))?;
    if metadata.len() == 0 {
        let _ = fs::remove_file(&output);
        return Err(format!("appimagetool 生成了空文件 {}", output.display()));
    }
    fs::set_permissions(&output, fs::Permissions::from_mode(0o755))
        .map_err(|error| format!("无法设置产物可执行权限 {}: {error}", output.display()))?;
    Ok(output)
}

#[cfg(unix)]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn architecture_names_and_elf_machines_are_consistent() {
        let x64 = Arch::from_target("x86_64-unknown-linux-gnu").unwrap();
        let arm = Arch::from_target("aarch64-unknown-linux-gnu.2.23").unwrap();
        assert_eq!(x64.deb_arch(), "amd64");
        assert_eq!(x64.appimage_arch(), "x86_64");
        assert_eq!(x64.elf_machine(), 0x3e);
        assert_eq!(arm.deb_arch(), "arm64");
        assert_eq!(arm.appimage_arch(), "aarch64");
        assert_eq!(arm.elf_machine(), 0xb7);
        assert!(Arch::from_target("riscv64gc-unknown-linux-gnu").is_err());
        assert!(Arch::from_target("x86_64windows").is_err());
    }

    #[test]
    fn checked_in_desktop_and_icons_are_complete() {
        let resources =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../fuly-burn-fui/packaging/linux");
        validate_resources(&resources).unwrap();
        let desktop = fs::read_to_string(desktop_template(&resources)).unwrap();
        assert!(desktop.lines().any(|line| line == "Exec=fuly-burn"));
        assert!(desktop.lines().any(|line| line == format!("Icon={APP_ID}")));
    }
}
