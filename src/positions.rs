// Only the desktop shell view is changed. Never change file attributes or paths.
use filesort::Result;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};
use windows::{
    core::Interface,
    Win32::{
        Foundation::POINT,
        System::{Com::*, Variant::VARIANT},
        UI::Shell::*,
    },
};
const ERR: &str = "boxPositionFailed";
const GRID: u32 = FWF_SNAPTOGRID.0 as u32;
static EXIT: AtomicBool = AtomicBool::new(false);
static DESIRED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
#[derive(Default, Serialize, Deserialize, PartialEq, Clone)]
struct Record {
    snap: bool,
    original: BTreeMap<String, (i32, i32)>,
}
fn path(file: &str) -> Result<PathBuf> {
    Ok(dirs::data_local_dir()
        .ok_or(ERR)?
        .join("FileSort")
        .join(file))
}
fn write(p: &Path, data: &[u8]) -> Result<()> {
    let dir = p.parent().ok_or(ERR)?;
    fs::create_dir_all(dir).map_err(|_| ERR)?;
    let mut f = tempfile::NamedTempFile::new_in(dir).map_err(|_| ERR)?;
    f.write_all(data).map_err(|_| ERR)?;
    f.as_file().sync_all().map_err(|_| ERR)?;
    f.persist(p).map_err(|_| ERR)?;
    Ok(())
}
pub fn enabled() -> bool {
    path("collect-icons-v1")
        .ok()
        .and_then(|p| fs::read(p).ok())
        .as_deref()
        == Some(b"on")
}
pub fn enable(on: bool) -> Result<()> {
    write(&path("collect-icons-v1")?, if on { b"on" } else { b"off" })
}
fn hash(p: &Path) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(p.to_string_lossy().to_lowercase().as_bytes())
        .iter()
        .map(|v| format!("{v:02x}"))
        .collect()
}
struct Id(*mut Common::ITEMIDLIST);
impl Drop for Id {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.cast())) }
    }
}
struct Com;
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
unsafe fn desktop() -> windows::core::Result<IFolderView2> {
    let shell: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
    let dispatch = shell.FindWindowSW(
        &VARIANT::from(0i32),
        &VARIANT::default(),
        SWC_DESKTOP,
        &mut 0,
        SWFO_NEEDDISPATCH,
    )?;
    let provider: IServiceProvider = dispatch.cast()?;
    let browser: IShellBrowser = provider.QueryService(&SID_STopLevelBrowser)?;
    browser.QueryActiveShellView()?.cast()
}
unsafe fn icons(v: &IFolderView2) -> Result<BTreeMap<String, (Id, (i32, i32))>> {
    let mut out = BTreeMap::new();
    let mut buf = vec![0; 32768];
    for n in 0..v.ItemCount(SVGIO_ALLVIEW).map_err(|_| ERR)? {
        let id = Id(v.Item(n).map_err(|_| ERR)?);
        if !id.0.is_null() && SHGetPathFromIDListEx(id.0, &mut buf, GPFIDL_FLAGS(0)).as_bool() {
            let len = buf.iter().position(|&c| c == 0).ok_or(ERR)?;
            let name = String::from_utf16_lossy(&buf[..len]);
            let pt = v.GetItemPosition(id.0).map_err(|_| ERR)?;
            out.insert(hash(Path::new(&name)), (id, (pt.x, pt.y)));
        }
    }
    Ok(out)
}
fn update(wanted: &BTreeSet<String>) -> Result<()> {
    let p = path("desktop-recovery-v1.json")?;
    let mut record: Record = match fs::read(&p) {
        Ok(data) => serde_json::from_slice(&data).map_err(|_| ERR)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Record::default(),
        _ => return Err(ERR),
    };
    if wanted.is_empty() && record.original.is_empty() && !record.snap {
        return Ok(());
    }
    let save = |r: &Record| write(&p, &serde_json::to_vec(r).map_err(|_| ERR)?);
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|_| ERR)?;
        let _com = Com;
        let v = desktop().map_err(|_| ERR)?;
        let flags = v.GetCurrentFolderFlags().map_err(|_| ERR)?;
        let grid = flags & GRID != 0;
        let blocked =
            flags & FWF_AUTOARRANGE.0 as u32 != 0 || (grid && !record.original.is_empty());
        let current = icons(&v)?;
        if current.is_empty() && !record.original.is_empty() {
            return Err(ERR);
        }
        let mut before = record.clone();
        if !blocked {
            for k in wanted {
                if let Some((_, point)) = current.get(k) {
                    record.original.entry(k.clone()).or_insert(*point);
                }
            }
            if grid && !record.original.is_empty() {
                record.snap = true
            }
        }
        if before != record {
            save(&record)?;
            before = record.clone();
        }
        if grid && !blocked && !record.original.is_empty() {
            v.SetCurrentFolderFlags(GRID, 0).map_err(|_| ERR)?;
        }
        let mut ids = vec![];
        let mut points = vec![];
        let mut release = vec![];
        for (k, old) in &record.original {
            let take = !blocked && wanted.contains(k);
            let Some((pidl, at)) = current.get(k) else {
                if !take {
                    release.push(k.clone())
                }
                continue;
            };
            let (x, y) = if take { (-2000, -2000) } else { *old };
            if !take {
                release.push(k.clone())
            }
            if *at != (x, y) {
                ids.push(pidl.0 as *const _);
                points.push(POINT { x, y });
            }
        }
        if !ids.is_empty() {
            v.SelectAndPositionItems(
                ids.len() as u32,
                ids.as_ptr(),
                Some(points.as_ptr()),
                SVSI_POSITIONITEM.0 as u32,
            )
            .map_err(|_| ERR)?;
            for (&id, pt) in ids.iter().zip(&points) {
                let now = v.GetItemPosition(id).map_err(|_| ERR)?;
                if (now.x, now.y) != (pt.x, pt.y) {
                    return Err(ERR);
                }
            }
        }
        for k in release {
            record.original.remove(&k);
        }
        if record.original.is_empty() {
            if record.snap && !grid {
                v.SetCurrentFolderFlags(GRID, GRID).map_err(|_| ERR)?;
            }
            if p.try_exists().map_err(|_| ERR)? {
                fs::remove_file(p).map_err(|_| ERR)?;
            }
        } else if before != record {
            save(&record)?;
        }
        if blocked && !wanted.is_empty() {
            return Err(ERR);
        }
    }
    Ok(())
}
pub fn setup() {
    let _ = update(&BTreeSet::new());
    // Explorer may bring items back after moving other icons. Check only
    // while icons are collected. Do not touch the desktop on an idle launch.
    std::thread::spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_secs(6));
        if EXIT.load(Ordering::Acquire) {
            break;
        }
        if let Ok(mut wanted) = DESIRED.lock() {
            if !wanted.is_empty() {
                if update(&wanted).is_err() {
                    wanted.clear();
                    let _ = update(&wanted);
                }
            }
        }
    });
}
pub fn restore() -> Result<()> {
    let mut desired = DESIRED.lock().map_err(|_| ERR)?;
    desired.clear();
    update(&desired)?;
    EXIT.store(true, Ordering::Release);
    Ok(())
}
#[tauri::command]
pub async fn box_collect(window: tauri::WebviewWindow, ids: Vec<String>) -> Result<()> {
    if window.label() != "main" || ids.len() > 5000 {
        return Err(ERR);
    }
    tauri::async_runtime::spawn_blocking(move || {
        let mut desired = DESIRED.lock().map_err(|_| ERR)?;
        if EXIT.load(Ordering::Acquire) {
            return Ok(());
        }
        let mut wanted = BTreeSet::new();
        if !ids.is_empty() && enabled() {
            let ids: BTreeSet<_> = ids.into_iter().collect();
            for item in filesort::desktop::inventory()?.items {
                if !item.external && ids.contains(&item.id) {
                    wanted.insert(hash(&item.path));
                }
            }
        }
        *desired = wanted;
        if let Err(e) = update(&desired) {
            desired.clear();
            let _ = update(&desired);
            return Err(e);
        }
        Ok(())
    })
    .await
    .map_err(|_| ERR)?
}
