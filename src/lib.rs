pub mod desktop;
pub mod snap;
use chrono::{DateTime, Local};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, Metadata, OpenOptions},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::SystemTime,
};
pub type Result<T> = std::result::Result<T, &'static str>;
const LIMIT: usize = 10000;
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Row {
    pub from: PathBuf,
    pub to: PathBuf,
    pub group: String,
    pub size: u64,
    pub digest: String,
    pub duplicate: bool,
    pub conflict: bool,
    pub changed: SystemTime,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Plan {
    pub source: PathBuf,
    pub target: PathBuf,
    pub rows: Vec<Row>,
    pub skipped: usize,
}
#[derive(Clone, Serialize, Debug)]
pub struct Batch {
    pub id: String,
    pub source: PathBuf,
    pub target: PathBuf,
    pub total: usize,
    pub left: usize,
}
#[derive(Serialize, Debug, Default)]
pub struct Report {
    pub moved: usize,
    pub errors: Vec<(String, String)>,
    pub stopped: bool,
}
fn safe_relative(p: &Path) -> bool {
    !p.as_os_str().is_empty() && p.components().all(|c| matches!(c, Component::Normal(_)))
}
fn protected(p: &Path) -> bool {
    #[cfg(test)]
    if let Some(rest) = p.components().position(|c| {
        c.as_os_str()
            .to_string_lossy()
            .starts_with("FileSortFixture-")
    }) {
        return protected_names(&p.components().skip(rest + 1).collect::<PathBuf>());
    }
    protected_names(p)
}
fn protected_names(p: &Path) -> bool {
    let names = [
        "windows",
        "program files",
        "program files (x86)",
        "programdata",
        "appdata",
        "system volume information",
        "$recycle.bin",
        "node_modules",
        "library",
        "system",
        "applications",
        "private",
        "proc",
        "sys",
        "dev",
        "etc",
        "usr",
        "var",
        "root",
        "bin",
        "sbin",
        "localappdata",
        "system32",
        "windowsapps",
        "programs",
        "windows.old",
        "recovery",
        "lost+found",
        "filesort-history",
        "winsxs",
        "keychains",
        "weixin files",
        "wechat files",
        "xwechat_files",
        "msgattach",
        "vaultwarden",
        "backupmanager",
        "repositories",
        "onedrive - personal",
    ];
    p.components()
        .filter_map(|c| c.as_os_str().to_str())
        .any(|s| names.contains(&s.to_ascii_lowercase().as_str()))
}
fn link(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & (0x400 | 0x1000) != 0 {
            return true;
        }
    }
    meta.file_type().is_symlink()
}
fn hidden(m: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes() & 6 != 0
    }
    #[cfg(not(windows))]
    {
        let _ = m;
        false
    }
}
fn safe_dir(p: &Path) -> bool {
    p.is_absolute()
        && p.ancestors()
            .all(|a| a.symlink_metadata().is_ok_and(|m| m.is_dir() && !link(&m)))
}
pub fn root(p: &Path) -> Result<PathBuf> {
    if !p.is_absolute() || p.to_str().is_none() || !safe_dir(p) {
        return Err("unsafeDir");
    }
    let p = dunce::canonicalize(p).map_err(|_| "unsafeDir")?;
    if p.parent().is_none()
        || p.symlink_metadata().is_ok_and(|m| hidden(&m))
        || p.components()
            .filter_map(|c| c.as_os_str().to_str())
            .any(|v| v.starts_with('.') && !v.starts_with(".tmp"))
        || protected(&p)
        || dirs::home_dir().as_ref() == Some(&p)
        || p.join(".git").exists()
        || p.join("Cargo.toml").exists()
        || p.join("package.json").exists()
    {
        return Err("unsafeDir");
    }
    Ok(p)
}
fn category(p: &Path) -> Option<&'static str> {
    let n = p.file_name()?.to_str()?.to_lowercase();
    if n.starts_with(['.', '~'])
        || n.starts_with("id_")
        || [
            "password",
            "token",
            "credential",
            "secret",
            "private_key",
            "recovery",
            "密钥",
            "密码",
            "助记词",
        ]
        .iter()
        .any(|s| n.contains(s))
        || n.chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
    {
        return None;
    }
    Some(
        match p.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" | "png" | "webp" | "tiff" | "bmp" | "svg" | "gif" | "heic" | "heif"
            | "avif" | "raw" | "dng" => {
                if [
                    "screenshot",
                    "screen shot",
                    "snipaste",
                    "截图",
                    "截屏",
                    "屏幕快照",
                    "屏幕截图",
                ]
                .iter()
                .any(|v| n.contains(v))
                {
                    "Screenshots"
                } else {
                    "Images"
                }
            }
            "pdf" | "doc" | "docx" | "txt" | "rtf" | "xls" | "xlsx" | "csv" | "ppt" | "pptx"
            | "epub" | "odt" | "numbers" | "pages" | "md" | "wps" | "et" | "dps" => "Documents",
            "mp4" | "mkv" | "mov" | "avi" | "webm" | "m4v" | "flv" | "wmv" => "Videos",
            "mp3" | "flac" | "m4a" | "aac" | "wav" | "aiff" | "ogg" | "opus" => "Audio",
            "zip" | "7z" | "rar" | "tar" | "gz" | "bz2" | "xz" | "zst" => "Archives",
            "msi" | "exe" | "dmg" | "pkg" | "deb" | "rpm" | "apk" | "appimage" => "Installers",
            "psd" | "ai" | "sketch" | "fig" | "blend" | "indd" | "xd" => "Design",
            _ => return None,
        },
    )
}
fn hash(p: &Path, cancel: &AtomicBool) -> Result<String> {
    let mut f = File::open(p).map_err(|_| "read")?;
    let mut sha = Sha256::new();
    let mut buf = vec![0u8; 262144];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled");
        }
        let n = f.read(&mut buf).map_err(|_| "read")?;
        if n == 0 {
            break;
        }
        sha.update(&buf[..n]);
    }
    Ok(sha.finalize().iter().map(|v| format!("{v:02x}")).collect())
}
fn metadata(p: &Path) -> Result<Metadata> {
    let m = p.symlink_metadata().map_err(|_| "read")?;
    if !m.is_file() || link(&m) || hidden(&m) {
        return Err("unsafeDir");
    }
    Ok(m)
}
fn vacant(p: &Path) -> bool {
    matches!(p.symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
}
fn custom_rules(input: &str) -> Result<HashMap<String, String>> {
    let mut mapping = HashMap::new();
    if input.len() > 2048 {
        return Err("ruleError");
    }
    for part in input.split(';') {
        let Some((keys, target)) = part.trim().split_once('=') else {
            return Err("ruleError");
        };
        let target = target.trim();
        let upper = target.to_ascii_uppercase();
        if target.is_empty()
            || target.chars().count() > 48
            || protected(Path::new(target))
            || !target
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' '))
            || matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || upper.starts_with("COM") && upper[3..].chars().all(char::is_numeric)
            || upper.starts_with("LPT") && upper[3..].chars().all(char::is_numeric)
        {
            return Err("ruleError");
        }
        for key in keys.split(',') {
            let key = key.trim().to_ascii_lowercase();
            if key.is_empty()
                || key.len() > 16
                || !key.bytes().all(|c| c.is_ascii_alphanumeric())
                || mapping.insert(key, target.to_owned()).is_some()
            {
                return Err("ruleError");
            }
        }
    }
    Ok(mapping)
}
pub fn scan(
    source: &Path,
    target: &Path,
    rec: bool,
    rule: &str,
    cancel: &AtomicBool,
    progress: impl Fn(usize, usize),
) -> Result<Plan> {
    let custom = rule.strip_prefix("custom:").map(custom_rules).transpose()?;
    let source = root(source)?;
    let target = root(target)?;
    if source == target || source.starts_with(&target) {
        return Err("overlap");
    }
    let mut plan = Plan {
        source: source.clone(),
        target: target.clone(),
        rows: vec![],
        skipped: 0,
    };
    let mut todo = vec![source.clone()];
    let mut candidates = vec![];
    let mut visited = 0;
    while let Some(dir) = todo.pop() {
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled");
        }
        if !safe_dir(&dir) {
            plan.skipped += 1;
            continue;
        }
        let it = match fs::read_dir(&dir) {
            Ok(v) => v,
            Err(_) if dir != source => {
                plan.skipped += 1;
                continue;
            }
            Err(_) => return Err("read"),
        };
        for e in it {
            visited += 1;
            if visited > 100000 {
                return Err("limit");
            }
            if cancel.load(Ordering::Relaxed) {
                return Err("cancelled");
            }
            let Ok(e) = e else {
                plan.skipped += 1;
                continue;
            };
            let p = e.path();
            let Ok(meta) = p.symlink_metadata() else {
                plan.skipped += 1;
                continue;
            };
            if link(&meta)
                || hidden(&meta)
                || protected(&p)
                || e.file_name().to_string_lossy().starts_with('.')
                || p.to_str().is_none()
            {
                plan.skipped += 1;
                continue;
            }
            if meta.is_dir() {
                if rec
                    && p != target
                    && !p.join(".git").exists()
                    && !p.join("Cargo.toml").exists()
                    && !p.join("package.json").exists()
                {
                    todo.push(p)
                }
                continue;
            }
            if !meta.is_file() || meta.permissions().readonly() {
                plan.skipped += 1;
                continue;
            }
            let Some(group) = category(&p) else {
                plan.skipped += 1;
                continue;
            };
            if custom.as_ref().is_some_and(|m| {
                !m.contains_key(
                    &p.extension()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_ascii_lowercase(),
                )
            }) {
                plan.skipped += 1;
                continue;
            }
            if candidates.len() >= LIMIT {
                return Err("limit");
            }
            candidates.push((p, group));
        }
    }
    candidates.sort();
    let mut hashes = HashMap::new();
    let mut names = HashMap::new();
    let total = candidates.len();
    for (i, (p, group)) in candidates.into_iter().enumerate() {
        progress(i, total);
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled");
        }
        let Ok(meta) = metadata(&p) else {
            plan.skipped += 1;
            continue;
        };
        let Ok(changed) = meta.modified() else {
            plan.skipped += 1;
            continue;
        };
        if changed < SystemTime::UNIX_EPOCH {
            plan.skipped += 1;
            continue;
        }
        let Ok(digest) = hash(&p, cancel) else {
            if cancel.load(Ordering::Relaxed) {
                return Err("cancelled");
            }
            plan.skipped += 1;
            continue;
        };
        let month = DateTime::<Local>::from(changed).format("%Y-%m").to_string();
        let sub = if let Some(ref m) = custom {
            PathBuf::from(
                m.get(
                    &p.extension()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_ascii_lowercase(),
                )
                .ok_or("ruleError")?,
            )
        } else {
            match rule {
                "type" => PathBuf::from(group),
                "month" => PathBuf::from(month),
                "both" => PathBuf::from(group).join(month),
                _ => return Err("invalid"),
            }
        };
        let to = sub.join(p.file_name().ok_or("invalid")?);
        let name = to.to_string_lossy().to_lowercase();
        let mut conflict = !vacant(&target.join(&to));
        if let Some(previous) = names.insert(name, plan.rows.len()) {
            plan.rows[previous].conflict = true;
            conflict = true;
        }
        let from = p.strip_prefix(&source).map_err(|_| "invalid")?.to_owned();
        *hashes.entry(digest.clone()).or_insert(0usize) += 1;
        plan.rows.push(Row {
            from,
            to,
            group: group.into(),
            size: meta.len(),
            digest,
            duplicate: false,
            conflict,
            changed,
        });
    }
    for row in &mut plan.rows {
        row.duplicate = hashes[&row.digest] > 1
    }
    progress(total, total);
    Ok(plan)
}
fn ensure_parent(root: &Path, relative: &Path) -> Result<()> {
    let mut folder = root.to_owned();
    for part in relative.parent().ok_or("invalid")?.components() {
        folder.push(part);
        if vacant(&folder) {
            fs::create_dir(&folder).map_err(|_| "write")?;
        }
        if !safe_dir(&folder) {
            return Err("unsafeDir");
        }
    }
    Ok(())
}
fn matches_file(p: &Path, row: &Row, original: bool) -> Result<()> {
    let m = metadata(p)?;
    if m.len() != row.size
        || m.permissions().readonly()
        || (original && m.modified().ok() != Some(row.changed))
        || hash(p, &AtomicBool::new(false))? != row.digest
    {
        return Err("changed");
    }
    Ok(())
}
fn verified_copy(a: &Path, b: &Path, row: &Row) -> Result<()> {
    let parent = b.parent().ok_or("invalid")?;
    let temp = tempfile::NamedTempFile::new_in(parent)
        .map_err(|_| "write")?
        .into_temp_path();
    let meta = metadata(a)?;
    // Prefer the native file copy implementation for platform-specific metadata.
    fs::copy(a, &temp).map_err(|_| "write")?;
    let f = OpenOptions::new()
        .write(true)
        .open(&temp)
        .map_err(|_| "write")?;
    f.set_modified(meta.modified().map_err(|_| "read")?)
        .map_err(|_| "write")?;
    f.sync_all().map_err(|_| "write")?;
    drop(f);
    if hash(&temp, &AtomicBool::new(false))? != row.digest {
        return Err("changed");
    }
    temp.persist_noclobber(b).map_err(|_| "collision")?;
    Ok(())
}
fn transfer(plan: &Plan, row: &Row, undo: bool) -> Result<()> {
    let (src, dst, from, to) = if undo {
        (&plan.target, &plan.source, &row.to, &row.from)
    } else {
        (&plan.source, &plan.target, &row.from, &row.to)
    };
    if !safe_relative(from)
        || !safe_relative(to)
        || from.file_name() != to.file_name()
        || category(from).is_none()
        || protected(from)
        || protected(to)
    {
        return Err("invalid");
    }
    let a = src.join(from);
    let b = dst.join(to);
    if !safe_dir(a.parent().ok_or("invalid")?) || !safe_dir(dst) {
        return Err("unsafeDir");
    }
    if !vacant(&b) {
        return Err("collision");
    }
    matches_file(&a, row, !undo)?;
    ensure_parent(dst, to)?;
    if !vacant(&b) {
        return Err("collision");
    }
    if fs::hard_link(&a, &b).is_err() {
        if !vacant(&b) {
            return Err("collision");
        }
        verified_copy(&a, &b, row)?;
    }
    // Never discard a source unless both names still contain the reviewed bytes.
    if matches_file(&a, row, !undo).is_err() || matches_file(&b, row, false).is_err() {
        return Err("retained");
    }
    fs::remove_file(&a).map_err(|_| "retained")
}
fn batch_file(root: &Path, id: &str) -> Result<PathBuf> {
    if id.len() != 24 || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err("invalid");
    }
    Ok(root.join(id))
}
fn load(d: &Path) -> Result<Plan> {
    if !safe_dir(d) {
        return Err("unsafeDir");
    }
    let p = d.join("plan.json");
    if metadata(&p)?.len() > 64 * 1024 * 1024 {
        return Err("invalid");
    }
    let plan: Plan =
        serde_json::from_reader(File::open(p).map_err(|_| "read")?).map_err(|_| "invalid")?;
    if plan.rows.len() > LIMIT {
        return Err("invalid");
    }
    Ok(plan)
}
fn acquire(root: &Path) -> Result<File> {
    fs::create_dir_all(root).map_err(|_| "write")?;
    if !safe_dir(root) {
        return Err("unsafeDir");
    }
    let f = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join("lock"))
        .map_err(|_| "write")?;
    f.try_lock_exclusive().map_err(|_| "busy")?;
    Ok(f)
}
fn mark(d: &Path, i: usize, tag: &str) -> Result<()> {
    File::create_new(d.join(format!("{i}.{tag}")))
        .and_then(|f| f.sync_all())
        .map_err(|_| "journal")
}
fn pending(d: &Path, i: usize) -> bool {
    d.join(format!("{i}.ok")).is_file() && !d.join(format!("{i}.undo")).exists()
}
pub fn history(root: &Path) -> Result<Vec<Batch>> {
    if !root.exists() {
        return Ok(vec![]);
    }
    let mut batches = vec![];
    for e in fs::read_dir(root).map_err(|_| "read")?.flatten() {
        let id = e.file_name().to_string_lossy().into_owned();
        let Ok(d) = batch_file(root, &id) else {
            continue;
        };
        let Ok(p) = load(&d) else { continue };
        let total = (0..p.rows.len())
            .filter(|i| d.join(format!("{i}.ok")).is_file())
            .count();
        let left = (0..p.rows.len()).filter(|&i| pending(&d, i)).count();
        if total > 0 {
            batches.push(Batch {
                id,
                source: p.source,
                target: p.target,
                total,
                left,
            })
        }
    }
    batches.sort_by(|a, b| b.id.cmp(&a.id));
    Ok(batches)
}
pub fn preview_undo(root: &Path, id: &str) -> Result<Plan> {
    let d = batch_file(root, id)?;
    let mut p = load(&d)?;
    p.rows = p
        .rows
        .into_iter()
        .enumerate()
        .filter_map(|(i, r)| pending(&d, i).then_some(r))
        .collect();
    Ok(p)
}
fn process(
    d: &Path,
    p: &Plan,
    undo: bool,
    cancel: &AtomicBool,
    progress: impl Fn(usize, usize),
) -> Result<Report> {
    if root(&p.source)? != p.source
        || root(&p.target)? != p.target
        || p.source.starts_with(&p.target)
    {
        return Err("unsafeDir");
    }
    let mut report = Report::default();
    for (i, row) in p.rows.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            report.stopped = true;
            break;
        }
        if undo && !pending(d, i) {
            continue;
        }
        progress(i, p.rows.len());
        let name = row.from.to_string_lossy().into_owned();
        match transfer(p, row, undo) {
            Ok(()) => {
                report.moved += 1;
                if let Err(e) = mark(d, i, if undo { "undo" } else { "ok" }) {
                    report.errors.push((name, e.into()));
                    report.stopped = true;
                    break;
                }
            }
            Err(e) => report.errors.push((name, e.into())),
        }
    }
    Ok(report)
}
pub fn apply(
    store: &Path,
    p: &Plan,
    ids: &[usize],
    cancel: &AtomicBool,
    progress: impl Fn(usize, usize),
) -> Result<Report> {
    let mut seen = HashSet::new();
    let mut selected = Plan {
        source: p.source.clone(),
        target: p.target.clone(),
        rows: vec![],
        skipped: 0,
    };
    for &i in ids {
        let r = p.rows.get(i).ok_or("invalid")?;
        if r.conflict || !seen.insert(i) {
            return Err("invalid");
        }
        selected.rows.push(r.clone())
    }
    if selected.rows.is_empty() {
        return Err("invalid");
    }
    let _lock = acquire(store)?;
    let id = Local::now().format("%Y%m%d%H%M%S%9f").to_string() + "0";
    let d = batch_file(store, &id)?;
    fs::create_dir(&d).map_err(|_| "write")?;
    let mut f = File::create_new(d.join("plan.json")).map_err(|_| "write")?;
    f.write_all(&serde_json::to_vec(&selected).map_err(|_| "invalid")?)
        .and_then(|_| f.sync_all())
        .map_err(|_| "write")?;
    process(&d, &selected, false, cancel, progress)
}
pub fn undo(
    store: &Path,
    id: &str,
    cancel: &AtomicBool,
    progress: impl Fn(usize, usize),
) -> Result<Report> {
    let _lock = acquire(store)?;
    let d = batch_file(store, id)?;
    process(&d, &load(&d)?, true, cancel, progress)
}

