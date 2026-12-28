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
        let base = std::env::temp_dir().join(format!("fuly-burn-{}-{}", std::process::id(), stamp));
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

/// 归档文件夹名长度上限（按字符计，不含自动追加的两位编号）。
const MAX_ARCHIVE_NAME_CHARS: usize = 60;

/// 按光盘上最新的内容决定实际文件夹名：日期基础名后直接追加两位编号，
/// 取已有同前缀编号的最大值 + 1；没有已有编号时从 01 开始
/// （例如 1223 → 122301 → 122302），不会使用不带编号的 base。
/// 按最大值递增而不是回填空洞：把旧的 122301 隐藏后，下一次仍从 122302 继续，
/// 不会因为盘上当前只看得见较小的编号又退回重号。
/// `existing` 是盘上当前已有名字。即使某项本次续刻后不再显示，它仍占着光盘上
/// 原来的位置，因此也要避开，以免新会话里的目录被旧会话同名项挡住或混在一起。
/// 前后端使用同一套大小写不敏感的比较规则，最终以后端结果为准。
pub fn resolve_archive_folder(base: &str, existing: &[String]) -> Result<String, String> {
    let base = base.trim();
    validate_archive_folder(base)?;

    let mut used = HashSet::new();
    for name in existing {
        used.insert(archive_key(name));
    }

    let lower_base = base.to_lowercase();
    let mut next_index: u32 = 1;
    for name in &used {
        let Some(suffix) = name.strip_prefix(lower_base.as_str()) else {
            continue;
        };
        if suffix.len() < 2 || !suffix.bytes().all(|byte| byte.is_ascii_digit()) {
            continue;
        }
        if let Ok(serial) = suffix.parse::<u32>() {
            if (1..100_000).contains(&serial) {
                next_index = next_index.max(serial + 1);
            }
        }
    }
    for index in next_index..100_000 {
        let candidate = format!("{base}{index:02}");
        if !used.contains(&candidate.to_lowercase()) {
            return Ok(candidate);
        }
    }
    Err(format!(
        "归档文件夹“{base}”的日期编号已用到上限，请换个日期格式或清理光盘"
    ))
}

/// 在本次暂存树的根上为“续刻时隐藏”的原有顶层项建立同名占位，返回传给
/// genisoimage / growisofs 的完整源码路径 pattern。
///
/// genisoimage 的 -hide 只作用在新扫描到的条目上，合并进来的旧会话条目
/// 不受影响，而且旧实现写的 `/名字` 也匹配不到源码路径。占位项让同名旧条目
/// 被新扫描到的（随后隐藏的）空条目替换，因此旧会话里它不再出现；pattern
/// 使用占位项的完整路径，不会波及归档文件夹内部同名的全新文件。
///
/// 目录占位不能是空目录：麒麟版 genisoimage 在 UDF 续刻时合并同名旧目录，
/// 如果旧目录里一个条目都没有，递归读取会解引用空指针而崩溃（表现为
/// growisofs 退出码 255）。目录占位里放一个最终同样隐藏的标记文件，让新
/// 目录树有子项可合并，绕开该崩溃；标记文件在光盘的 ISO/Joliet 视图中不可见。
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn reserve_hidden_names(
    tree: &Path,
    existing: &[String],
    hidden: &[String],
) -> Result<Vec<String>, String> {
    let mut patterns = Vec::new();
    let mut done = HashSet::new();
    for requested in hidden {
        let key = archive_key(requested);
        if key.is_empty() || !done.insert(key.clone()) {
            continue;
        }
        // 只处理确实还在当前光盘上的旧项；界面可能保留着换盘前的旧标记。
        let Some(original) = existing.iter().find(|name| archive_key(name) == key) else {
            continue;
        };
        let is_dir = original.ends_with('/') || original.ends_with('\\');
        let name = original.trim_end_matches(['/', '\\']);
        if name.is_empty()
            || name == "."
            || name == ".."
            || name.contains('/')
            || name.contains('\\')
        {
            return Err(format!("无法隐藏不合法的光盘项：{original}"));
        }
        let placeholder = tree.join(name);
        if placeholder.symlink_metadata().is_ok() {
            return Err(format!(
                "隐藏的旧项“{name}”与新添加的内容同名，请取消隐藏该项或启用日期归档"
            ));
        }
        if is_dir {
            fs::create_dir_all(&placeholder)
                .map_err(|e| format!("创建隐藏占位目录 {placeholder:?} 失败：{e}"))?;
            let marker = placeholder.join(HIDDEN_DIR_MARKER);
            fs::File::create(&marker)
                .map_err(|e| format!("创建隐藏占位目录的标记 {marker:?} 失败：{e}"))?;
            patterns.push(glob_escape(&placeholder.to_string_lossy()));
            patterns.push(glob_escape(&marker.to_string_lossy()));
        } else {
            fs::File::create(&placeholder)
                .map_err(|e| format!("创建隐藏占位文件 {placeholder:?} 失败：{e}"))?;
            patterns.push(glob_escape(&placeholder.to_string_lossy()));
        }
    }
    Ok(patterns)
}

/// 目录占位中的标记文件名。它只用于避免产生空目录，并和占位目录一起隐藏。
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub const HIDDEN_DIR_MARKER: &str = ".fuly-burn-placeholder";

