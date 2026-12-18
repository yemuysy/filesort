//! Borrow Explorer's desktop icon view while native desktop tiles are visible.
//! The child is the owner of this short-lived change. It never starts Tauri.
//! Neither the registry, folder flags, file attributes nor icon positions change.
use std::{
    env,
    ffi::OsString,
    io::{self, Read, Write},
    os::windows::{
        ffi::OsStringExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    process::{Child, Command, Stdio},
    ptr::{null, null_mut},
};
use windows_sys::{
    w,
    Win32::{Foundation::*, System::Threading::*, UI::WindowsAndMessaging::*},
};

const ARG: &str = "--filesort-desktop-guard";
const LOCK: *const u16 = w!("Local\\FileSort.Desktop.Lease.v1");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Desktop {
    hwnd: isize,
    pid: u32,
}

fn pid(h: HWND) -> u32 {
    let mut p = 0;
    if !h.is_null() {
        unsafe {
            GetWindowThreadProcessId(h, &mut p);
        }
    }
    p
}

fn locate() -> Option<Desktop> {
    unsafe {
        let shell = GetShellWindow();
        let owner = pid(shell);
        if owner == 0 {
            return None;
        }
        let mut root = shell;
        let mut worker = null_mut();
        // Windows can reparent DefView to a WorkerW when wallpaper mode changes.
        for _ in 0..256 {
            if pid(root) == owner {
                let view = FindWindowExW(root, null_mut(), w!("SHELLDLL_DefView"), null());
                if pid(view) == owner {
                    let h = FindWindowExW(view, null_mut(), w!("SysListView32"), null());
                    if pid(h) == owner {
                        return Some(Desktop {
                            hwnd: h as isize,
                            pid: owner,
                        });
                    }
                }
            }
            worker = FindWindowExW(null_mut(), worker, w!("WorkerW"), null());
            if worker.is_null() {
                break;
            }
            root = worker;
        }
    }
    None
}

pub fn list() -> Option<isize> {
    locate().map(|d| d.hwnd)
}

fn owned(raw: HANDLE) -> Option<OwnedHandle> {
    if raw.is_null() || raw == INVALID_HANDLE_VALUE {
        return None;
    }
    Some(unsafe { OwnedHandle::from_raw_handle(raw) })
}

// Only one guardian can change the view at a time, including during a restart.
struct Lock(OwnedHandle);
impl Lock {
    fn try_take() -> Option<Self> {
        unsafe {
            let h = owned(CreateMutexW(null(), 0, LOCK))?;
            match WaitForSingleObject(h.as_raw_handle(), 0) {
                WAIT_OBJECT_0 | WAIT_ABANDONED => Some(Self(h)),
                _ => None,
            }
        }
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0.as_raw_handle());
        }
    }
}

impl Desktop {
    fn marker(self) -> Option<Vec<u16>> {
        // The property dies with this exact Explorer window. Bind its name
        // to the installation, process and HWND to reject reused handles.
        use sha2::{Digest, Sha256};
        let path = env::current_exe().ok()?.canonicalize().ok()?;
        let install = Sha256::digest(path.to_string_lossy().to_lowercase().as_bytes());
        let install = install
            .iter()
            .map(|v| format!("{v:02x}"))
            .collect::<String>();
        Some(
            format!("FileSort.Desktop.v1.{install}.{}.{}\0", self.pid, self.hwnd)
                .encode_utf16()
                .collect(),
        )
    }
    fn shown(self) -> bool {
        // Check this window's style. A hidden ancestor isn't an icon toggle.
        unsafe { GetWindowLongW(self.hwnd as HWND, GWL_STYLE) as u32 & WS_VISIBLE != 0 }
    }
    fn owner(self, key: &[u16]) -> u32 {
        unsafe { GetPropW(self.hwnd as HWND, key.as_ptr()) as usize as u32 }
    }
    fn restore(self, key: &[u16], owner: u32, _lock: &Lock) {
        if owner == 0 || locate() != Some(self) || self.owner(key) != owner {
            return;
        }
        unsafe {
            if !self.shown() {
                ShowWindow(self.hwnd as HWND, SW_SHOWNA);
            }
            // ShowWindow is synchronous. The user may hide the view again
            // immediately after it returns. Never carry our marker into that
            // new choice, even when the subsequent visibility read is false.
            if locate() == Some(self) && self.owner(key) == owner {
                RemovePropW(self.hwnd as HWND, key.as_ptr());
            }
        }
    }
}

