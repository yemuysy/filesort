// User-selected, current-user-only integrations. No arbitrary paths or command text from the UI.
use filesort::Result;
use serde_json::{json, Value};
use std::ptr::{null, null_mut};
use tauri::{Manager, WebviewWindow};
use windows_sys::Win32::{
    Foundation::*,
    System::{Registry::*, Threading::*},
};
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVAL: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const MENU: &str = r"Software\Classes\DesktopBackground\shell\FileSort.NewBox";
const CMD: &str = r"Software\Classes\DesktopBackground\shell\FileSort.NewBox\command";
const NAME: &str = "FileSort Desktop";
const ERR: &str = "boxSettingFailed";
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn read(key: &str, name: &str, binary: bool) -> Result<Option<Vec<u16>>> {
    let mut data = vec![0u16; 2048];
    let mut size = (data.len() * 2) as u32;
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            if binary {
                RRF_RT_REG_BINARY
            } else {
                RRF_RT_REG_SZ
            },
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut size,
        )
    };
    match code {
        ERROR_SUCCESS => {
            data.truncate(size as usize / 2);
            Ok(Some(data))
        }
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
        _ => Err(ERR),
    }
}
fn set(key: &str, name: &str, value: Option<&str>) -> Result<()> {
    let code = unsafe {
        if let Some(v) = value {
            let data = wide(v);
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                wide(key).as_ptr(),
                wide(name).as_ptr(),
                REG_SZ,
                data.as_ptr().cast(),
                (2 * data.len()) as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr())
        }
    };
    if code == ERROR_SUCCESS || (value.is_none() && code == ERROR_FILE_NOT_FOUND) {
        Ok(())
    } else {
        Err(ERR)
    }
}
fn ours(k: &str, n: &str, v: &str) -> Result<bool> {
    match read(k, n, false)? {
        None => Ok(false),
        Some(value) if value == wide(v) => Ok(true),
        _ => Err("boxSettingConflict"),
    }
}
fn commands() -> Result<(String, String)> {
    let exe = std::env::current_exe().map_err(|_| ERR)?;
    let path = exe.to_str().ok_or(ERR)?;
    Ok((
        format!(r#""{path}" --restore-boxes"#),
        format!(r#""{path}" --new-box"#),
    ))
}
fn icon_path() -> Result<String> {
    let path = std::env::current_exe().map_err(|_| ERR)?;
    Ok(format!(r#""{}",0"#, path.to_str().ok_or(ERR)?))
}
pub fn refresh_caption(zh: bool) {
    if let Ok((_, command)) = commands() {
        if ours(CMD, "", &command) == Ok(true) {
            let _ = settings("menu", true, zh);
        }
    }
}
fn disabled() -> Result<bool> {
    Ok(read(APPROVAL, NAME, true)?
        .is_some_and(|buf| !matches!(buf.first().map(|v| v & 255), Some(2 | 6))))
}
fn settings(action: &str, on: bool, zh: bool) -> Result<Value> {
    let (login, new) = commands()?;
    match action {
        "collect" => crate::positions::enable(on)?,
        "login" => {
            let active = ours(RUN, NAME, &login)?;
            if on && (disabled()? || wide(&login).len() > 260) {
                return Err(if disabled()? { "boxSystemOff" } else { ERR });
            }
            if on != active {
                set(RUN, NAME, on.then_some(login.as_str()))?
            }
        }
        "menu" => {
            let active = ours(CMD, "", &new)?;
            let caption = if zh {
                "FileSort · 新建格子"
            } else {
                "FileSort · New box"
            };
            if on {
                if !active && read(MENU, "", false)?.is_some() {
                    return Err("boxSettingConflict");
                }
                set(CMD, "", Some(&new))?;
                if let Err(e) = set(MENU, "", Some(caption)) {
                    if !active {
                        let _ = set(CMD, "", None);
                    }
                    return Err(e);
                }
                set(MENU, "Icon", Some(&icon_path()?))?;
            } else if active {
                set(MENU, "Icon", None)?;
                set(CMD, "", None)?;
                set(MENU, "", None)?;
                // RegDeleteKeyW only removes keys without subkeys. Never delete a subtree.
                for key in [CMD, MENU] {
                    unsafe {
                        RegDeleteKeyW(HKEY_CURRENT_USER, wide(key).as_ptr());
                    }
                }
            }
        }
        "background" => crate::tray::set_background(on)?,
        "read" => {}
        _ => return Err(ERR),
    }
    let l = ours(RUN, NAME, &login);
    let m = ours(CMD, "", &new);
    Ok(
        json!({"collect":crate::positions::enabled(),"background":crate::tray::active(),"login":l==Ok(true),"menu":m==Ok(true),"disabled":disabled().unwrap_or(true),"loginConflict":l.is_err(),"menuConflict":m.is_err()}),
    )
}
#[tauri::command]
pub fn box_settings(window: WebviewWindow, action: String, on: bool, zh: bool) -> Result<Value> {
    if window.label() != "main" {
        return Err(ERR);
    }
    settings(&action, on, zh)
}

pub fn mode() -> &'static str {
    match std::env::args_os()
        .nth(1)
        .and_then(|s| s.into_string().ok())
        .as_deref()
    {
        Some("--new-box") => "new",
        Some("--restore-boxes") => "restore",
        _ => "normal",
    }
}
#[tauri::command]
pub fn box_mode() -> &'static str {
    mode()
}

pub struct Instance([usize; 2]);
impl Instance {
    pub fn first() -> Option<Self> {
        if mode() == "restore" {
            let state = settings("read", false, false).ok()?;
            if state["login"] != true || state["disabled"] != false {
                return None;
            }
        }
        unsafe {
            let create = |name: &str| CreateEventW(null(), 0, 0, wide(name).as_ptr());
            SetLastError(0);
            let open = create(r"Local\FileSort.040.Show");
            let exists = GetLastError() == ERROR_ALREADY_EXISTS;
            let new = create(r"Local\FileSort.040.NewBox");
            if exists {
                if mode() != "restore" {
                    SetEvent(if mode() == "new" { new } else { open });
                }
                CloseHandle(new);
                CloseHandle(open);
                return None;
            }
            Some(Self([open as usize, new as usize]))
        }
    }
    pub fn listen(&self, app: tauri::AppHandle) {
        let events = self.0;
        std::thread::spawn(move || unsafe {
            let handles = events.map(|n| n as HANDLE);
            loop {
                let i = WaitForMultipleObjects(2, handles.as_ptr(), 0, INFINITE);
                if i > 1 {
                    break;
                }
                let Some(main) = app.get_webview_window("main") else {
                    break;
                };
                if i == 0 {
                    let _ = main.show();
                    let _ = main.unminimize();
                    let _ = main.set_focus();
                    let _ = main.eval("window.refreshFileSortDesktop?.()");
                }
                if i == 1 {
                    let _=main.eval("window.createFileSortBox ? window.createFileSortBox() : window.pendingFileSortBox=true");
                }
            }
        });
    }
}