#[cfg_attr(target_os = "windows", allow(dead_code))]
fn glob_escape(path: &str) -> String {
    let mut escaped = String::with_capacity(path.len());
    for ch in path.chars() {
        if matches!(ch, '*' | '?' | '[' | ']' | '\\') {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped
}

fn archive_key(name: &str) -> String {
    name.trim_end_matches(['/', '\\']).to_lowercase()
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
        fs::copy(&canonical, dst).map_err(|e| format!("复制 {} 失败：{e}", src.display()))?;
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
    fn numbers_archives_after_highest_existing_serial() {
        assert_eq!(resolve_archive_folder("1223", &[]).unwrap(), "122301");
        let existing = names(&["122301/", "122303", "note.txt"]);
        // 按已用最大编号 +1 顺延，不回填空洞 122302
        assert_eq!(resolve_archive_folder("1223", &existing).unwrap(), "122304");
        // 122301 就算本次旧项被隐藏，也仍然占用盘上位置，本次继续用 122302
        assert_eq!(
            resolve_archive_folder("1223", &names(&["122301/"])).unwrap(),
            "122302"
        );
        // 之前批量隐藏后盘上只剩更高编号时仍要继续递增，不能退回重号 122301
        assert_eq!(
            resolve_archive_folder("1223", &names(&["122302/"])).unwrap(),
            "122303"
        );
        // 旧版本的不带编号/带连字符目录保留原样，新规则不再生成这种名字
        assert_eq!(
            resolve_archive_folder("1223", &names(&["1223/", "1223-01/"])).unwrap(),
            "122301"
        );
        assert_eq!(
            resolve_archive_folder(" 2026-12-22 ", &[]).unwrap(),
            "2026-12-2201"
        );
    }

    #[test]
    fn compares_names_case_insensitively() {
        assert_eq!(
            resolve_archive_folder("MMDD", &names(&["mmdd01"])).unwrap(),
            "MMDD02"
        );
        assert_eq!(
            resolve_archive_folder("MMDD", &names(&["MMDD01", "mmdd02"])).unwrap(),
            "MMDD03"
        );
    }

    #[test]
    fn rejects_unsafe_or_unusable_folder_names() {
        for bad in [
            "",
            " ",
            "../escape",
            "a/b",
            "a\\b",
            "bad:name",
            ".hidden",
            "name.",
            "a\nb",
        ] {
            assert!(
                resolve_archive_folder(bad, &[]).is_err(),
                "应当拒绝文件夹名 {bad:?}"
            );
        }
        // 解析时可容忍首尾空白（会先 trim），但最终文件夹名不能以点或空格结尾
        assert!(validate_archive_folder("name ").is_err());
        assert_eq!(resolve_archive_folder(" name ", &[]).unwrap(), "name01");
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
            let stage = Stage::build(&paths, Some("122301")).expect("创建归档暂存目录失败");
            let root = stage.tree.join("122301");
            assert!(root.join("a.txt").is_file());
            assert!(root.join("photos").join("b.jpg").is_file());
            assert!(!stage.tree.join("a.txt").exists());
            assert!(!stage.tree.join("photos").exists());
        }
        {
            let stage = Stage::build(&paths, None).expect("创建普通暂存目录失败");
            assert!(stage.tree.join("a.txt").is_file());
            assert!(stage.tree.join("photos").join("b.jpg").is_file());
            assert!(!stage.tree.join("122301").exists());
        }
        assert!(Stage::build(&paths, Some("../escape")).is_err());
    }

    #[test]
    fn hidden_placeholders_replace_only_the_matching_old_top_level_items() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let fixture = std::env::temp_dir().join(format!(
            "fuly-burn-hidden-test-{}-{stamp}",
            std::process::id()
        ));
        let tree = fixture.join("tree");
        fs::create_dir_all(tree.join("122301")).unwrap();
        fs::write(tree.join("122301").join("1222"), b"new file with same name").unwrap();
        let _fixture = Cleanup(fixture.clone());
        let existing = names(&["1222/", "1223/", "old[1].log"]);

        let patterns = reserve_hidden_names(
            &tree,
            &existing,
            &names(&["1222", "OLD[1].LOG", "not-on-this-disc"]),
        )
        .unwrap();

        assert_eq!(patterns.len(), 3);
        assert!(tree.join("1222").is_dir());
        let marker = tree.join("1222").join(HIDDEN_DIR_MARKER);
        assert!(marker.is_file());
        assert!(tree.join("old[1].log").is_file());
        assert!(!tree.join("not-on-this-disc").exists());
        assert!(patterns.iter().any(|pattern| pattern.ends_with("1222")));
        assert!(patterns
            .iter()
            .any(|pattern| pattern.ends_with(HIDDEN_DIR_MARKER)));
        assert!(patterns
            .iter()
            .any(|pattern| pattern.contains("old\\[1\\].log")));
        // 新归档夹里的同名新文件保持原样，不会被旧项的隐藏规则波及
        assert!(tree.join("122301").join("1222").is_file());

        fs::write(tree.join("new-root.txt"), b"new").unwrap();
        let error =
            reserve_hidden_names(&tree, &names(&["new-root.txt"]), &names(&["new-root.txt"]))
                .expect_err("新根条目与要隐藏的旧项同名时必须明确拒绝");
        assert!(error.contains("同名"));
        assert!(tree.join("new-root.txt").is_file());
    }
}
