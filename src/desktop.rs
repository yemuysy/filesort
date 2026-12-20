// Desktop inventory is separate from archive plans. It never moves or follows entries.
use crate::{hidden, link, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

#[cfg(windows)]
pub mod recycle;
#[cfg(windows)]
mod virtual_link;

#[derive(Serialize, Debug)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub public: bool,
    pub external: bool,
    pub kind: &'static str,
    pub state: &'static str,
    pub stamp: String,
    #[serde(skip)]
    pub path: PathBuf,
}
#[derive(Serialize, Default)]
pub struct Catalog {
    pub items: Vec<Entry>,
    pub skipped: usize,
}
fn digest(s: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for b in Sha256::digest(s.as_bytes()) {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 15) as usize] as char);
    }
    out
}
fn kind(p: &Path, dir: bool) -> &'static str {
    if dir {
        return if cfg!(target_os = "macos") && p.extension().is_some_and(|v| v == "app") {
            "apps"
        } else {
            "folders"
        };
    }
    match p
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "lnk" | "appref-ms" | "desktop" | "exe" | "appimage" => "apps",
        "url" | "webloc" => "webLinks",
        _ => match crate::category(p) {
            Some("Documents") => "documents",
            Some("Images" | "Screenshots" | "Audio" | "Videos") => "media",
            _ => "otherFiles",
        },
    }
}
fn desktop_id(public: bool, name: &str) -> String {
    digest(&format!("{public}:{name}"))
}

// Match Explorer entries without loading each shortcut or resolving its target.
#[cfg(windows)]
pub fn shell_ids() -> Result<Vec<(PathBuf, String)>> {
    let mut result = vec![];
    for (public, root) in [(false, dirs::desktop_dir()), (true, win::public_desktop())] {
        let Some(root) = root else { continue };
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries {
            let entry = entry.map_err(|_| "deskUnavailable")?;
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if result.len() >= 10000 {
                return Err("deskLimit");
            }
            result.push((entry.path(), desktop_id(public, &name)));
        }
    }
    Ok(result)
}
fn entry(path: PathBuf, public: bool) -> Result<Option<Entry>> {
    let name = path
        .file_name()
        .and_then(|v| v.to_str())
        .ok_or("deskUnavailable")?
        .to_owned();
    if name.starts_with('.')
        || name.eq_ignore_ascii_case("desktop.ini")
        || name.eq_ignore_ascii_case("thumbs.db")
    {
        return Ok(None);
    }
    let meta = path.symlink_metadata().map_err(|_| "deskUnavailable")?;
    if hidden(&meta) {
        return Ok(None);
    }
    if link(&meta) || !(meta.is_file() || meta.is_dir()) {
        return Err("deskUnavailable");
    }
    let id = desktop_id(public, &name);
    let kind = kind(&path, meta.is_dir());
    let mut state = "available";
    if meta.is_file()
        && path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("lnk"))
    {
        #[cfg(windows)]
        {
            state = win::shortcut(&path)
        }
        #[cfg(not(windows))]
        {
            state = "unchecked"
        }
    }
    let stamp = digest(&format!(
        "{}:{:?}:{kind}:{state}",
        meta.len(),
        meta.modified().ok()
    ));
    Ok(Some(Entry {
        id,
        name,
        public,
        external: false,
        kind,
        state,
        stamp,
        path,
    }))
}
fn read_roots(
    roots: &[(bool, PathBuf)],
    wanted: Option<&HashMap<String, String>>,
) -> Result<Catalog> {
    let mut out = Catalog::default();
    let mut read = false;
    for (public, root) in roots {
        let Ok(list) = fs::read_dir(root) else {
            out.skipped += 1;
            continue;
        };
        read = true;
        for file in list {
            if out.items.len() >= 5000 {
                return Err("deskLimit");
            }
            match file.map_err(|_| "deskUnavailable").and_then(|f| {
                // The caller provides opaque IDs, never paths. Filter names first,
                // before reading file attributes or invoking the Shell link loader.
                if let Some(ids) = wanted {
                    let name = f.file_name();
                    let name = name.to_str().ok_or("deskUnavailable")?;
                    if !ids.contains_key(&desktop_id(*public, name)) {
                        return Ok(None);
                    }
                }
                entry(f.path(), *public)
            }) {
                Ok(Some(item)) => out.items.push(item),
                Ok(None) => (),
                Err(_) => out.skipped += 1,
            }
        }
    }
    if !read {
        return Err("deskUnavailable");
    }
    if wanted.is_none() {
        out.items.sort_by_cached_key(|i| i.name.to_lowercase());
    }
    Ok(out)
}
fn roots() -> Vec<(bool, PathBuf)> {
    let mut roots = Vec::new();
    if let Some(p) = dirs::desktop_dir() {
        roots.push((false, p))
    }
    #[cfg(windows)]
    if let Some(p) = win::public_desktop() {
        if !roots.iter().any(|(_, root)| root == &p) {
            roots.push((true, p))
        }
    }
    roots
}
pub fn inventory() -> Result<Catalog> {
    #[cfg(windows)]
    let _com = win::Apartment::new();
    let catalog = read_roots(&roots(), None)?;
    #[cfg(windows)]
    let catalog = {
        let mut result = references::extend(catalog, None);
        result.items.push(recycle::entry());
        result
    };
    Ok(catalog)
}
#[cfg(any(windows, test))]
fn requested_icons<T>(
    items: Vec<Entry>,
    mut remaining: HashMap<String, String>,
    mut icon: impl FnMut(&Entry) -> Option<T>,
) -> Vec<(String, T)> {
    items
        .into_iter()
        .filter_map(|item| {
            if item.state != "available"
                || item.kind == "webLinks"
                || remaining.get(&item.id) != Some(&item.stamp)
            {
                return None;
            }
            remaining.remove(&item.id);
            icon(&item).map(|image| (item.id, image))
        })
        .collect()
}

