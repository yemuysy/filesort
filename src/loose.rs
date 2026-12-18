//! A separate STA owns the loose desktop tiles. Never move the real icons.
use crate::{
    desktop_lease::{self, Lease},
    layer_wake::Wake,
    loose_tiles::Tile,
    positions::{self, Id},
};
use filesort::{
    loose_layout::{place, Rect},
    Result,
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    mem::size_of,
    path::Path,
    ptr::null_mut,
    sync::{mpsc, Arc, OnceLock, Weak},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};
use windows::Win32::{
    Foundation::{HWND, POINT},
    System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED},
    UI::Shell::{self, SHGetPathFromIDListEx, GPFIDL_FLAGS, SVGIO_ALLVIEW},
};
use windows_sys::Win32::{
    Foundation::{POINT as Pt, RECT},
    UI::{Shell as Sys, WindowsAndMessaging::*},
};
const ERR: &str = "boxPositionFailed";
type Keys = BTreeSet<String>;
type Point = (i32, i32);
type Locations = BTreeMap<String, Point>;
type Gesture = (String, &'static str, i32, i32);
thread_local! { static EVENTS:RefCell<Vec<Gesture>>=const{RefCell::new(Vec::new())}; }
pub fn notify(key: String, action: &'static str, x: i32, y: i32) {
    EVENTS.with(|e| e.borrow_mut().push((key, action, x, y)));
}
struct Request {
    keys: Keys,
    reply: mpsc::Sender<Result<()>>,
    quit: bool,
}
struct Requests {
    tx: mpsc::Sender<Request>,
    wake: Weak<Wake>,
}
impl Requests {
    fn send(&self, request: Request) -> std::result::Result<(), mpsc::SendError<Request>> {
        self.tx.send(request)?;
        if let Some(w) = self.wake.upgrade() {
            w.signal();
        }
        Ok(())
    }
}
static TX: OnceLock<Requests> = OnceLock::new();
fn request(keys: Keys, quit: bool) -> Result<()> {
    let (reply, rx) = mpsc::channel();
    let Some(tx) = TX.get() else {
        return if keys.is_empty() { Ok(()) } else { Err(ERR) };
    };
    if tx.send(Request { keys, reply, quit }).is_err() {
        return if quit { Ok(()) } else { Err(ERR) };
    }
    // The child also restores the original view if this process exits while
    // an unresponsive shell extension has the STA blocked in a modal menu.
    let wait = if quit { 3 } else { 12 };
    match rx.recv_timeout(Duration::from_secs(wait)) {
        Ok(result) => result,
        Err(_) if quit => Ok(()),
        Err(_) => Err(ERR),
    }
}
pub fn update(keys: Keys) -> Result<()> {
    request(keys, false)
}
// The main window's Destroyed event runs on the UI thread. Never wait there
// for a worker that might be waiting for a Tauri monitor or HWND query.
pub fn shutdown() {
    if let Some(tx) = TX.get() {
        let _ = tx.send(Request {
            keys: Keys::new(),
            reply: mpsc::channel().0,
            quit: true,
        });
    }
}
pub fn stop() -> Result<()> {
    request(Keys::new(), true)
}
pub fn setup(app: AppHandle) {
    let (tx, rx) = mpsc::channel();
    let wake = Wake::new().map(Arc::new);
    let inbox = Requests {
        tx,
        wake: wake.as_ref().map(Arc::downgrade).unwrap_or_default(),
    };
    if TX.set(inbox).is_err() {
        return;
    }
    std::thread::spawn(move || {
        let recovered = positions::recover().is_ok();
        unsafe {
            if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
                return;
            }
            run(&app, rx, recovered, wake.as_deref());
            CoUninitialize();
        }
    });
}
struct Image(isize);
impl Drop for Image {
    fn drop(&mut self) {
        unsafe {
            DestroyIcon(self.0 as _);
        }
    }
}
struct Entry {
    key: String,
    id: Option<String>,
    pidl: Id,
    point: Point,
}
struct Visible {
    tile: Tile,
    _image: Image,
    entry: Entry,
    where_: Point,
}
struct Layer {
    lease: Option<Lease>,
    tiles: BTreeMap<String, Visible>,
    keys: Keys,
    locations: Locations,
    cell: Point,
}
fn save_layout(layout: &Locations) -> Result<()> {
    let data = serde_json::to_vec(layout).map_err(|_| ERR)?;
    positions::write(&positions::path("loose-layout-v1.json")?, &data)
}
fn screens(app: &AppHandle) -> Vec<Rect> {
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let a = m.work_area();
            (
                a.position.x,
                a.position.y,
                a.size.width as i32,
                a.size.height as i32,
            )
        })
        .collect()
}
fn boxes(app: &AppHandle) -> Vec<Rect> {
    let mut out = vec![];
    for w in app
        .webview_windows()
        .into_values()
        .filter(|w| w.label().starts_with("box-"))
    {
        let mut r = RECT::default();
        if let Ok(h) = w.hwnd() {
            unsafe {
                if IsWindowVisible(h.0) != 0 && GetWindowRect(h.0, &mut r) != 0 {
                    out.push((r.left, r.top, r.right - r.left, r.bottom - r.top))
                }
            }
        }
    }
    out
}
unsafe fn icon(item: &Entry) -> Result<(String, Image)> {
    let mut fi = Sys::SHFILEINFOW::default();
    let flags = Sys::SHGFI_PIDL | Sys::SHGFI_DISPLAYNAME | Sys::SHGFI_ICON | Sys::SHGFI_LARGEICON;
    let ok = Sys::SHGetFileInfoW(
        item.pidl.0.cast(),
        0,
        &mut fi,
        size_of::<Sys::SHFILEINFOW>() as u32,
        flags,
    );
    if ok == 0 || fi.hIcon.is_null() {
        return Err(ERR);
    }
    let n = fi
        .szDisplayName
        .iter()
        .position(|v| *v == 0)
        .unwrap_or(fi.szDisplayName.len());
    Ok((
        String::from_utf16_lossy(&fi.szDisplayName[..n]),
        Image(fi.hIcon as isize),
    ))
}
unsafe fn identify(p: &Id, buf: &mut [u16]) -> Result<String> {
    if SHGetPathFromIDListEx(p.0, buf, GPFIDL_FLAGS(0)).as_bool() {
        let n = buf.iter().position(|v| *v == 0).ok_or(ERR)?;
        Ok(positions::hash(Path::new(&String::from_utf16_lossy(
            &buf[..n],
        ))))
    } else {
        let raw = Shell::SHGetNameFromIDList(p.0, Shell::SIGDN_DESKTOPABSOLUTEPARSING)
            .map_err(|_| ERR)?;
        let s = raw.to_string();
        CoTaskMemFree(Some(raw.0.cast()));
        Ok(positions::hash(Path::new(&s.map_err(|_| ERR)?)))
    }
}
struct View {
    entries: Vec<Entry>,
    size: Point,
    side: i32,
    matched: bool,
}
unsafe fn read(list: isize, keys: &Keys) -> Result<View> {
    let ids: BTreeMap<_, _> = filesort::desktop::shell_ids()?
        .into_iter()
        .map(|(p, id)| (positions::hash(&p), id))
        .collect();
    let view = positions::desktop().map_err(|_| ERR)?;
    let n = view.ItemCount(SVGIO_ALLVIEW).map_err(|_| ERR)?;
    if !(1..=5000).contains(&n) {
        return Err(ERR);
    }
    let mut origin = RECT::default();
    if GetWindowRect(list as _, &mut origin) == 0 {
        return Err(ERR);
    }
    let mut dim = POINT::default();
    view.GetSpacing(&mut dim).map_err(|_| ERR)?;
    let mut size = 0;
    let _ = view.GetViewModeAndIconSize(&mut Shell::FOLDERVIEWMODE::default(), &mut size);
    let size = size.clamp(24, 256);
    let (w, h) = (
        dim.x.max(size + 8).clamp(56, 640),
        dim.y.max(size + 32).clamp(64, 640),
    );
    let mut matched = false;
    let mut entries = vec![];
    // One scratch buffer per Shell scan. On failure identify() only uses
    // the parsing name, never the previous entry's buffer contents.
    let mut path = vec![0u16; 32768];
    for i in 0..n {
        let pidl = Id(view.Item(i).map_err(|_| ERR)?);
        if pidl.0.is_null() {
            return Err(ERR);
        }
        let key = identify(&pidl, &mut path)?;
        let id = ids.get(&key).cloned().or_else(|| {
            use filesort::desktop::recycle;
            recycle::matches(pidl.0).then(recycle::id)
        });
        if id.as_ref().is_some_and(|k| keys.contains(k)) {
            matched = true;
            continue;
        }
        let pt = view.GetItemPosition(pidl.0).map_err(|_| ERR)?;
        let point = (
            origin
                .left
                .saturating_add(pt.x)
                .saturating_sub((w - size) / 2),
            origin.top.saturating_add(pt.y),
        );
        entries.push(Entry {
            key,
            id,
            pidl,
            point,
        });
    }
    // A sort can expose a partial nonempty list. Returning an empty match here
    // would surrender the layer with the original shortcuts still in the boxes.
    if !matched && ids.values().any(|k| keys.contains(k)) {
        return Err(ERR);
    }
    Ok(View {
        entries,
        size: (w, h),
        side: size,
        matched,
    })
}
impl Layer {
    fn new() -> Self {
        let locations = positions::path("loose-layout-v1.json")
            .ok()
            .and_then(|p| std::fs::read(p).ok())
            .filter(|b| b.len() < 1024 * 1024)
            .and_then(|b| serde_json::from_slice::<Locations>(&b).ok())
            .unwrap_or_default();
        Self {
            lease: None,
            tiles: BTreeMap::new(),
            keys: Keys::new(),
            locations,
            cell: (0, 0),
        }
    }
    fn release(&mut self) {
        self.lease.take();
        self.tiles.clear();
        self.keys.clear();
    }
    fn sync(&mut self, app: &AppHandle, keys: Keys) -> Result<()> {
        if keys.is_empty() {
            self.release();
            return Ok(());
        }
        if self.lease.as_ref().is_some_and(|l| !l.valid()) {
            return Err(ERR);
        }
        let list = desktop_lease::list().ok_or(ERR)?;
        let View {
            entries,
            size,
            side,
            matched,
        } = unsafe { read(list, &keys) }.or_else(|_| {
            // Explorer can be rebuilding the list following a sort or refresh.
            std::thread::sleep(Duration::from_millis(120));
            unsafe { read(list, &keys) }
        })?;
        if !matched {
            self.release();
            return Ok(());
        }
        // No loose icons means no placement queries. Keep validating the
        // Explorer lease and catalog even when every icon is in a box.
        let (monitors, mut taken) = if entries.is_empty() {
            (Vec::new(), Vec::new())
        } else {
            (screens(app), boxes(app))
        };
        let mut next = BTreeMap::new();
        let (w, h) = size;
        // Keep a safety limit on native surfaces. If a screen is full, retain Explorer.
        if entries.len() > 256 || (entries.len() as i64) * w as i64 * h as i64 > 12_000_000 {
            return Err(ERR);
        }
        for e in entries {
            let prior = self.tiles.get(&e.key).map(|v| v.where_);
            let hint = prior
                .or_else(|| self.locations.get(&e.key).copied())
                .unwrap_or(e.point);
            let (x, y) = place(hint, size, &monitors, &taken).ok_or(ERR)?;
            taken.push((x, y, w, h));
            let key = e.key.clone();
            let value = if let Some(mut v) = self.tiles.remove(&key).filter(|_| self.cell == size) {
                if v.where_ != (x, y) {
                    v.tile.move_to(x, y);
                    v.where_ = (x, y)
                }
                v.entry = e;
                v
            } else {
                let (name, image) = unsafe { icon(&e) }?;
                let tile = Tile::new(key.clone(), name, image.0, x, y, w, h, side).ok_or(ERR)?;
                Visible {
                    tile,
                    _image: image,
                    entry: e,
                    where_: (x, y),
                }
            };
            if next.insert(key, value).is_some() {
                return Err(ERR);
            }
        }
        if self.lease.is_none() {
            self.lease = Some(Lease::acquire(list).ok_or(ERR)?);
        }
        self.tiles = next;
        self.keys = keys;
        self.cell = size;
        Ok(())
    }
    fn gesture(&mut self, app: &AppHandle, (key, op, x, y): Gesture) -> Result<()> {
        let Some(v) = self.tiles.get(&key) else {
            return Ok(());
        };
        match op {
            "open" | "menu" => unsafe { shell_action(v, op, x, y)? },
            "drop" => {
                let hit = unsafe { WindowFromPoint(Pt { x, y }) } as isize;
                let dest = if self.tiles.values().any(|v| v.tile.hwnd() == hit) {
                    serde_json::json!("desktop")
                } else {
                    crate::boxes::target_at(app, Pt { x, y })
                };
                let Some(k) = dest.as_str() else {
                    return Ok(());
                };
                if k != "desktop" {
                    if let Some(win) = app.get_webview_window(&format!("box-{k}")) {
                        let ids: Vec<_> = v.entry.id.iter().collect();
                        win.eval(format!("window.boxDrop?.({},1)", serde_json::json!(ids)))
                            .map_err(|_| ERR)?;
                    }
                    return Ok(());
                }
                let (w, h) = self.cell;
                let mut used = boxes(app);
                used.extend(
                    self.tiles
                        .iter()
                        .filter(|(k, _)| *k != &key)
                        .map(|(_, t)| (t.where_.0, t.where_.1, w, h)),
                );
                if let Some((a, b)) = place((x - w / 2, y - h / 2), self.cell, &screens(app), &used)
                {
                    if self.locations.len() >= 5000 {
                        self.locations.retain(|k, _| self.tiles.contains_key(k));
                    }
                    self.locations.insert(key.clone(), (a, b));
                    save_layout(&self.locations)?;
                    if let Some(t) = self.tiles.get_mut(&key) {
                        t.tile.move_to(a, b);
                        t.where_ = (a, b)
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}
unsafe fn shell_action(v: &Visible, op: &str, x: i32, y: i32) -> Result<()> {
    let h = v.tile.hwnd();
    if op == "open" {
        let mut info = Sys::SHELLEXECUTEINFOW {
            cbSize: size_of::<Sys::SHELLEXECUTEINFOW>() as u32,
            hwnd: h as _,
            lpIDList: v.entry.pidl.0.cast(),
            fMask: Sys::SEE_MASK_IDLIST | Sys::SEE_MASK_NOASYNC,
            nShow: SW_SHOWNORMAL,
            ..Default::default()
        };
        return if Sys::ShellExecuteExW(&mut info) != 0 {
            Ok(())
        } else {
            Err(ERR)
        };
    }
    let folder = Shell::SHGetDesktopFolder().map_err(|_| ERR)?;
    let menu: Shell::IContextMenu = folder
        .GetUIObjectOf(HWND(h as _), &[v.entry.pidl.0], None)
        .map_err(|_| ERR)?;
    let popup = CreatePopupMenu();
    if popup.is_null() {
        return Err(ERR);
    }
    let ok = menu
        .QueryContextMenu(
            windows::Win32::UI::WindowsAndMessaging::HMENU(popup),
            0,
            1,
            0x6fff,
            Shell::CMF_NORMAL,
        )
        .is_ok();
    let id = if ok {
        SetForegroundWindow(h as _);
        TrackPopupMenu(
            popup,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            x,
            y,
            0,
            h as _,
            std::ptr::null(),
        )
    } else {
        0
    };
    DestroyMenu(popup);
    if id > 0 {
        let cmd = Shell::CMINVOKECOMMANDINFO {
            cbSize: size_of::<Shell::CMINVOKECOMMANDINFO>() as u32,
            hwnd: HWND(h as _),
            nShow: SW_SHOWNORMAL,
            lpVerb: windows::core::PCSTR((id - 1) as usize as *const _),
            ..Default::default()
        };
        menu.InvokeCommand(&cmd).map_err(|_| ERR)?;
    }
    Ok(())
}
fn report(app: &AppHandle, reason: &str) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.eval(format!(
            "window.desktopLayerNotice?.({})",
            serde_json::json!(reason)
        ));
    }
}
fn run(app: &AppHandle, rx: mpsc::Receiver<Request>, mut recovered: bool, wake: Option<&Wake>) {
    const RECONCILE: Duration = Duration::from_secs(4);
    let mut state = Layer::new();
    let mut last = Instant::now();
    loop {
        let req = if state.lease.is_none() {
            match rx.recv() {
                Ok(r) => Some(r),
                Err(_) => break,
            }
        } else {
            unsafe {
                let mut msg = MSG::default();
                for _ in 0..60 {
                    if PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) == 0 {
                        break;
                    }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            for ev in EVENTS.with(|e| std::mem::take(&mut *e.borrow_mut())) {
                if state.gesture(app, ev).is_err() {
                    report(app, "boxError")
                }
            }
            match rx.try_recv() {
                Ok(r) => Some(r),
                Err(mpsc::TryRecvError::Disconnected) => break,
                _ => None,
            }
        };
        if let Some(Request { keys, reply, quit }) = req {
            if !recovered && !keys.is_empty() {
                recovered = positions::recover().is_ok();
            }
            let result = if !recovered && !keys.is_empty() {
                Err(ERR)
            } else {
                state.sync(app, keys)
            };
            if result.is_err() {
                state.release();
                let _ = positions::enable(false);
            }
            let _ = reply.send(result);
            if quit {
                break;
            }
            last = Instant::now();
        } else {
            if last.elapsed() >= RECONCILE {
                if state.sync(app, state.keys.clone()).is_err() {
                    state.release();
                    let _ = positions::enable(false);
                    report(app, ERR);
                }
                last = Instant::now();
            }
            if state.lease.is_none() {
                continue;
            }
            if let Some(signal) = wake {
                signal.wait(RECONCILE.saturating_sub(last.elapsed()));
            } else {
                // Resource exhaustion: retain the old message pump.
                unsafe {
                    MsgWaitForMultipleObjects(0, std::ptr::null(), 0, 45, QS_ALLINPUT);
                }
            }
        }
    }
    state.release();
}
