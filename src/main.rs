#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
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
fn main() {
    tauri::Builder::default()
        .manage(Shared::default())
        .invoke_handler(tauri::generate_handler![
            versions::release_info,
            versions::release_task,
            pick,
            preview,
            progress,
            cancel,
            apply,
            history,
            details,
            undo
        ])
        .run(tauri::generate_context!())
        .expect("FileSort could not start / 文件归档启动失败");
}
