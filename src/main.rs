#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[cfg(windows)]
mod boxes;
#[cfg(windows)]
mod desktop_lease;
#[cfg(windows)]
mod drag_out;
#[cfg(windows)]
mod drop_target;
#[cfg(windows)]
mod graphics;
#[cfg(windows)]
mod integration;
#[cfg(windows)]
mod layer_wake;
#[cfg(windows)]
mod loose;
#[cfg(windows)]
mod loose_tiles;
mod memory;
#[cfg(windows)]
mod positions;
#[cfg(target_os = "macos")]
mod settings_menu;
#[cfg(windows)]
mod tray;
mod versions;
use filesort::{Batch, Plan, Report, Result};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
#[derive(Default)]
struct State {
    source: Option<PathBuf>,
    target: Option<PathBuf>,
    preview: Option<Arc<Plan>>,
    busy: bool,
    progress: (usize, usize),
    cancel: Arc<AtomicBool>,
}
type Shared = Arc<Mutex<State>>;
fn store() -> Result<PathBuf> {
    Ok(dirs::data_local_dir()
        .ok_or("write")?
        .join("FileSort")
        .join("history-v1"))
}
fn lock(s: &Shared) -> Result<std::sync::MutexGuard<'_, State>> {
    s.lock().map_err(|_| "failed")
}
async fn job<T: Send + 'static>(
    s: &Shared,
    op: impl FnOnce(Shared, Arc<AtomicBool>) -> Result<T> + Send + 'static,
) -> Result<T> {
    let cancel = {
        let mut st = lock(s)?;
        if st.busy {
            return Err("busy");
        }
        st.busy = true;
        st.progress = (0, 0);
        st.cancel.store(false, Ordering::Relaxed);
        st.cancel.clone()
    };
    let c = s.clone();
    let result = tauri::async_runtime::spawn_blocking(move || op(c, cancel)).await;
    lock(s)?.busy = false;
    result.map_err(|_| "failed")?
}
fn track(s: &Shared) -> impl Fn(usize, usize) + '_ {
    move |i, n| {
        if let Ok(mut st) = s.lock() {
            st.progress = (i, n)
        }
    }
}
#[tauri::command]
fn progress(s: tauri::State<'_, Shared>) -> Result<(usize, usize)> {
    Ok(lock(&s)?.progress)
}
#[tauri::command]
fn cancel(s: tauri::State<'_, Shared>) -> Result<()> {
    lock(&s)?.cancel.store(true, Ordering::Relaxed);
    Ok(())
}
#[tauri::command]
async fn pick(input: bool, s: tauri::State<'_, Shared>) -> Result<Option<PathBuf>> {
    job(&s, move |c, _| {
        let Some(p) = rfd::FileDialog::new().pick_folder() else {
            return Ok(None);
        };
        let p = filesort::root(&p)?;
        let mut st = lock(&c)?;
        st.preview = None;
        if input {
            st.source = Some(p.clone())
        } else {
            st.target = Some(p.clone())
        }
        Ok(Some(p))
    })
    .await
}
#[tauri::command]
async fn preview(rule: String, recursive: bool, s: tauri::State<'_, Shared>) -> Result<Plan> {
    job(&s, move |c, stop| {
        let (a, b) = {
            let mut st = lock(&c)?;
            st.preview = None;
            (
                st.source.clone().ok_or("choose")?,
                st.target.clone().ok_or("choose")?,
            )
        };
        let p = filesort::scan(&a, &b, recursive, &rule, &stop, track(&c))?;
        lock(&c)?.preview = Some(Arc::new(p.clone()));
        Ok(p)
    })
    .await
}
#[tauri::command]
async fn apply(ids: Vec<usize>, s: tauri::State<'_, Shared>) -> Result<Report> {
    job(&s, move |c, stop| {
        let p = lock(&c)?.preview.take().ok_or("invalid")?;
        let output = filesort::apply(&store()?, &p, &ids, &stop, track(&c));
        output
    })
    .await
}
#[tauri::command]
async fn undo(id: String, s: tauri::State<'_, Shared>) -> Result<Report> {
    job(&s, move |c, stop| {
        lock(&c)?.preview = None;
        let output = filesort::undo(&store()?, &id, &stop, track(&c));
        output
    })
    .await
}
#[tauri::command]
async fn history() -> Result<Vec<Batch>> {
    tauri::async_runtime::spawn_blocking(|| filesort::history(&store()?))
        .await
        .map_err(|_| "failed")?
}
#[tauri::command]
async fn details(id: String) -> Result<Plan> {
    tauri::async_runtime::spawn_blocking(move || filesort::preview_undo(&store()?, &id))
        .await
        .map_err(|_| "failed")?
}
#[tauri::command]
async fn desktop_list() -> Result<filesort::desktop::Catalog> {
    tauri::async_runtime::spawn_blocking(filesort::desktop::inventory)
        .await
        .map_err(|_| "failed")?
}
#[tauri::command]
async fn desktop_open(id: String, stamp: String, reveal: bool) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || filesort::desktop::open(&id, &stamp, reveal))
        .await
        .map_err(|_| "failed")?
}
#[cfg(windows)]
#[tauri::command]
async fn desktop_context(window: tauri::WebviewWindow, id: String, stamp: String) -> Result<()> {
    if !window.label().starts_with("box-") {
        return Err("deskContext");
    }
    let owner = window.hwnd().map_err(|_| "deskContext")?.0 as isize;
    tauri::async_runtime::spawn_blocking(move || filesort::desktop::context(&id, &stamp, owner))
        .await
        .map_err(|_| "failed")?
}
#[tauri::command]
async fn desktop_layout(data: Option<String>) -> Result<Option<String>> {
    tauri::async_runtime::spawn_blocking(move || {
        use std::io::{Read, Write};
        let picker = rfd::FileDialog::new().add_filter("JSON", &["json"]);
        const LIMIT: u64 = 2 * 1024 * 1024;
        if let Some(data) = data {
            if data.len() > LIMIT as usize {
                return Err("deskInvalid");
            }
            let Some(path) = picker.set_file_name("FileSort-Desktop.json").save_file() else {
                return Ok(None);
            };
            if !path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("json"))
            {
                return Err("deskInvalid");
            }
            let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or("write")?)
                .map_err(|_| "write")?;
            tmp.write_all(data.as_bytes()).map_err(|_| "write")?;
            tmp.persist_noclobber(&path).map_err(|e| {
                if e.error.kind() == std::io::ErrorKind::AlreadyExists {
                    "collision"
                } else {
                    "write"
                }
            })?;
            Ok(Some(String::new()))
        } else {
            let Some(path) = picker.pick_file() else {
                return Ok(None);
            };
            if !path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("json"))
                || !path.is_file()
            {
                return Err("deskInvalid");
            }
            let mut data = String::new();
            std::fs::File::open(path)
                .map_err(|_| "read")?
                .take(LIMIT + 1)
                .read_to_string(&mut data)
                .map_err(|_| "deskInvalid")?;
            if data.len() > LIMIT as usize {
                return Err("deskInvalid");
            }
            Ok(Some(data))
        }
    })
    .await
    .map_err(|_| "failed")?
}
fn main() {
    #[cfg(windows)]
    if desktop_lease::guard_mode() {
        return;
    }
    #[cfg(windows)]
    let Some(instance) = integration::Instance::first() else {
        return;
    };
    #[allow(unused_mut)]
    let mut context = tauri::generate_context!();
    #[cfg(windows)]
    {
        let main = &mut context.config_mut().app.windows[0];
        graphics::init(main.additional_browser_args.is_some());
        if graphics::software() {
            main.additional_browser_args = Some(graphics::SOFTWARE.into());
        }
    }
    #[cfg(windows)]
    if integration::mode() != "normal" {
        context.config_mut().app.windows[0].visible = false;
    }
    tauri::Builder::default()
        .setup(move |_app| {
            #[cfg(target_os = "macos")]
            settings_menu::install(_app)?;
            #[cfg(windows)]
            {
                instance.listen(_app.handle().clone());
                positions::setup(_app.handle().clone());
                tray::setup(_app);
            }
            Ok(())
        })
        .manage(Shared::default())
        .on_window_event(|window, event| {
            #[cfg(target_os = "macos")]
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                use tauri::Manager;
                if let Some(pref) = window.get_webview_window("settings") {
                    let _ = pref.destroy();
                }
            }
            #[cfg(windows)]
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    if tray::active() && window.hide().is_ok() {
                        api.prevent_close();
                        return;
                    }
                }
            }
            #[cfg(windows)]
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                loose::shutdown();
                use tauri::Manager;
                for w in window
                    .webview_windows()
                    .into_values()
                    .filter(|w| w.label().starts_with("box-"))
                {
                    let _ = w.destroy();
                }
            }
            #[cfg(not(windows))]
            let _ = (window, event);
        })
        .invoke_handler(tauri::generate_handler![
            #[cfg(target_os = "macos")]
            settings_menu::settings_language,
            #[cfg(target_os = "macos")]
            settings_menu::dismiss_settings,
            memory::webview_memory,
            versions::release_info,
            versions::release_task,
            #[cfg(windows)]
            boxes::box_action,
            #[cfg(windows)]
            drag_out::box_drag_watch,
            #[cfg(windows)]
            integration::box_mode,
            #[cfg(windows)]
            integration::box_settings,
            #[cfg(windows)]
            graphics::graphics_mode,
            #[cfg(windows)]
            tray::tray_language,
            #[cfg(windows)]
            positions::box_collect,
            #[cfg(windows)]
            boxes::box_icons,
            #[cfg(windows)]
            box_browse,
            #[cfg(windows)]
            box_forget,
            desktop_list,
            desktop_layout,
            desktop_open,
            #[cfg(windows)]
            desktop_context,
            pick,
            preview,
            progress,
            cancel,
            apply,
            history,
            details,
            undo
        ])
        .run(context)
        .expect("FileSort could not start / 文件归档启动失败");
}

#[cfg(windows)]
#[tauri::command]
async fn box_browse() -> Result<Vec<String>> {
    tauri::async_runtime::spawn_blocking(|| {
        let Some(paths) = rfd::FileDialog::new().pick_files() else {
            return Ok(vec![]);
        };
        filesort::desktop::references::add(&paths)
    })
    .await
    .map_err(|_| "failed")?
}

#[cfg(windows)]
#[tauri::command]
fn box_forget(window: tauri::WebviewWindow, ids: Vec<String>) -> Result<()> {
    if window.label() != "main" {
        return Err("write");
    }
    filesort::desktop::references::forget(ids)
}