#[cfg(test)]
mod tests {
    use super::*;
    static FLAG: AtomicBool = AtomicBool::new(false);
    static RUN: &AtomicBool = &FLAG;
    fn fixture() -> (tempfile::TempDir, PathBuf, PathBuf, PathBuf) {
        let d = tempfile::Builder::new()
            .prefix("FileSortFixture-")
            .tempdir()
            .unwrap();
        let dir = dunce::canonicalize(d.path()).unwrap();
        let from = dir.join("from");
        let to = dir.join("to");
        fs::create_dir(&from).unwrap();
        fs::create_dir(&to).unwrap();
        (d, from, to, dir.join("journal"))
    }
    fn plan(a: &Path, b: &Path) -> Plan {
        scan(a, b, true, "type", RUN, |_, _| {}).unwrap()
    }
    #[test]
    fn custom_preview() {
        let (_d, a, b, j) = fixture();
        fs::write(a.join("A.PDF"), "test").unwrap();
        fs::write(a.join("B.jpg"), "other").unwrap();
        let p = scan(
            &a,
            &b,
            false,
            "custom:pdf,txt=资料;png=Photos",
            RUN,
            |_, _| {},
        )
        .unwrap();
        assert_eq!(p.rows.len(), 1);
        assert_eq!(p.rows[0].to, Path::new("资料/A.PDF"));
        assert!(a.join("A.PDF").exists() && !b.join("资料").exists());
        assert_eq!(apply(&j, &p, &[0], RUN, |_, _| {}).unwrap().moved, 1);
        assert!(b.join("资料/A.PDF").is_file() && a.join("B.jpg").is_file());
        for bad in [
            "pdf=../outside",
            "pdf=CON",
            "pdf=bad/path",
            "pdf=AppData",
            "pdf=C:",
            "pdf=ok;PDF=other",
            "pdf=",
            "",
        ] {
            assert!(custom_rules(bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn preview_and_undo() {
        let (_d, a, b, j) = fixture();
        let f = a.join("报告.pdf");
        fs::write(&f, b"original").unwrap();
        let p = plan(&a, &b);
        assert_eq!(p.rows.len(), 1);
        assert!(f.is_file());
        assert_eq!(b.read_dir().unwrap().count(), 0);
        let report = apply(&j, &p, &[0], RUN, |_, _| {}).unwrap();
        assert_eq!(report.moved, 1, "{:?}", report.errors);
        assert!(!f.exists());
        assert_eq!(fs::read(b.join("Documents/报告.pdf")).unwrap(), b"original");
        let batch = history(&j).unwrap().pop().unwrap();
        assert_eq!(batch.left, 1);
        assert_eq!(preview_undo(&j, &batch.id).unwrap().rows.len(), 1);
        assert_eq!(undo(&j, &batch.id, RUN, |_, _| {}).unwrap().moved, 1);
        assert_eq!(fs::read(f).unwrap(), b"original");
        assert_eq!(history(&j).unwrap()[0].left, 0);
    }
    #[test]
    fn duplicate_and_collision() {
        let (_d, a, b, _) = fixture();
        fs::create_dir(a.join("sub")).unwrap();
        for n in ["one.txt", "two.txt", "sub/one.txt"] {
            fs::write(a.join(n), "same").unwrap()
        }
        let p = plan(&a, &b);
        assert_eq!(p.rows.len(), 3);
        assert!(p.rows.iter().all(|r| r.duplicate));
        assert_eq!(p.rows.iter().filter(|r| r.conflict).count(), 2);
        assert_eq!(
            scan(&a, &b, false, "both", RUN, |_, _| {})
                .unwrap()
                .rows
                .len(),
            2
        );
    }
    #[test]
    fn occupied_after_preview() {
        let (_d, a, b, j) = fixture();
        fs::write(a.join("a.png"), b"1").unwrap();
        let p = plan(&a, &b);
        fs::create_dir(b.join("Images")).unwrap();
        fs::write(b.join("Images/a.png"), b"2").unwrap();
        let r = apply(&j, &p, &[0], RUN, |_, _| {}).unwrap();
        assert_eq!(r.moved, 0);
        assert_eq!(r.errors[0].1, "collision");
        assert_eq!(fs::read(a.join("a.png")).unwrap(), b"1");
        assert_eq!(fs::read(b.join("Images/a.png")).unwrap(), b"2");
    }
    #[test]
    fn edited_source() {
        let (_d, a, b, j) = fixture();
        fs::write(a.join("a.jpg"), b"1").unwrap();
        let p = plan(&a, &b);
        fs::write(a.join("a.jpg"), b"2").unwrap();
        assert_eq!(
            apply(&j, &p, &[0], RUN, |_, _| {}).unwrap().errors[0].1,
            "changed"
        );
    }
    #[test]
    fn undo_protects_edits() {
        let (_d, a, b, j) = fixture();
        fs::write(a.join("x.mp3"), b"1").unwrap();
        let p = plan(&a, &b);
        apply(&j, &p, &[0], RUN, |_, _| {}).unwrap();
        let id = history(&j).unwrap().pop().unwrap().id;
        fs::write(a.join("x.mp3"), b"2").unwrap();
        assert_eq!(
            undo(&j, &id, RUN, |_, _| {}).unwrap().errors[0].1,
            "collision"
        );
        fs::remove_file(a.join("x.mp3")).unwrap();
        fs::write(b.join("Audio/x.mp3"), b"3").unwrap();
        assert_eq!(
            undo(&j, &id, RUN, |_, _| {}).unwrap().errors[0].1,
            "changed"
        );
        assert_eq!(history(&j).unwrap()[0].left, 1);
    }
    #[test]
    fn copy_fallback() {
        let (_d, a, b, _) = fixture();
        let f = a.join("1.zip");
        let t = b.join("1.zip");
        fs::write(&f, b"abc").unwrap();
        let p = plan(&a, &b);
        verified_copy(&f, &t, &p.rows[0]).unwrap();
        assert_eq!(fs::read(&t).unwrap(), b"abc");
        assert_eq!(verified_copy(&f, &t, &p.rows[0]), Err("collision"));
        assert!(f.exists());
    }
    #[test]
    fn exclusions() {
        let (_d, a, b, _) = fixture();
        for f in [
            "private.pem",
            "store.sqlite",
            "密码.txt",
            ".hidden.txt",
            "token.pdf",
            "id_rsa",
            "x.tmp",
            "cookies.db",
            "temp.part",
        ] {
            fs::write(a.join(f), b"test").unwrap()
        }
        fs::create_dir(a.join("AppData")).unwrap();
        fs::write(a.join("AppData/x.png"), "abc").unwrap();
        assert!(plan(&a, &b).rows.is_empty());
        assert!(!safe_relative(Path::new("../escape.pdf")));
        assert_eq!(category(Path::new("屏幕截图 123.PNG")), Some("Screenshots"));
        assert!(scan(&a, &a, false, "month", RUN, |_, _| {}).is_err());
    }
    #[test]
    fn select_and_stop() {
        let (_d, a, b, j) = fixture();
        for f in ["x.txt", "y.txt"] {
            fs::write(a.join(f), f).unwrap();
        }
        let p = plan(&a, &b);
        assert!(apply(&j, &p, &[2], RUN, |_, _| {}).is_err());
        let stop = AtomicBool::new(false);
        let r = apply(&j, &p, &[0, 1], &stop, |_, _| {
            stop.store(true, Ordering::Relaxed)
        })
        .unwrap();
        assert!(r.stopped);
        assert_eq!(r.moved, 1);
        assert!(a.join("y.txt").exists());
    }
    #[test]
    fn nested_archive() {
        let (_d, a, _, _) = fixture();
        let b = a.join("Output");
        fs::create_dir(&b).unwrap();
        fs::write(b.join("old.jpg"), "ok").unwrap();
        fs::write(a.join("new.jpg"), "new").unwrap();
        let p = scan(&a, &b, true, "both", RUN, |_, _| {}).unwrap();
        assert_eq!(p.rows.len(), 1);
        assert_eq!(p.rows[0].to.components().count(), 3);
        assert!(scan(&b, &a, true, "both", RUN, |_, _| {}).is_err());
    }
    #[cfg(unix)]
    #[test]
    fn symlink_guard() {
        let (_d, a, b, j) = fixture();
        fs::write(a.join("x.png"), b"1").unwrap();
        std::os::unix::fs::symlink(&b, a.join("link")).unwrap();
        let p = plan(&a, &b);
        assert_eq!(p.rows.len(), 1);
        std::os::unix::fs::symlink(&a, b.join("Images")).unwrap();
        assert_eq!(apply(&j, &p, &[0], RUN, |_, _| {}).unwrap().moved, 0);
        assert!(a.join("x.png").exists());
    }
}

pub mod loose_layout;
