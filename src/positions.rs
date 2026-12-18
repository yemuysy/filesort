// Only the desktop shell view is changed. Never change file attributes or paths.
use filesort::Result;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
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

#[derive(Default, Serialize, Deserialize, PartialEq, Clone)]
struct Record {
    snap: bool,
    original: BTreeMap<String, (i32, i32)>,
}
pub(crate) fn path(file: &str) -> Result<PathBuf> {
    Ok(dirs::data_local_dir()
        .ok_or(ERR)?
        .join("FileSort")
        .join(file))
}
pub(crate) fn write(p: &Path, data: &[u8]) -> Result<()> {
    let dir = p.parent().ok_or(ERR)?;
    fs::create_dir_all(dir).map_err(|_| ERR)?;
    let mut f = tempfile::NamedTempFile::new_in(dir).map_err(|_| ERR)?;
    f.write_all(data).map_err(|_| ERR)?;
    f.as_file().sync_all().map_err(|_| ERR)?;
    f.persist(p).map_err(|_| ERR)?;
    Ok(())
}
pub fn enabled() -> bool {
    path("desktop-layer-v2")
        .ok()
        .and_then(|p| fs::read(p).ok())
        .as_deref()
        == Some(b"on")
}
pub fn enable(on: bool) -> Result<()> {
    write(&path("desktop-layer-v2")?, if on { b"on" } else { b"off" })
}
pub(crate) fn hash(p: &Path) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(p.to_string_lossy().to_lowercase().as_bytes())
        .iter()
        .map(|v| format!("{v:02x}"))
        .collect()
}
pub(crate) struct Id(pub(crate) *mut Common::ITEMIDLIST);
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
pub(crate) unsafe fn desktop() -> windows::core::Result<IFolderView2> {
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
type LegacyIcons = BTreeMap<String, (Id, (i32, i32))>;
unsafe fn icons(v: &IFolderView2) -> Result<LegacyIcons> {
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
// Upgrade recovery only. New sessions never move Explorer icons or alter grid flags.
fn recover_old() -> Result<()> {
    let p = path("desktop-recovery-v1.json")?;
    let data = match fs::read(&p) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err(ERR),
    };
    let record: Record = serde_json::from_slice(&data).map_err(|_| ERR)?;
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|_| ERR)?;
        let _com = Com;
        let view = desktop().map_err(|_| ERR)?;
        let current = icons(&view)?;
        if record.original.keys().any(|k| !current.contains_key(k)) {
            let files = filesort::desktop::shell_ids()?;
            if files.iter().any(|(p, _)| {
                let k = hash(p);
                record.original.contains_key(&k) && !current.contains_key(&k)
            }) {
                return Err(ERR);
            }
        }
        let flags = view.GetCurrentFolderFlags().map_err(|_| ERR)?;
        if current.is_empty() && !record.original.is_empty() {
            return Err(ERR);
        }
        let mut ids = Vec::new();
        let mut points = Vec::new();
        for (key, &(x, y)) in &record.original {
            if let Some((id, (-2000, -2000))) = current.get(key) {
                ids.push(id.0 as *const _);
                points.push(POINT { x, y });
            }
        }
        if !ids.is_empty() {
            if flags & FWF_AUTOARRANGE.0 as u32 != 0 {
                return Err(ERR);
            }
            view.SelectAndPositionItems(
                ids.len() as u32,
                ids.as_ptr(),
                Some(points.as_ptr()),
                SVSI_POSITIONITEM.0 as u32,
            )
            .map_err(|_| ERR)?;
            for &id in &ids {
                let p = view.GetItemPosition(id).map_err(|_| ERR)?;
                if (p.x, p.y) == (-2000, -2000) {
                    return Err(ERR);
                }
            }
        }
        if record.snap && flags & GRID == 0 && flags & FWF_AUTOARRANGE.0 as u32 == 0 {
            view.SetCurrentFolderFlags(GRID, GRID).map_err(|_| ERR)?;
        }
    }
    fs::remove_file(p).map_err(|_| ERR)
}
pub fn setup(app: tauri::AppHandle) {
    crate::loose::setup(app);
}
pub(crate) fn recover() -> Result<()> {
    recover_old()
}
pub fn restore() -> Result<()> {
    if !EXIT.swap(true, Ordering::AcqRel) {
        if let Err(e) = crate::loose::stop() {
            EXIT.store(false, Ordering::Release);
            return Err(e);
        }
    }
    Ok(())
}
#[tauri::command]
pub async fn box_collect(window: tauri::WebviewWindow, ids: Vec<String>) -> Result<()> {
    if window.label() != "main" || ids.len() > 5000 {
        return Err(ERR);
    }
    tauri::async_runtime::spawn_blocking(move || {
        if EXIT.load(Ordering::Acquire) {
            return Ok(());
        }
        let selected = if enabled() {
            ids.into_iter().collect::<BTreeSet<_>>()
        } else {
            BTreeSet::new()
        };
        crate::loose::update(selected)
    })
    .await
    .map_err(|_| ERR)?
}
