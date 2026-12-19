// Optional Windows preview. Shell items are referenced by inventory ID only.
use filesort::{desktop, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::HashMap, mem::size_of, os::windows::ffi::OsStrExt, ptr::null_mut};
use tauri::{
    DragDropEvent, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};
use windows_sys::Win32::{
    Foundation::POINT,
    Graphics::Gdi::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};

const ERR: &str = "boxError";
const MAX: usize = 12;

#[derive(Debug, Deserialize, Serialize, Clone, Copy)]
pub struct Rect {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
}
fn geometry(win: &WebviewWindow) -> Result<Rect> {
    let p = win.outer_position().map_err(|_| ERR)?;
    let s = win.outer_size().map_err(|_| ERR)?;
    Ok(Rect {
        x: p.x,
        y: p.y,
        w: s.width,
        h: s.height,
    })
}
// Resolve the actual window at release. Geometry alone can hit a box
// behind another app. Only Explorer's desktop counts as a return target.
pub(crate) fn target_at(app: &tauri::AppHandle, point: POINT) -> Value {
    unsafe {
        let hit = WindowFromPoint(point);
        if hit.is_null() {
            return Value::Null;
        }
        let root = GetAncestor(hit, GA_ROOT);
        if root.is_null() {
            return Value::Null;
        }
        for w in app.webview_windows().into_values() {
            if let Some(key) = w.label().strip_prefix("box-") {
                if w.hwnd().ok().is_some_and(|h| h.0 == root) {
                    return json!(key);
                }
            }
        }
        let shell = GetShellWindow();
        let mut shell_pid = 0;
        let mut target_pid = 0;
        GetWindowThreadProcessId(shell, &mut shell_pid);
        GetWindowThreadProcessId(root, &mut target_pid);
        if shell_pid == 0 || target_pid != shell_pid {
            return Value::Null;
        }
        let class = |h| {
            let mut buf = [0u16; 128];
            let n = GetClassNameW(h, buf.as_mut_ptr(), 128);
            String::from_utf16_lossy(&buf[..n as usize])
        };
        if matches!(class(root).as_str(), "Progman" | "WorkerW")
            && matches!(
                class(hit).as_str(),
                "SysListView32" | "SHELLDLL_DefView" | "WorkerW" | "Progman"
            )
        {
            return json!("desktop");
        }
    }
    Value::Null
}

