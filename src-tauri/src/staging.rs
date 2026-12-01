use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// 刻录前整理出的临时目录树。硬链接优先，跨分区时退回复制。
pub struct Stage {
    pub base: PathBuf,
    pub tree: PathBuf,
}

impl Stage {
    #[cfg_attr(target_os = "windows", allow(dead_code))]
    pub fn file(&self, name: &str) -> PathBuf {
        self.base.join(name)
    }

    /// 把用户选择的文件/目录整理成一个根目录。
    pub fn build(paths: &[String]) -> Result<Self, String> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let base = std::env::temp_dir().join(format!(
            "fuly-burn-{}-{}",
            std::process::id(),
            stamp
        ));
        let tree = base.join("tree");
        fs::create_dir_all(&tree).map_err(|e| format!("创建临时目录失败：{e}"))?;

        let mut used = HashSet::new();
        for raw in paths {
            let src = Path::new(raw);
            let meta = fs::metadata(src).map_err(|e| format!("无法读取 {}：{e}", src.display()))?;
            let raw_name = src
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "item".to_string());
            let name = unique_name(&mut used, &raw_name);
            let dst = tree.join(&name);
            if meta.is_dir() {
                copy_tree(src, &dst, 0)?;
            } else if meta.is_file() {
                link_or_copy(src, &dst)?;
            } else {
                return Err(format!("不支持的文件类型：{}", src.display()));
            }
        }

        Ok(Self { base, tree })
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn unique_name(used: &mut HashSet<String>, name: &str) -> String {
    if used.insert(name.to_lowercase()) {
        return name.to_string();
    }
    let path = Path::new(name);
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| name.to_string());
    let ext = path.extension().map(|s| s.to_string_lossy().to_string());
    for index in 2..10_000 {
        let candidate = match &ext {
            Some(ext) => format!("{stem} ({index}).{ext}"),
            None => format!("{stem} ({index})"),
        };
        if used.insert(candidate.to_lowercase()) {
            return candidate;
        }
    }
    name.to_string()
}

fn copy_tree(src: &Path, dst: &Path, depth: u32) -> Result<(), String> {
    if depth > 64 {
        return Err("目录层级过深（超过 64 层），已停止".into());
    }
    fs::create_dir_all(dst).map_err(|e| format!("创建目录 {} 失败：{e}", dst.display()))?;
    let entries = fs::read_dir(src).map_err(|e| format!("读取目录 {} 失败：{e}", src.display()))?;
    for entry in entries.flatten() {
        let from = entry.path();
        let to = dst.join(entry.file_name());
        let file_type = entry
            .file_type()
            .map_err(|e| format!("读取 {} 失败：{e}", from.display()))?;
        if file_type.is_dir() {
            copy_tree(&from, &to, depth + 1)?;
        } else if file_type.is_file() {
            link_or_copy(&from, &to)?;
        } else if file_type.is_symlink() {
            // 跟随指向文件的符号链接；指向目录的链接不递归，避免环。
            if let Ok(meta) = fs::metadata(&from) {
                if meta.is_file() {
                    link_or_copy(&from, &to)?;
                }
            }
        }
    }
    Ok(())
}

fn link_or_copy(src: &Path, dst: &Path) -> Result<(), String> {
    let canonical = fs::canonicalize(src).unwrap_or_else(|_| src.to_path_buf());
    if fs::hard_link(&canonical, dst).is_err() {
        fs::copy(&canonical, dst)
            .map_err(|e| format!("复制 {} 失败：{e}", src.display()))?;
    }
    Ok(())
}
