//! Shortcuts with no filesystem path can still have a real Shell identity.
//! Verify only This PC and registered packaged apps. Never run or repair a link.
use windows::{
    core::{Interface, HSTRING},
    ApplicationModel::AppInfo,
    Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{
            Common::ITEMIDLIST, FOLDERID_AppsFolder, FOLDERID_ComputerFolder, ILIsEqual,
            ILIsParent, IShellLinkDataList, IShellLinkW, SHGetKnownFolderIDList,
            SHGetNameFromIDList, SHParseDisplayName, SIGDN_PARENTRELATIVEPARSING, SLDF_HAS_ARGS,
            SLDF_HAS_DARWINID, SLDF_HAS_EXP_SZ, SLDF_HAS_ID_LIST, SLDF_RUNAS_USER,
        },
    },
};

struct Id(*mut ITEMIDLIST);
impl Drop for Id {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.cast())) }
    }
}

fn known(folder: &windows::core::GUID) -> Option<Id> {
    let item = Id(unsafe { SHGetKnownFolderIDList(folder, 0, None).ok()? });
    (!item.0.is_null()).then_some(item)
}

fn packaged_id(s: &str) -> Option<(&str, &str)> {
    let (family, app) = s.split_once('!')?;
    if family.is_empty() || app.is_empty() || s.len() > 130 || !family.contains('_') {
        return None;
    }
    if !family
        .bytes()
        .chain(app.bytes())
        .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
    {
        return None;
    }
    Some((family, app))
}

fn registered(id: &str) -> Option<()> {
    let (family, app) = packaged_id(id)?;
    let value = HSTRING::from(id);
    let info = AppInfo::GetFromAppUserModelId(&value).ok()?;
    if info.AppUserModelId().ok()? != value
        || info.PackageFamilyName().ok()? != family
        || info.Id().ok()? != app
        || !info.Package().ok()?.Status().ok()?.VerifyIsOK().ok()?
    {
        return None;
    }
    Some(())
}

fn recognized(link: &IShellLinkW) -> Option<()> {
    unsafe {
        let flags = link.cast::<IShellLinkDataList>().ok()?.GetFlags().ok()?;
        let extra = SLDF_HAS_ARGS.0 | SLDF_HAS_EXP_SZ.0 | SLDF_HAS_DARWINID.0 | SLDF_RUNAS_USER.0;
        if flags & SLDF_HAS_ID_LIST.0 as u32 == 0 || flags & extra as u32 != 0 {
            return None;
        }
        let mut arguments = [0u16; 256];
        link.GetArguments(&mut arguments).ok()?;
        if arguments[0] != 0 {
            return None;
        }
        let target = Id(link.GetIDList().ok()?);
        if target.0.is_null() {
            return None;
        }
        if ILIsEqual(known(&FOLDERID_ComputerFolder)?.0, target.0).as_bool() {
            return Some(());
        }
        if !ILIsParent(known(&FOLDERID_AppsFolder)?.0, target.0, true).as_bool() {
            return None;
        }
        // Use the parsing name of the leaf, never the display label or icon.
        let leaf = SHGetNameFromIDList(target.0, SIGDN_PARENTRELATIVEPARSING).ok()?;
        if leaf.is_null() {
            return None;
        }
        let name = leaf.to_string();
        CoTaskMemFree(Some(leaf.0.cast()));
        let name = name.ok()?;
        registered(&name)?;
        let path = HSTRING::from(format!("shell:AppsFolder\\{name}"));
        let mut current = Id(std::ptr::null_mut());
        SHParseDisplayName(&path, None, &mut current.0, 0, None).ok()?;
        (!current.0.is_null() && ILIsEqual(current.0, target.0).as_bool()).then_some(())
    }
}

