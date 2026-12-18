// Accept only references. Never return a move effect to Explorer.
use std::{cell::Cell, os::windows::ffi::OsStringExt, path::PathBuf};
use tauri::WebviewWindow;
use windows::{
    core::implement,
    Win32::{
        Foundation::{HWND, POINTL},
        System::{
            Com::{CoTaskMemFree, IDataObject, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL},
            Ole::{
                IDropTarget, IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
                CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE,
            },
            SystemServices::MODIFIERKEYS_FLAGS,
        },
        UI::Shell::{
            DragQueryFileW, IShellItemArray, SHCreateShellItemArrayFromDataObject, HDROP,
            SIGDN_FILESYSPATH,
        },
    },
};
use windows_core::{Ref, Result};

fn read_paths(data: &IDataObject) -> Vec<PathBuf> {
    unsafe {
        let format = FORMATETC {
            cfFormat: CF_HDROP.0,
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
            ..Default::default()
        };
        if let Ok(mut medium) = data.GetData(&format) {
            let drop = HDROP(medium.u.hGlobal.0);
            let count = DragQueryFileW(drop, u32::MAX, None);
            let mut paths = vec![];
            if count <= 5000 {
                for n in 0..count {
                    let length = DragQueryFileW(drop, n, None);
                    if length == 0 || length > 32767 {
                        paths.clear();
                        break;
                    }
                    let mut buffer = vec![0; length as usize + 1];
                    if DragQueryFileW(drop, n, Some(&mut buffer)) != length {
                        paths.clear();
                        break;
                    }
                    paths.push(std::ffi::OsString::from_wide(&buffer[..length as usize]).into());
                }
            }
            ReleaseStgMedium(&mut medium);
            if !paths.is_empty() {
                return paths;
            }
        }
        let Ok(array): Result<IShellItemArray> = SHCreateShellItemArrayFromDataObject(data) else {
            return vec![];
        };
        let count = array.GetCount().unwrap_or(0);
        if count > 5000 {
            return vec![];
        }
        let mut paths = vec![];
        for n in 0..count {
            let Ok(ptr) = array
                .GetItemAt(n)
                .and_then(|i| i.GetDisplayName(SIGDN_FILESYSPATH))
            else {
                return vec![];
            };
            let path = PathBuf::from(std::ffi::OsString::from_wide(ptr.as_wide()));
            CoTaskMemFree(Some(ptr.0.cast()));
            paths.push(path);
        }
        paths
    }
}
pub fn accept(w: WebviewWindow, paths: Vec<PathBuf>) {
    tauri::async_runtime::spawn_blocking(move || {
        let ids = filesort::desktop::references::add(&paths).unwrap_or_default();
        let _ = w.eval(format!(
            "window.boxDrop?.({},{})",
            serde_json::json!(ids),
            paths.len()
        ));
    });
}
#[implement(IDropTarget)]
struct Target {
    window: WebviewWindow,
    effect: Cell<DROPEFFECT>,
}
#[allow(non_snake_case)]
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        data: Ref<'_, IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        out: *mut DROPEFFECT,
    ) -> Result<()> {
        let Some(out) = (unsafe { out.as_mut() }) else {
            return Ok(());
        };
        let ok = data.as_ref().is_some_and(|d| !read_paths(d).is_empty());
        let effect = if ok && out.0 & DROPEFFECT_COPY.0 != 0 {
            DROPEFFECT_COPY
        } else if ok && out.0 & DROPEFFECT_LINK.0 != 0 {
            DROPEFFECT_LINK
        } else {
            DROPEFFECT_NONE
        };
        self.effect.set(effect);
        *out = effect;
        if effect != DROPEFFECT_NONE {
            let _ = self.window.eval("window.dragHint?.(true)");
        }
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        if let Some(out) = unsafe { out.as_mut() } {
            *out = self.effect.get()
        }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        self.effect.set(DROPEFFECT_NONE);
        let _ = self.window.eval("window.dragHint?.(false)");
        Ok(())
    }
    fn Drop(
        &self,
        data: Ref<'_, IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        out: *mut DROPEFFECT,
    ) -> Result<()> {
        let paths = data.as_ref().map(read_paths).unwrap_or_default();
        let effect = if paths.is_empty() {
            DROPEFFECT_NONE
        } else {
            self.effect.get()
        };
        if let Some(out) = unsafe { out.as_mut() } {
            *out = effect
        }
        self.DragLeave()?;
        if effect != DROPEFFECT_NONE {
            accept(self.window.clone(), paths)
        }
        Ok(())
    }
}
// WebView2 hosts a separate renderer HWND. During an incoming gesture
// only, put an unpainted child of our frame above it for OLE hit testing.
// Keep the child hidden at all other times so the browser owns input.
use std::{cell::RefCell, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{HWND as Raw, POINT as Pt, RECT as Rect},
    UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON},
        WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetClientRect, GetCursorPos, GetSystemMetrics,
            GetWindowRect, IsWindowVisible, KillTimer, SetTimer, SetWindowPos, ShowWindow,
            HWND_TOP, SM_SWAPBUTTON, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WS_CHILD,
            WS_EX_NOACTIVATE,
        },
    },
};
const SS_OWNERDRAW: u32 = 13;
const SS_NOTIFY: u32 = 0x100;
#[derive(Default)]
struct Surfaces {
    timer: usize,
    frames: Vec<(Raw, Raw)>,
    pressed: bool,
    grace: u8,
}
thread_local! {static SURFACES:RefCell<Surfaces>=RefCell::default();}
unsafe extern "system" fn tick(_: Raw, _: u32, timer: usize, _: u32) {
    let primary = if GetSystemMetrics(SM_SWAPBUTTON) == 0 {
        VK_LBUTTON
    } else {
        VK_RBUTTON
    };
    let down = GetAsyncKeyState(primary as i32) < 0;
    let change = SURFACES.with(|s| {
        let mut s = s.borrow_mut();
        if timer != s.timer || s.frames.is_empty() {
            return None;
        }
        if down {
            if s.pressed {
                return None;
            }
            s.pressed = true;
            s.grace = 2;
        } else {
            if !s.pressed && s.grace == 0 {
                return None;
            }
            s.pressed = false;
            // OLE delivers Drop just after button-up.
            s.grace = s.grace.saturating_sub(1);
            if s.grace > 0 {
                return None;
            }
        }
        Some(s.frames.clone())
    });
    let Some(frames) = change else { return };
    let mut p = Pt::default();
    let held = down && GetCursorPos(&mut p) != 0;
    for (root, hit) in frames {
        let mut r = Rect::default();
        let outside = held
            && IsWindowVisible(root) != 0
            && GetWindowRect(root, &mut r) != 0
            && !(r.left <= p.x && p.x < r.right && r.top <= p.y && p.y < r.bottom);
        if outside && GetClientRect(root, &mut r) != 0 {
            SetWindowPos(
                hit,
                HWND_TOP,
                0,
                0,
                r.right,
                r.bottom,
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
        } else {
            ShowWindow(hit, SW_HIDE);
        }
    }
}
pub fn install(handle: usize, window: WebviewWindow) -> bool {
    let root = handle as Raw;
    let target: IDropTarget = Target {
        window,
        effect: Cell::new(DROPEFFECT_NONE),
    }
    .into();
    unsafe {
        let hit = CreateWindowExW(
            WS_EX_NOACTIVATE,
            windows_sys::w!("STATIC"),
            std::ptr::null(),
            WS_CHILD | SS_OWNERDRAW | SS_NOTIFY,
            0,
            0,
            0,
            0,
            root,
            null_mut(),
            null_mut(),
            std::ptr::null(),
        );
        if hit.is_null() {
            return false;
        }
        if RegisterDragDrop(HWND(hit), &target).is_err() {
            DestroyWindow(hit);
            return false;
        }
        let scheduled = SURFACES.with(|s| {
            let mut s = s.borrow_mut();
            if s.timer == 0 {
                s.timer = SetTimer(null_mut(), 0, 32, Some(tick));
            }
            if s.timer == 0 {
                return false;
            }
            s.frames.push((root, hit));
            true
        });
        if !scheduled {
            let _ = RevokeDragDrop(HWND(hit));
            DestroyWindow(hit);
            return false;
        }
        let _ = RegisterDragDrop(HWND(root), &target);
        true
    }
}
pub fn remove(handle: usize) {
    unsafe {
        let child = SURFACES.with(|s| {
            let mut s = s.borrow_mut();
            let i = s
                .frames
                .iter()
                .position(|(root, _)| *root as usize == handle)?;
            let child = s.frames.swap_remove(i).1;
            if s.frames.is_empty() {
                KillTimer(null_mut(), s.timer);
                *s = Surfaces::default();
            }
            Some(child)
        });
        if let Some(hit) = child {
            let _ = RevokeDragDrop(HWND(hit));
        }
        let _ = RevokeDragDrop(HWND(handle as _));
    }
}
