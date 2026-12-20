//! The Recycle Bin is a shell object, never a path, shortcut or drop destination.
use super::{digest, win::Apartment, Entry, Result};
use windows::Win32::{
    System::Com::CoTaskMemFree,
    UI::Shell::{Common::ITEMIDLIST, FOLDERID_RecycleBinFolder, ILIsEqual, SHGetKnownFolderIDList},
};
use windows_sys::Win32::UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL};

pub fn id() -> String {
    digest("virtual:recycle-bin")
}

pub(super) fn entry() -> Entry {
    Entry {
        id: id(),
        name: "Recycle Bin".into(),
        public: false,
        external: false,
        kind: "recycleBin",
        state: "available",
        stamp: digest("virtual:recycle-bin:v1"),
        path: Default::default(),
    }
}

struct Known(*mut ITEMIDLIST);
impl Drop for Known {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.cast())) }
    }
}
fn with_id<T>(f: impl FnOnce(*const ITEMIDLIST) -> T) -> Option<T> {
    let _com = Apartment::new();
    let pidl = Known(unsafe { SHGetKnownFolderIDList(&FOLDERID_RecycleBinFolder, 0, None).ok()? });
    (!pidl.0.is_null()).then(|| f(pidl.0))
}

/// # Safety
/// The caller supplies a live absolute PIDL from the desktop or OLE data object.
pub unsafe fn matches(pidl: *const ITEMIDLIST) -> bool {
    !pidl.is_null() && with_id(|bin| ILIsEqual(pidl, bin).as_bool()).unwrap_or(false)
}

pub fn icon() -> Option<SHFILEINFOW> {
    with_id(|bin| unsafe {
        let mut info = SHFILEINFOW::default();
        let ok = SHGetFileInfoW(
            bin.cast(),
            0,
            &mut info,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_PIDL | SHGFI_ICON | SHGFI_LARGEICON,
        );
        (ok != 0 && !info.hIcon.is_null()).then_some(info)
    })?
}

pub(super) fn open(stamp: &str, reveal: bool) -> Result<()> {
    if reveal || stamp != entry().stamp {
        return Err("deskChanged");
    }
    with_id(|bin| unsafe {
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            lpIDList: bin.cast_mut().cast(),
            fMask: SEE_MASK_IDLIST | SEE_MASK_NOASYNC,
            nShow: SW_SHOWNORMAL,
            ..Default::default()
        };
        ShellExecuteExW(&mut info) != 0
    })
    .filter(|ok| *ok)
    .map(|_| ())
    .ok_or("deskOpenError")
}

pub(super) fn context(stamp: &str, owner: isize) -> Result<()> {
    if stamp != entry().stamp {
        return Err("deskChanged");
    }
    with_id(|bin| unsafe { super::win::context_pidl(bin, owner) })
        .and_then(|result| result.ok())
        .ok_or("deskContext")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_known_shell_item_can_be_collected() {
        let item = entry();
        assert_eq!(id().len(), 64);
        assert_ne!(item.id, super::super::desktop_id(false, "Recycle Bin.lnk"));
        let cat = super::super::Catalog {
            items: vec![entry()],
            skipped: 0,
        };
        assert!(cat.resolve(&item.id, &item.stamp, false).is_err());
        assert_eq!(open("wrong", false), Err("deskChanged"));
        assert_eq!(open(&item.stamp, true), Err("deskChanged"));
        assert_eq!(with_id(|p| unsafe { matches(p) }), Some(true));
    }
}