// Rust's anonymous child pipes are named pipes created by the parent.
// No HWND, PID or event can be supplied through command-line arguments.
#[link(name = "kernel32")]
extern "system" {
    fn GetNamedPipeServerProcessId(pipe: HANDLE, id: *mut u32) -> i32;
}
fn same_program_parent() -> Option<OwnedHandle> {
    unsafe {
        let mut id = 0;
        if GetNamedPipeServerProcessId(io::stdin().as_raw_handle(), &mut id) == 0
            || id == 0
            || id == GetCurrentProcessId()
        {
            return None;
        }
        let proc = owned(OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            id,
        ))?;
        let mut buf = vec![0u16; 32768];
        let mut n = buf.len() as u32;
        if QueryFullProcessImageNameW(
            proc.as_raw_handle(),
            PROCESS_NAME_WIN32,
            buf.as_mut_ptr(),
            &mut n,
        ) == 0
        {
            return None;
        }
        let path = std::path::PathBuf::from(OsString::from_wide(&buf[..n as usize]));
        if path.canonicalize().ok()? != env::current_exe().ok()?.canonicalize().ok()? {
            return None;
        }
        Some(proc)
    }
}

fn run_guard() -> Option<()> {
    let parent = same_program_parent()?;
    let mut input = io::stdin().lock();
    let mut read = || {
        let mut b = [0u8; 8];
        input.read_exact(&mut b).ok()?;
        Some(u64::from_le_bytes(b))
    };
    let desktop = Desktop {
        hwnd: read()? as isize,
        pid: read()? as u32,
    };
    let ready = owned(read()? as HANDLE)?;
    let release = owned(read()? as HANDLE)?;
    let stop = [parent.as_raw_handle(), release.as_raw_handle()];
    let key = desktop.marker()?;
    let lock = Lock::try_take()?;
    if locate() != Some(desktop) {
        return None;
    }
    // A hard kill of both processes can leave an ownership marker. It is
    // checked only when entering desktop mode, never just on program startup.
    desktop.restore(&key, desktop.owner(&key), &lock);
    let h = desktop.hwnd as HWND;
    unsafe {
        let owner = GetCurrentProcessId();
        if WaitForMultipleObjects(2, stop.as_ptr(), 0, 0) != WAIT_TIMEOUT
            || locate() != Some(desktop)
            || IsWindowVisible(h) == 0
            || desktop.owner(&key) != 0
            || SetPropW(h, key.as_ptr(), owner as HANDLE) == 0
        {
            return None;
        }
        if locate() == Some(desktop) && desktop.owner(&key) == owner {
            ShowWindow(h, SW_HIDE);
            if !desktop.shown() && SetEvent(ready.as_raw_handle()) != 0 {
                WaitForMultipleObjects(2, stop.as_ptr(), 0, INFINITE);
            }
        }
        desktop.restore(&key, owner, &lock);
    }
    Some(())
}

pub fn guard_mode() -> bool {
    let mut args = env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new(ARG)) {
        return false;
    }
    if args.next().is_none() {
        let _ = run_guard();
    }
    true
}

fn duplicate(h: &OwnedHandle, child: &Child) -> Option<u64> {
    unsafe {
        let mut target = null_mut();
        (DuplicateHandle(
            GetCurrentProcess(),
            h.as_raw_handle(),
            child.as_raw_handle(),
            &mut target,
            0,
            0,
            DUPLICATE_SAME_ACCESS,
        ) != 0)
            .then_some(target as u64)
    }
}

pub struct Lease {
    desktop: Desktop,
    child: Child,
    release: OwnedHandle,
    key: Vec<u16>,
}
impl Lease {
    pub fn acquire(list: isize) -> Option<Self> {
        let desktop = locate().filter(|d| d.hwnd == list)?;
        let key = desktop.marker()?;
        let event = || unsafe { owned(CreateEventW(null(), 1, 0, null())) };
        let ready = event()?;
        let release = event()?;
        let child = Command::new(env::current_exe().ok()?)
            .arg(ARG)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut lease = Self {
            desktop,
            child,
            release,
            key,
        };
        let mut pipe = lease.child.stdin.take()?;
        for word in [
            desktop.hwnd as u64,
            desktop.pid as u64,
            duplicate(&ready, &lease.child)?,
            duplicate(&lease.release, &lease.child)?,
        ] {
            pipe.write_all(&word.to_le_bytes()).ok()?;
        }
        drop(pipe);
        let waits = [ready.as_raw_handle(), lease.child.as_raw_handle()];
        let armed = unsafe { WaitForMultipleObjects(2, waits.as_ptr(), 0, 3500) } == WAIT_OBJECT_0;
        (armed && lease.valid()).then_some(lease)
    }

    pub fn valid(&self) -> bool {
        let alive = unsafe { WaitForSingleObject(self.child.as_raw_handle(), 0) } == WAIT_TIMEOUT;
        alive
            && locate() == Some(self.desktop)
            && self.desktop.owner(&self.key) == self.child.id()
            && !self.desktop.shown()
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        // EOF also releases a child still reading a partial handshake.
        drop(self.child.stdin.take());
        unsafe {
            SetEvent(self.release.as_raw_handle());
            if WaitForSingleObject(self.child.as_raw_handle(), 2000) != WAIT_OBJECT_0 {
                return;
            }
        }
        // A killed guardian cannot clean up its own property.
        if let Some(lock) = Lock::try_take() {
            self.desktop.restore(&self.key, self.child.id(), &lock);
        }
    }
}