fn valid(key: &str) -> bool {
    key.strip_prefix("custom")
        .is_some_and(|v| !v.is_empty() && v.len() <= 18 && v.bytes().all(|b| b.is_ascii_digit()))
}
fn fit(r: Rect, area: Rect, scale: f64) -> Rect {
    let w = r.w.clamp(((240.0 * scale) as u32).min(area.w), area.w);
    let h = r.h.clamp(((128.0 * scale) as u32).min(area.h), area.h);
    Rect {
        x: r.x
            .clamp(area.x, area.x.saturating_add((area.w - w) as i32)),
        y: r.y
            .clamp(area.y, area.y.saturating_add((area.h - h) as i32)),
        w,
        h,
    }
}
fn place(win: &WebviewWindow, saved: Option<Rect>, index: usize) -> Result<Rect> {
    let monitors = win.available_monitors().map_err(|_| ERR)?;
    let screen = saved
        .and_then(|r| {
            monitors
                .iter()
                .find(|m| {
                    let a = m.work_area();
                    r.x as i64 - (a.position.x as i64) < a.size.width as i64
                        && r.x >= a.position.x
                        && r.y as i64 - (a.position.y as i64) < a.size.height as i64
                        && r.y >= a.position.y
                })
                .cloned()
        })
        .or_else(|| win.current_monitor().ok().flatten())
        .or_else(|| monitors.first().cloned())
        .ok_or(ERR)?;
    let a = screen.work_area();
    let scale = screen.scale_factor();
    let area = Rect {
        x: a.position.x,
        y: a.position.y,
        w: a.size.width,
        h: a.size.height,
    };
    let gap = (12. * scale) as u32;
    let w = ((area.w.saturating_sub(gap * 3)) / 2).min((490. * scale) as u32);
    let h = ((area.h.saturating_sub(gap * 4)) / 3).min((275. * scale) as u32);
    let slot = index as u32;
    let dx = gap + ((slot / 3) % 2) * (w + gap) + slot / 6 * gap * 2;
    let dy = gap + (slot % 3) * (h + gap) + slot / 6 * gap * 2;
    Ok(fit(
        saved.unwrap_or(Rect {
            x: area.x + dx as i32,
            y: area.y + dy as i32,
            w,
            h,
        }),
        area,
        scale,
    ))
}
fn apply(win: &WebviewWindow, r: Rect) -> Result<()> {
    win.set_position(PhysicalPosition::new(r.x, r.y))
        .map_err(|_| ERR)?;
    win.set_size(PhysicalSize::new(r.w, r.h)).map_err(|_| ERR)
}
fn watch(win: &WebviewWindow) {
    let app = win.app_handle().clone();
    let label = win.label().to_owned();
    win.on_window_event(move |event| {
        let Some(w) = app.get_webview_window(&label) else {
            return;
        };
        match event {
            WindowEvent::Moved(_)
            | WindowEvent::Resized(_)
            | WindowEvent::ScaleFactorChanged { .. } => {
                let _ = w.eval("window.rememberBox?.()");
            }
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                let _ = w.eval("window.leaveBox?.()");
            }
            WindowEvent::DragDrop(DragDropEvent::Enter { .. }) => {
                let _ = w.eval("window.dragHint?.(true)");
            }
            WindowEvent::DragDrop(DragDropEvent::Leave) => {
                let _ = w.eval("window.dragHint?.(false)");
            }
            WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => {
                crate::drop_target::accept(w, paths.clone())
            }
            _ => {}
        }
    });
}
#[tauri::command]
pub async fn box_action(
    window: WebviewWindow,
    action: String,
    key: Option<String>,
    saved: Option<Rect>,
) -> Result<Value> {
    let app = window.app_handle();
    let main = app.get_webview_window("main").ok_or(ERR)?;
    let child = window.label().strip_prefix("box-").filter(|k| valid(k));
    let all = || {
        app.webview_windows()
            .into_values()
            .filter(|w| w.label().starts_with("box-"))
            .collect::<Vec<_>>()
    };
    if let Some(id) = child {
        match action.as_str() {
            "id" => return Ok(json!(id)),
            "drag" => window.start_dragging().map_err(|_| ERR)?,
            "bounds" => {
                if window.is_minimized().unwrap_or(true) {
                    return Err(ERR);
                }
                return Ok(json!(geometry(&window)?));
            }
            "target" => {
                let mut point = POINT::default();
                if unsafe { GetCursorPos(&mut point) } == 0 {
                    return Err(ERR);
                }
                return Ok(target_at(app, point));
            }
            "main" => {
                main.show().map_err(|_| ERR)?;
                main.unminimize().map_err(|_| ERR)?;
                main.set_focus().map_err(|_| ERR)?;
            }
            _ => return Err(ERR),
        }
        return Ok(Value::Null);
    }
    if window.label() != "main" {
        return Err(ERR);
    }
    match action.as_str() {
        "cursor" => {
            let mut pt = POINT::default();
            if unsafe { GetCursorPos(&mut pt) } == 0 {
                return Err(ERR);
            }
            let scale = main
                .monitor_from_point(pt.x as f64, pt.y as f64)
                .ok()
                .flatten()
                .map(|m| m.scale_factor())
                .unwrap_or(1.);
            let r = Rect {
                x: pt.x,
                y: pt.y,
                w: (420. * scale) as u32,
                h: (240. * scale) as u32,
            };
            return Ok(json!(place(&main, Some(r), 0)?));
        }
        "reveal" => {
            main.show().map_err(|_| ERR)?;
            main.unminimize().map_err(|_| ERR)?;
            main.set_focus().map_err(|_| ERR)?;
        }
        "show" => {
            let k = key.filter(|k| valid(k)).ok_or(ERR)?;
            let label = format!("box-{k}");
            if let Some(w) = app.get_webview_window(&label) {
                w.unminimize().map_err(|_| ERR)?;
                w.show().map_err(|_| ERR)?;
            } else {
                let n = all().len();
                if n >= MAX {
                    return Err("boxLimit");
                }
                let rect = place(&main, saved, n)?;
                let builder =
                    WebviewWindowBuilder::new(app, label, WebviewUrl::App("box.html".into()))
                        .title("FileSort")
                        .drag_and_drop(false)
                        .visible(false)
                        .focused(false)
                        .shadow(false)
                        .transparent(true)
                        .background_color(tauri::webview::Color(0, 0, 0, 0))
                        .decorations(false)
                        .skip_taskbar(true)
                        .always_on_bottom(true)
                        .resizable(true)
                        .maximizable(false)
                        .minimizable(false)
                        .min_inner_size(240., 128.);
                let builder = if crate::graphics::software() {
                    builder.additional_browser_args(crate::graphics::SOFTWARE)
                } else {
                    builder
                };
                let w = builder.build().map_err(|_| ERR)?;
                if let Err(e) = apply(&w, rect) {
                    let _ = w.destroy();
                    return Err(e);
                }
                attach(&w)?;
                watch(&w);
                w.show().map_err(|_| ERR)?;
            }
        }
        "stop" => {
            let k = key.filter(|k| valid(k)).ok_or(ERR)?;
            if let Some(w) = app.get_webview_window(&format!("box-{k}")) {
                w.destroy().map_err(|_| ERR)?
            }
            if !all().iter().any(|w| w.label() != format!("box-{k}"))
                && !crate::tray::active()
                && !main.is_visible().unwrap_or(true)
            {
                main.show().map_err(|_| ERR)?
            }
        }
        "hide" if !all().is_empty() => main.hide().map_err(|_| ERR)?,
        "arrange" => {
            let mut boxes = all();
            boxes.sort_by_key(|w| w.label().to_owned());
            for (n, w) in boxes.iter().enumerate() {
                apply(w, place(&main, None, n)?)?;
                w.unminimize().map_err(|_| ERR)?;
            }
        }
        "quit" => {
            crate::positions::restore()?;
            for w in all() {
                w.destroy().map_err(|_| ERR)?
            }
            main.destroy().map_err(|_| ERR)?;
        }
        _ => return Err(ERR),
    }
    Ok(Value::Null)
}