pub(super) fn verified(link: &IShellLinkW) -> bool {
    recognized(link).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::{
        System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER},
        UI::Shell::{FOLDERID_RecycleBinFolder, ShellLink},
    };

    #[test]
    fn packaged_id_rejects_paths_and_extra_components() {
        assert!(packaged_id("Example.Test_0000000000000!App").is_some());
        for s in [
            "",
            "App",
            "name!app",
            "x_!../file",
            "x_!a\\b",
            "x_!app!other",
            "x_!app:cmd",
            "x_!",
            "x_!%path%",
            "x_!app -arg",
        ] {
            assert!(packaged_id(s).is_none(), "{s}");
        }
        let _apartment = super::super::win::Apartment::new();
        assert!(registered("Example.NotInstalled_0000000000000!Missing").is_none());
    }

    #[test]
    fn this_pc_link_is_checked_by_identity_without_launching() {
        let _apartment = super::super::win::Apartment::new();
        let dir = tempfile::tempdir().unwrap();
        for (i, (folder, args, expected)) in [
            (FOLDERID_ComputerFolder, "", "available"),
            (FOLDERID_ComputerFolder, "--example", "unchecked"),
            (FOLDERID_RecycleBinFolder, "", "unchecked"),
        ]
        .into_iter()
        .enumerate()
        {
            let target = known(&folder).unwrap();
            let path = dir.path().join(format!("name-{i}.lnk"));
            unsafe {
                let shell: IShellLinkW =
                    CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
                shell.SetIDList(target.0).unwrap();
                if !args.is_empty() {
                    shell.SetArguments(&HSTRING::from(args)).unwrap();
                }
                let file: IPersistFile = shell.cast().unwrap();
                file.Save(&HSTRING::from(path.as_os_str()), true).unwrap();
            }
            let contents = std::fs::read(&path).unwrap();
            assert_eq!(super::super::win::shortcut(&path), expected, "case {i}");
            assert_eq!(std::fs::read(&path).unwrap(), contents);
        }
        let path = dir.path().join("This PC.lnk");
        std::fs::write(&path, b"not a link").unwrap();
        assert_eq!(super::super::win::shortcut(&path), "unchecked");
    }
    // Synthetic Windows links only. This reports selection and target validation
    // costs, excluding PNG conversion, IPC and painting. No links are executed.
    #[test]
    #[ignore = "隔离目录计时 / isolated directory timing"]
    fn selected_icon_targets() {
        use super::super::{read_roots, requested_icons};
        use std::{collections::HashMap, time::Instant};
        let _apt = super::super::win::Apartment::new().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let roots = [(false, temp.path().to_path_buf())];
        let pc = known(&FOLDERID_ComputerFolder).unwrap();
        for n in 0..38 {
            let path = temp.path().join(format!("fixture-{n:02}.lnk"));
            unsafe {
                let link: IShellLinkW =
                    CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
                link.SetIDList(pc.0).unwrap();
                let file: IPersistFile = link.cast().unwrap();
                file.Save(&HSTRING::from(path.as_os_str()), true).unwrap();
            }
        }
        let source = read_roots(&roots, None).unwrap();
        assert_eq!(source.items.len(), 38);
        assert!(source.items.iter().all(|e| e.state == "available"));
        for count in [1usize, 8, 38] {
            let wanted = source
                .items
                .iter()
                .take(count)
                .map(|e| (e.id.clone(), e.stamp.clone()))
                .collect::<HashMap<_, _>>();
            let mut timings = [Vec::new(), Vec::new()];
            for round in 0..100 {
                for n in [round % 2, 1 - round % 2] {
                    let start = Instant::now();
                    let entries = read_roots(&roots, (n == 1).then_some(&wanted))
                        .unwrap()
                        .items;
                    assert_eq!(entries.len(), if n == 0 { 38 } else { count });
                    let selected = requested_icons(entries, wanted.clone(), |_| Some(()));
                    timings[n].push(start.elapsed().as_micros());
                    assert_eq!(selected.len(), count);
                    assert!(selected.iter().all(|(id, _)| wanted.contains_key(id)));
                }
            }
            for t in &mut timings {
                t.sort_unstable();
            }
            println!("items={count} n=100 full_p50_us={} selected_p50_us={} full_p95_us={} selected_p95_us={}",timings[0][49],timings[1][49],timings[0][94],timings[1][94]);
        }
    }
}
