//! Apply a single, fixed option only to this app's WebViews, at startup.
//! All controllers sharing one WebView2 environment must use the same arguments.
use filesort::Result;
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::OnceLock,
};

pub const SOFTWARE: &str = "--disable-gpu";
const ERROR: &str = "boxSettingFailed";
#[derive(Clone, Copy)]
struct Launch {
    managed: bool,
    software: bool,
}
static LAUNCH: OnceLock<Launch> = OnceLock::new();

fn path() -> Result<PathBuf> {
    Ok(dirs::data_local_dir()
        .ok_or(ERROR)?
        .join("FileSort")
        .join("software-rendering-v1"))
}
fn read(p: &Path) -> Result<bool> {
    match fs::read(p) {
        Ok(v) if v == b"on" => Ok(true),
        Ok(v) if v == b"off" => Ok(false),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        _ => Err(ERROR),
    }
}
fn save(p: &Path, on: bool) -> Result<()> {
    let dir = p.parent().ok_or(ERROR)?;
    fs::create_dir_all(dir).map_err(|_| ERROR)?;
    let mut f = tempfile::NamedTempFile::new_in(dir).map_err(|_| ERROR)?;
    f.write_all(if on { b"on" } else { b"off" })
        .map_err(|_| ERROR)?;
    f.persist(p).map_err(|_| ERROR)?;
    Ok(())
}
impl Launch {
    fn new(managed: bool, saved: bool) -> Self {
        Self {
            managed,
            software: !managed && saved,
        }
    }
}
pub fn init(configured: bool) {
    let managed = configured || std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_some();
    let saved = path().and_then(|p| read(&p)).unwrap_or(false);
    let _ = LAUNCH.set(Launch::new(managed, saved));
}
pub fn software() -> bool {
    LAUNCH.get().is_some_and(|s| s.software)
}

#[tauri::command]
pub fn graphics_mode(window: tauri::WebviewWindow, on: Option<bool>) -> Result<serde_json::Value> {
    if window.label() != "main" {
        return Err(ERROR);
    }
    let start = LAUNCH.get().ok_or(ERROR)?;
    let p = path()?;
    if let Some(next) = on {
        if start.managed {
            return Err(ERROR);
        }
        save(&p, next)?;
    }
    Ok(serde_json::json!({"saved":read(&p)?,"requested":start.software,"managed":start.managed}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn software_is_explicit_and_deferred() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("settings/render");
        assert!(!read(&p).unwrap());
        let boot = Launch::new(false, read(&p).unwrap());
        save(&p, true).unwrap();
        assert!(!boot.software);
        assert!(Launch::new(false, read(&p).unwrap()).software);
        assert!(!Launch::new(true, read(&p).unwrap()).software);
        save(&p, false).unwrap();
        assert!(!read(&p).unwrap());
    }
    #[test]
    fn invalid_or_unwritable_settings_do_not_select_software() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("file");
        fs::write(&p, "unknown").unwrap();
        assert!(read(&p).is_err());
        assert!(save(&p.join("setting"), true).is_err());
        assert_eq!(fs::read(p).unwrap(), b"unknown");
    }
}
