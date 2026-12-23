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
    /// 指定 `archive_folder` 时，所有内容都会放进这个顶层文件夹（本次刻录的日期归档）。
    pub fn build(paths: &[String], archive_folder: Option<&str>) -> Result<Self, String> {
        // 先校验归档名再创建临时目录，避免非法名字提前返回时留下空目录。
        let archive_folder = archive_folder.map(str::trim);
        if let Some(folder) = archive_folder {
            validate_archive_folder(folder)?;
        }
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
        let root = match archive_folder {
            Some(folder) => {
                let folder = tree.join(folder);
                fs::create_dir_all(&folder)
                    .map_err(|e| format!("创建归档文件夹 {folder:?} 失败：{e}"))?;
                folder
            }
            None => tree.clone(),
        };

        let mut used = HashSet::new();
        for raw in paths {
            let src = Path::new(raw);
            let meta = fs::metadata(src).map_err(|e| format!("无法读取 {}：{e}", src.display()))?;
            let raw_name = src
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "item".to_string());
            let name = unique_name(&mut used, &raw_name);
            let dst = root.join(&name);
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

/// 归档文件夹名长度上限（按字符计，不含自动追加的 -01 序号）。
const MAX_ARCHIVE_NAME_CHARS: usize = 60;

/// 按光盘上最新的内容决定实际文件夹名：base 空闲用 base，否则依次 -01、-02…
/// `existing` 是盘上当前已有名字；`hidden` 是本次续刻会被移除、不再占位的名字。
/// 前后端使用同一套大小写不敏感的比较规则，最终以后端结果为准。
pub fn resolve_archive_folder(
    base: &str,
    existing: &[String],
    hidden: &[String],
) -> Result<String, String> {
    let base = base.trim();
    validate_archive_folder(base)?;

    let mut used = HashSet::new();
    for name in existing {
        used.insert(archive_key(name));
    }
    for name in hidden {
        used.remove(&archive_key(name));
    }

    if !used.contains(&base.to_lowercase()) {
        return Ok(base.to_string());
    }
    for index in 1..100_000 {
        let candidate = format!("{base}-{index:02}");
        if !used.contains(&candidate.to_lowercase()) {
            return Ok(candidate);
        }
    }
    Err(format!(
        "归档文件夹“{base}”已有太多用同名/同序号占用的项目，请换个日期格式或清理光盘"
    ))
}

fn archive_key(name: &str) -> String {
    name.trim_end_matches(|c| c == '/' || c == '\\').to_lowercase()
}

fn validate_archive_folder(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("归档文件夹名不能为空".into());
    }
    if name.chars().any(|c| {
        c.is_control() || matches!(c, '/' | '\\' | '<' | '>' | ':' | '"' | '|' | '?' | '*')
    }) {
        return Err(format!("归档文件夹名含非法字符：{name}"));
    }
    if name.chars().count() > MAX_ARCHIVE_NAME_CHARS {
        return Err(format!(
            "归档文件夹名过长（最多 {MAX_ARCHIVE_NAME_CHARS} 个字符）"
        ));
    }
    if name.starts_with('.') {
        return Err("归档文件夹名不能以点开头".into());
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Err("归档文件夹名不能以点或空格结尾".into());
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    fn names(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn picks_first_unused_suffix_and_ignores_removed_items() {
        let existing = names(&["1222/", "1222-01/", "1222-03", "note.txt"]);
        assert_eq!(
            resolve_archive_folder("1222", &existing, &[]).unwrap(),
            "1222-02"
        );
        assert_eq!(
            resolve_archive_folder("1222", &existing, &names(&["1222-02"])).unwrap(),
            "1222-02"
        );
        assert_eq!(
            resolve_archive_folder("1222", &names(&["1222/", "1222-01/"]), &names(&["1222"])).unwrap(),
            "1222"
        );
        assert_eq!(
            resolve_archive_folder("1222", &names(&["1222/", "1222-01/"]), &names(&["1222-01"])).unwrap(),
            "1222-01"
        );
        assert_eq!(
            resolve_archive_folder(" 2026-12-22 ", &[], &[]).unwrap(),
            "2026-12-22"
        );
    }

    #[test]
    fn compares_names_case_insensitively() {
        assert_eq!(
            resolve_archive_folder("MMDD", &names(&["mmdd"]), &[]).unwrap(),
            "MMDD-01"
        );
        assert_eq!(
            resolve_archive_folder("MMDD", &names(&["MMDD", "mmdd-01"]), &[]).unwrap(),
            "MMDD-02"
        );
    }

    #[test]
    fn rejects_unsafe_or_unusable_folder_names() {
        for bad in ["", " ", "../escape", "a/b", "a\\b", "bad:name", ".hidden", "name.", "a\nb"] {
            assert!(
                resolve_archive_folder(bad, &[], &[]).is_err(),
                "应当拒绝文件夹名 {bad:?}"
            );
        }
        // 解析时可容忍首尾空白（会先 trim），但最终文件夹名不能以点或空格结尾
        assert!(validate_archive_folder("name ").is_err());
        assert_eq!(resolve_archive_folder(" name ", &[], &[]).unwrap(), "name");
        assert!(validate_archive_folder(&"a".repeat(60)).is_ok());
        assert!(validate_archive_folder(&"a".repeat(61)).is_err());
    }

    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn stage_build_puts_all_items_inside_archive_folder() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let fixture = std::env::temp_dir().join(format!(
            "fuly-burn-stage-test-{}-{stamp}",
            std::process::id()
        ));
        fs::create_dir_all(fixture.join("photos")).unwrap();
        fs::write(fixture.join("a.txt"), b"hello").unwrap();
        fs::write(fixture.join("photos").join("b.jpg"), b"photo").unwrap();
        let _fixture = Cleanup(fixture.clone());
        let paths = vec![
            fixture.join("a.txt").to_string_lossy().to_string(),
            fixture.join("photos").to_string_lossy().to_string(),
        ];

        {
            let stage = Stage::build(&paths, Some("1222-01")).expect("创建归档暂存目录失败");
            let root = stage.tree.join("1222-01");
            assert!(root.join("a.txt").is_file());
            assert!(root.join("photos").join("b.jpg").is_file());
            assert!(!stage.tree.join("a.txt").exists());
            assert!(!stage.tree.join("photos").exists());
        }
        {
            let stage = Stage::build(&paths, None).expect("创建普通暂存目录失败");
            assert!(stage.tree.join("a.txt").is_file());
            assert!(stage.tree.join("photos").join("b.jpg").is_file());
            assert!(!stage.tree.join("1222-01").exists());
        }
        assert!(Stage::build(&paths, Some("../escape")).is_err());
    }
}
