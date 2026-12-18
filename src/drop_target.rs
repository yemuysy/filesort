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
// The native top-level frame also needs a target. WebView2's child handles
// may receive drag data through the webview's normal drop handler instead.
pub fn install(handle: usize, window: WebviewWindow) {
    let target: IDropTarget = Target {
        window,
        effect: Cell::new(DROPEFFECT_NONE),
    }
    .into();
    unsafe {
        let _ = RegisterDragDrop(HWND(handle as _), &target);
    }
}
pub fn remove(handle: usize) {
    unsafe {
        let _ = RevokeDragDrop(HWND(handle as _));
    }
}