fn icon(item: &desktop::Entry) -> Option<Vec<u8>> {
    let mut info = ICONINFO::default();
    // Copy the shell's color bitmap. Release all GDI objects, even on failure.
    let (mut pixels, w, h) = unsafe {
        let file = if item.kind == "recycleBin" {
            desktop::recycle::icon()?
        } else {
            let mut file = SHFILEINFOW::default();
            let path: Vec<u16> = item.path.as_os_str().encode_wide().chain(Some(0)).collect();
            if SHGetFileInfoW(
                path.as_ptr(),
                0,
                &mut file,
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            ) == 0
            {
                return None;
            }
            file
        };
        let ok = GetIconInfo(file.hIcon, &mut info);
        DestroyIcon(file.hIcon);
        if ok == 0 {
            return None;
        }
        let bitmap = info.hbmColor;
        let mut bm = BITMAP::default();
        let mut data = None;
        if !bitmap.is_null()
            && GetObjectW(
                bitmap,
                size_of::<BITMAP>() as i32,
                (&mut bm as *mut BITMAP).cast(),
            ) != 0
            && (1..=256).contains(&bm.bmWidth)
            && (1..=256).contains(&bm.bmHeight)
        {
            let (w, h) = (bm.bmWidth, bm.bmHeight);
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = w;
            bi.bmiHeader.biHeight = -h;
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            let mut pixels = vec![0u8; (w * h * 4) as usize];
            let dc = CreateCompatibleDC(null_mut());
            if !dc.is_null() {
                if GetDIBits(
                    dc,
                    bitmap,
                    0,
                    h as u32,
                    pixels.as_mut_ptr().cast(),
                    &mut bi,
                    DIB_RGB_COLORS,
                ) == h
                {
                    data = Some((pixels, w as u32, h as u32))
                }
                DeleteDC(dc);
            }
        }
        for obj in [info.hbmMask, bitmap] {
            if !obj.is_null() {
                DeleteObject(obj);
            }
        }
        data?
    };
    if pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
        return None;
    }
    for p in pixels.as_chunks_mut::<4>().0 {
        p.swap(0, 2)
    }
    let mut data = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut data, w, h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .ok()?
            .write_image_data(&pixels)
            .ok()?;
    }
    Some(data)
}
#[tauri::command]
pub async fn box_icons(
    window: WebviewWindow,
    ids: Vec<String>,
    stamps: Vec<String>,
) -> Result<Vec<(String, Vec<u8>)>> {
    if !window.label().starts_with("box-") || ids.len() > 64 || ids.len() != stamps.len() {
        return Err(ERR);
    }
    let wanted: HashMap<_, _> = ids.into_iter().zip(stamps).collect();
    tauri::async_runtime::spawn_blocking(move || desktop::icons(wanted, icon))
        .await
        .map_err(|_| ERR)?
}