/// Select only entries known to the desktop or explicitly added to FileSort.
/// Recheck their current target and stamp before invoking the icon provider.
#[cfg(windows)]
pub fn icons<T>(
    wanted: HashMap<String, String>,
    icon: impl FnMut(&Entry) -> Option<T>,
) -> Result<Vec<(String, T)>> {
    if wanted.len() > 64 {
        return Err("deskLimit");
    }
    if wanted.is_empty() {
        return Ok(vec![]);
    }
    let _com = win::Apartment::new();
    let bin = wanted.contains_key(&recycle::id());
    let mut catalog = if bin && wanted.len() == 1 {
        Catalog::default()
    } else {
        let mut catalog = read_roots(&roots(), Some(&wanted))?;
        if catalog.items.len() < wanted.len() - usize::from(bin) {
            catalog = references::extend(catalog, Some(&wanted));
        }
        catalog
    };
    if bin {
        catalog.items.push(recycle::entry());
    }
    Ok(requested_icons(catalog.items, wanted, icon))
}
impl Catalog {
    fn resolve(&self, id: &str, stamp: &str, reveal: bool) -> Result<&Path> {
        let item = self
            .items
            .iter()
            .find(|item| item.id == id && item.stamp == stamp)
            .ok_or("deskChanged")?;
        if item.kind == "recycleBin" {
            return Err("deskChanged");
        }
        if !reveal && item.state == "broken" {
            return Err("broken");
        }
        Ok(&item.path)
    }
}
pub fn open(id: &str, stamp: &str, reveal: bool) -> Result<()> {
    #[cfg(windows)]
    if id == recycle::id() {
        return recycle::open(stamp, reveal);
    }
    let catalog = inventory()?;
    let file = catalog.resolve(id, stamp, reveal)?;
    let path = if reveal {
        file.parent().ok_or("deskChanged")?
    } else {
        file
    };
    #[cfg(windows)]
    {
        win::open(path)
    }
    #[cfg(not(windows))]
    {
        let tool = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        std::process::Command::new(tool)
            .arg(path)
            .spawn()
            .map_err(|_| "deskOpenError")?;
        Ok(())
    }
}
/// Show the Windows Shell context menu for one catalog item. The catalog and
/// stamp are rechecked before any shell extension is called.
/// 为单个桌面项目显示 Windows Shell 原生右键菜单。调用 Shell 扩展前重新核对清单和版本戳。
pub fn context(id: &str, stamp: &str, owner: isize) -> Result<()> {
    #[cfg(windows)]
    {
        if id == recycle::id() {
            return recycle::context(stamp, owner);
        }
        let catalog = inventory()?;
        let path = catalog.resolve(id, stamp, false)?;
        win::context(path, owner)
    }
    #[cfg(not(windows))]
    {
        let _ = (id, stamp, owner);
        Err("deskContext")
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows::{
        core::{Interface, HSTRING, PCSTR, PCWSTR},
        Win32::{
            Storage::FileSystem::GetDriveTypeW,
            System::Com::*,
            UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL},
        },
    };
    pub(super) struct Apartment;
    impl Apartment {
        pub fn new() -> Option<Self> {
            unsafe {
                CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                    .ok()
                    .ok()
                    .map(|_| Self)
            }
        }
    }
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    pub fn public_desktop() -> Option<PathBuf> {
        unsafe {
            let ptr =
                SHGetKnownFolderPath(&FOLDERID_PublicDesktop, KF_FLAG_DONT_VERIFY, None).ok()?;
            let p = ptr.to_string().ok().map(PathBuf::from);
            CoTaskMemFree(Some(ptr.0.cast()));
            p
        }
    }
    // Never call Resolve: no network searches, repair prompts or writes to the link.
    pub fn shortcut(path: &Path) -> &'static str {
        unsafe {
            let Ok(shell): windows::core::Result<IShellLinkW> =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            else {
                return "unchecked";
            };
            let Ok(file) = shell.cast::<IPersistFile>() else {
                return "unchecked";
            };
            if file
                .Load(&HSTRING::from(path.as_os_str()), STGM_READ)
                .is_err()
            {
                return "unchecked";
            }
            let mut buf = [0u16; 32768];
            if shell
                .GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
                .is_err()
            {
                return "unchecked";
            }
            let Some(n) = buf.iter().position(|v| *v == 0) else {
                return "unchecked";
            };
            if n == 0 {
                return if super::virtual_link::verified(&shell) {
                    "available"
                } else {
                    "unchecked"
                };
            }
            let Ok(s) = String::from_utf16(&buf[..n]) else {
                return "unchecked";
            };
            if s.len() < 3
                || !s.as_bytes()[0].is_ascii_alphabetic()
                || &s.as_bytes()[1..3] != b":\\"
                || s.contains('%')
            {
                return "unchecked";
            }
            if GetDriveTypeW(&HSTRING::from(&s[..3])) != 3 {
                return "unchecked";
            }
            match Path::new(&s).try_exists() {
                Ok(false) => "broken",
                Ok(true) => "available",
                Err(_) => "unchecked",
            }
        }
    }
    pub fn open(path: &Path) -> Result<()> {
        let _com = Apartment::new();
        let result = unsafe {
            ShellExecuteW(
                None,
                PCWSTR::null(),
                &HSTRING::from(path.as_os_str()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if result.0 as usize <= 32 {
            Err("deskOpenError")
        } else {
            Ok(())
        }
    }

    /// Display and invoke the real Shell menu for a filesystem path. The
    /// caller owns the STA and the path has already passed catalog validation.
    pub fn context(path: &Path, owner: isize) -> Result<()> {
        let _com = Apartment::new().ok_or("deskContext")?;
        let mut pidl = std::ptr::null_mut();
        unsafe {
            SHParseDisplayName(&HSTRING::from(path.as_os_str()), None, &mut pidl, 0, None)
                .map_err(|_| "deskChanged")?;
        }
        if pidl.is_null() {
            return Err("deskChanged");
        }
        let result = unsafe { context_pidl(pidl, owner) };
        unsafe { CoTaskMemFree(Some(pidl.cast())) };
        result
    }

    /// Same menu path for virtual Shell objects such as Recycle Bin. The PIDL
    /// remains owned by the caller and is never freed here.
    pub(super) unsafe fn context_pidl(
        pidl: *const windows::Win32::UI::Shell::Common::ITEMIDLIST,
        owner: isize,
    ) -> Result<()> {
        use std::ptr::null_mut;
        use windows::Win32::{
            Foundation::{HWND, POINT},
            UI::WindowsAndMessaging::{
                CreatePopupMenu, DestroyMenu, GetCursorPos, PostMessageW, SetForegroundWindow,
                TrackPopupMenu, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_NULL,
            },
        };
        if pidl.is_null() {
            return Err("deskChanged");
        }
        let mut child = null_mut();
        let folder: IShellFolder =
            SHBindToParent(pidl, Some(&mut child)).map_err(|_| "deskContext")?;
        if child.is_null() {
            return Err("deskContext");
        }
        let menu: IContextMenu = folder
            .GetUIObjectOf(HWND(owner as _), &[child as *const _], None)
            .map_err(|_| "deskContext")?;
        let popup = CreatePopupMenu().map_err(|_| "deskContext")?;
        if popup.0.is_null() {
            return Err("deskContext");
        }
        let queried = menu.QueryContextMenu(popup, 0, 1, 0x7fff, CMF_NORMAL);
        if queried.is_err() {
            DestroyMenu(popup).ok();
            return Err("deskContext");
        }
        let mut point = POINT::default();
        if GetCursorPos(&mut point).is_err() {
            DestroyMenu(popup).ok();
            return Err("deskContext");
        }
        let hwnd = HWND(owner as _);
        let _ = SetForegroundWindow(hwnd);
        let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON;
        let selected = TrackPopupMenu(popup, flags, point.x, point.y, Some(0), hwnd, None);
        // Required by the Shell when a popup is owned by a non-Explorer window.
        let _ = PostMessageW(
            Some(hwnd),
            WM_NULL,
            windows::Win32::Foundation::WPARAM(0),
            windows::Win32::Foundation::LPARAM(0),
        );
        DestroyMenu(popup).ok();
        let selected = selected.0 as u32;
        if selected == 0 {
            return Ok(());
        }
        let verb = (selected - 1) as usize as *const u8;
        let info = CMINVOKECOMMANDINFO {
            cbSize: std::mem::size_of::<CMINVOKECOMMANDINFO>() as u32,
            hwnd,
            lpVerb: PCSTR(verb),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        menu.InvokeCommand(&info).map_err(|_| "deskContext")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inventory_separates_roots_and_never_moves_items() {
        let temp = tempfile::tempdir().unwrap();
        let a = temp.path().join("me");
        let b = temp.path().join("public");
        for d in [&a, &b] {
            fs::create_dir(d).unwrap();
            fs::write(d.join("项目 A.lnk"), "fixture").unwrap();
        }
        fs::write(a.join("desktop.ini"), "skip").unwrap();
        fs::write(a.join("site.url"), "fixture").unwrap();
        fs::write(a.join("notes.pdf"), "fixture").unwrap();
        fs::create_dir(b.join("照片")).unwrap();
        let roots = vec![(false, a.clone()), (true, b.clone())];
        let cat = read_roots(&roots, None).unwrap();
        assert_eq!(cat.items.len(), 5);
        let links: Vec<_> = cat.items.iter().filter(|i| i.kind == "apps").collect();
        assert_eq!(links.len(), 2);
        assert_ne!(links[0].id, links[1].id);
        let first = links[0];
        assert_eq!(cat.resolve("../folder", "fake", true), Err("deskChanged"));
        assert_eq!(cat.resolve(&first.id, "old", false), Err("deskChanged"));
        assert_eq!(fs::read_to_string(&first.path).unwrap(), "fixture");
        fs::write(&first.path, "replacement").unwrap();
        assert_eq!(
            read_roots(&roots, None)
                .unwrap()
                .resolve(&first.id, &first.stamp, false),
            Err("deskChanged")
        );
        assert!(cat.items.iter().any(|i| i.kind == "webLinks"));
        assert!(cat.items.iter().any(|i| i.kind == "documents"));
        assert!(cat.items.iter().any(|i| i.kind == "folders"));
        assert!(!serde_json::to_string(&cat).unwrap().contains("path"));
    }
    #[test]
    fn icon_selection_keeps_stable_ids_and_ignores_stale_or_unrequested_rows() {
        let dir = tempfile::tempdir().unwrap();
        let pubdir = tempfile::tempdir().unwrap();
        for base in [dir.path(), pubdir.path()] {
            fs::write(base.join("same 文件.txt"), "v1").unwrap();
            fs::write(base.join("site.url"), "fixture").unwrap();
        }
        let roots = [
            (false, dir.path().to_owned()),
            (true, pubdir.path().to_owned()),
        ];
        let id = desktop_id(false, "same 文件.txt");
        let old: String = Sha256::digest("false:same 文件.txt".as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(id, old);
        let wanted = read_roots(&roots, None)
            .unwrap()
            .items
            .into_iter()
            .filter(|e| !e.public)
            .map(|e| (e.id, e.stamp))
            .collect::<HashMap<_, _>>();
        let filtered = || read_roots(&roots, Some(&wanted)).unwrap().items;
        assert_eq!(filtered().len(), 2);
        let selected = requested_icons(filtered(), wanted.clone(), |e| Some(e.name.clone()));
        assert_eq!(selected, [(id, "same 文件.txt".into())]);
        fs::write(dir.path().join("same 文件.txt"), "new contents").unwrap();
        assert!(requested_icons(filtered(), wanted.clone(), |_| Some(())).is_empty());
        let mut rows = filtered();
        for e in &mut rows {
            e.state = "unchecked";
        }
        let stamps = rows
            .iter()
            .map(|e| (e.id.clone(), e.stamp.clone()))
            .collect();
        assert!(requested_icons(rows, stamps, |_| Some(())).is_empty());
    }
    #[test]
    fn missing_and_empty_desktop() {
        let temp = tempfile::tempdir().unwrap();
        let mut roots = vec![(false, temp.path().join("absent"))];
        assert!(read_roots(&roots, None).is_err());
        roots.push((true, temp.path().to_owned()));
        let cat = read_roots(&roots, None).unwrap();
        assert_eq!(cat.skipped, 1);
        assert!(cat.items.is_empty());
    }
}

#[cfg(all(windows, test))]
#[test]
fn local_shortcut_state_and_reveal() {
    use windows::{
        core::{Interface, HSTRING},
        Win32::{
            System::Com::*,
            UI::Shell::{IShellLinkW, ShellLink},
        },
    };
    let _com = win::Apartment::new();
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("测试.lnk");
    let target = root.path().join("target.txt");
    fs::write(&target, "test").unwrap();
    unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
        shell.SetPath(&HSTRING::from(target.as_os_str())).unwrap();
        let file: IPersistFile = shell.cast().unwrap();
        file.Save(&HSTRING::from(path.as_os_str()), true).unwrap();
    }
    assert_eq!(win::shortcut(&path), "available");
    let old = entry(path.clone(), false).unwrap().unwrap();
    fs::remove_file(target).unwrap();
    let item = entry(path.clone(), false).unwrap().unwrap();
    assert_eq!(item.state, "broken");
    assert_eq!(old.id, item.id);
    assert_ne!(old.stamp, item.stamp);
    let cat = Catalog {
        items: vec![item],
        skipped: 0,
    };
    let item = &cat.items[0];
    for reveal in [true, false] {
        assert_eq!(cat.resolve(&old.id, &old.stamp, reveal), Err("deskChanged"));
    }
    assert_eq!(cat.resolve(&item.id, &item.stamp, false), Err("broken"));
    assert_eq!(cat.resolve(&item.id, &item.stamp, true), Ok(path.as_path()));
}

#[cfg(windows)]
pub mod references {
    use super::*;
    use std::{io::Write, sync::Mutex};
    static LOCK: Mutex<()> = Mutex::new(());
    fn store() -> Result<PathBuf> {
        Ok(dirs::data_local_dir()
            .ok_or("write")?
            .join("FileSort")
            .join("box-paths.json"))
    }
    fn paths() -> Result<Vec<PathBuf>> {
        let p = store()?;
        if !p.try_exists().map_err(|_| "read")? {
            return Ok(vec![]);
        }
        let meta = p.symlink_metadata().map_err(|_| "read")?;
        if link(&meta) || meta.len() > 2 * 1024 * 1024 {
            return Err("read");
        }
        serde_json::from_slice(&fs::read(p).map_err(|_| "read")?).map_err(|_| "read")
    }
    fn reference_id(s: &str) -> String {
        digest(&format!("reference:{}", s.to_lowercase()))
    }
    fn file(p: &Path) -> Result<Entry> {
        let s = p.to_str().ok_or("boxOnly")?;
        let bytes = s.as_bytes();
        if bytes.len() < 4
            || !bytes[0].is_ascii_alphabetic()
            || &bytes[1..3] != b":\\"
            || s[3..].contains(':')
            || p.components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err("boxOnly");
        }
        let drive = [bytes[0] as u16, 58, 92, 0];
        if unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(drive.as_ptr()) } != 3 {
            return Err("boxOnly");
        }
        let mut item = entry(p.to_owned(), false)?.ok_or("boxOnly")?;
        item.external = true;
        item.id = reference_id(s);
        Ok(item)
    }
    pub(super) fn extend(
        mut catalog: Catalog,
        wanted: Option<&HashMap<String, String>>,
    ) -> Catalog {
        if let Ok(entries) = paths() {
            for path in entries.into_iter().take(5000) {
                if let Some(ids) = wanted {
                    if !path
                        .to_str()
                        .is_some_and(|s| ids.contains_key(&reference_id(s)))
                    {
                        continue;
                    }
                }
                if let Ok(item) = file(&path) {
                    catalog.items.push(item)
                }
            }
        }
        catalog
    }
    // Called only with OS drop paths or an explicit native file selection, never imported JSON.
    pub fn add(inputs: &[PathBuf]) -> Result<Vec<String>> {
        if inputs.is_empty() || inputs.len() > 5000 {
            return Err("boxOnly");
        }
        let _guard = LOCK.lock().map_err(|_| "write")?;
        let _com = win::Apartment::new();
        let catalog = inventory()?;
        let mut refs = paths()?;
        let mut ids = vec![];
        let mut changed = false;
        for p in inputs {
            let s = p.to_str().ok_or("boxOnly")?;
            let path = s.strip_prefix(r"\\?\").unwrap_or(s);
            if let Some(found) = catalog.items.iter().find(|i| {
                i.kind != "recycleBin" && i.path.to_string_lossy().eq_ignore_ascii_case(path)
            }) {
                ids.push(found.id.clone());
                continue;
            }
            let item = file(Path::new(path))?;
            if !refs.contains(&item.path) {
                refs.push(item.path);
                changed = true;
            }
            ids.push(item.id);
        }
        if changed {
            save(&refs)?;
        }
        Ok(ids)
    }

    fn save(refs: &[PathBuf]) -> Result<()> {
        let p = store()?;
        let root = p.parent().ok_or("write")?;
        let bytes = serde_json::to_vec(&refs).map_err(|_| "write")?;
        if refs.len() > 5000 || bytes.len() > 2 * 1024 * 1024 {
            return Err("deskLimit");
        }
        fs::create_dir_all(root).map_err(|_| "write")?;
        let mut file = tempfile::NamedTempFile::new_in(root).map_err(|_| "write")?;
        file.write_all(&bytes).map_err(|_| "write")?;
        file.persist(p).map_err(|_| "write")?;

        Ok(())
    }
    pub fn forget(ids: Vec<String>) -> Result<()> {
        if ids.len() > 15000 {
            return Err("deskLimit");
        }
        let _guard = LOCK.lock().map_err(|_| "write")?;
        let mut refs = paths()?;
        let len = refs.len();
        let ids: std::collections::HashSet<_> = ids.into_iter().collect();
        refs.retain(|p| !ids.contains(&reference_id(&p.to_string_lossy())));
        if len != refs.len() {
            save(&refs)?;
        }
        Ok(())
    }
}
