use filesort::Result;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

static READY: AtomicBool = AtomicBool::new(false);
static KEEP: AtomicBool = AtomicBool::new(false);
const FAIL: &str = "boxSettingFailed";
fn preference() -> Result<PathBuf> {
    Ok(dirs::data_local_dir()
        .ok_or(FAIL)?
        .join("FileSort")
        .join("keep-running-v1"))
}
pub fn active() -> bool {
    READY.load(Ordering::Acquire) && KEEP.load(Ordering::Acquire)
}
pub fn set_background(enabled: bool) -> Result<()> {
    use std::io::Write;
    if enabled && !READY.load(Ordering::Acquire) {
        return Err(FAIL);
    }
    let p = preference()?;
    let root = p.parent().ok_or(FAIL)?;
    fs::create_dir_all(root).map_err(|_| FAIL)?;
    let mut f = tempfile::NamedTempFile::new_in(root).map_err(|_| FAIL)?;
    f.write_all(if enabled { b"on" } else { b"off" })
        .map_err(|_| FAIL)?;
    f.persist(&p).map_err(|_| FAIL)?;
    KEEP.store(enabled, Ordering::Release);
    Ok(())
}
fn activate(app: &AppHandle, id: &str) {
    if let Some(w) = app.get_webview_window("main") {
        if !matches!(id, "quit" | "new" | "restore") {
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
        let script = match id {
            "open" => "window.refreshFileSortDesktop?.()",
            "new" => "window.createFileSortBox?.()",
            "restore" => "window.restoreFileSortBoxes?.()",
            "prefs" => "window.fileSortPreferences?.()",
            "quit" => "window.quitFileSort?.()",
            _ => return,
        };
        let _ = w.eval(script);
    }
}
struct Entries(Vec<MenuItem<tauri::Wry>>);
const TITLES: [(&str, &str, &str); 5] = [
    ("open", "打开 FileSort", "Open FileSort"),
    ("new", "新建格子", "New box"),
    ("restore", "恢复格子", "Restore boxes"),
    ("prefs", "后台与右键菜单", "Background & context menu"),
    ("quit", "完全退出", "Quit FileSort"),
];
#[tauri::command]
pub fn tray_language(app: AppHandle, zh: bool) -> bool {
    if let Some(entries) = app.try_state::<Entries>() {
        for (item, (_, cn, en)) in entries.0.iter().zip(TITLES) {
            let _ = item.set_text(if zh { cn } else { en });
        }
    }
    crate::integration::refresh_caption(zh);
    active()
}
fn install(app: &tauri::App) -> tauri::Result<()> {
    let menu = Menu::new(app)?;
    let mut items = Vec::new();
    for (id, _, title) in TITLES {
        let item = MenuItem::with_id(app, id, title, true, None::<&str>)?;
        menu.append(&item)?;
        items.push(item);
    }
    let Some(icon) = app.default_window_icon() else {
        return Ok(());
    };
    TrayIconBuilder::with_id("filesort")
        .tooltip("FileSort")
        .icon(icon.clone())
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| activate(app, event.id.as_ref()))
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                activate(tray.app_handle(), "open")
            }
        })
        .build(app)?;
    app.manage(Entries(items));
    READY.store(true, Ordering::Release);
    Ok(())
}
pub fn setup(app: &tauri::App) {
    KEEP.store(
        preference()
            .ok()
            .and_then(|p| fs::read(p).ok())
            .is_some_and(|b| b == b"on"),
        Ordering::Release,
    );
    // Never intercept Close when the notification area icon is unavailable.
    let _ = install(app);
}