use filesort::snap::{offset, Edges};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    UI::{
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::{GetKeyState, VK_SHIFT},
    },
};
thread_local! {static BOXES:std::cell::RefCell<Vec<HWND>>=const{std::cell::RefCell::new(Vec::new())};}
fn edges(r: RECT) -> Edges {
    Edges(r.left, r.top, r.right, r.bottom)
}
// This subclass is attached only to our own box windows, on their UI thread.
unsafe extern "system" fn align_box(
    hwnd: HWND,
    msg: u32,
    wp: usize,
    lp: isize,
    id: usize,
    _: usize,
) -> isize {
    if msg == WM_DESTROY {
        crate::drop_target::remove(hwnd as usize);
    }
    if msg == WM_NCDESTROY {
        BOXES.with(|list| list.borrow_mut().retain(|&h| h != hwnd));
        RemoveWindowSubclass(hwnd, Some(align_box), id);
    }
    if msg == WM_MOVING && lp != 0 && GetKeyState(VK_SHIFT as i32) >= 0 {
        let rect = &mut *(lp as *mut RECT);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(MonitorFromRect(rect, MONITOR_DEFAULTTONEAREST), &mut info) != 0 {
            let peers = BOXES.with(|list| list.borrow().clone());
            let others: Vec<_> = peers
                .into_iter()
                .filter_map(|p| {
                    let mut r = RECT::default();
                    (p != hwnd
                        && IsWindowVisible(p) != 0
                        && IsIconic(p) == 0
                        && GetWindowRect(p, &mut r) != 0)
                        .then(|| edges(r))
                })
                .collect();
            let (dx, dy) = offset(
                edges(*rect),
                edges(info.rcWork),
                &others,
                GetDpiForWindow(hwnd),
            );
            rect.left += dx;
            rect.right += dx;
            rect.top += dy;
            rect.bottom += dy;
            return 1;
        }
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}
fn attach(w: &WebviewWindow) -> Result<()> {
    let handle = w.hwnd().map_err(|_| ERR)?.0 as usize;
    let (tx, rx) = std::sync::mpsc::channel();
    let window = w.clone();
    w.run_on_main_thread(move || unsafe {
        let h = handle as HWND;
        let ok = SetWindowSubclass(h, Some(align_box), 1, 0) != 0
            && crate::drop_target::install(handle, window);
        if ok {
            BOXES.with(|l| l.borrow_mut().push(h))
        }
        let _ = tx.send(ok);
    })
    .map_err(|_| ERR)?;
    if rx.recv_timeout(std::time::Duration::from_secs(3)) != Ok(true) {
        let _ = w.destroy();
        return Err(ERR);
    }
    Ok(())
}
