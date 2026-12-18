//! Wait for a worker request, a window message, or the next shell reconciliation.
//! A sender signals *after* enqueueing. The queue owns requests, so a coalesced
//! signal is enough. The STA rechecks the queue before every wait.
use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr::null,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::WAIT_FAILED,
    System::Threading::{CreateEventW, SetEvent},
    UI::WindowsAndMessaging::{MsgWaitForMultipleObjectsEx, MWMO_INPUTAVAILABLE, QS_ALLINPUT},
};

pub(crate) struct Wake(OwnedHandle);

impl Wake {
    pub(crate) fn new() -> Option<Self> {
        // Unnamed, noninheritable, initially nonsignaled, auto-reset.
        let h = unsafe { CreateEventW(null(), 0, 0, null()) };
        if h.is_null() {
            None
        } else {
            Some(Self(unsafe { OwnedHandle::from_raw_handle(h) }))
        }
    }

    pub(crate) fn signal(&self) {
        // If the system rejects a signal, the reconciliation deadline still wakes us.
        unsafe { SetEvent(self.0.as_raw_handle()) };
    }

    pub(crate) fn wait(&self, timeout: Duration) -> u32 {
        let h = self.0.as_raw_handle();
        let ms = timeout.as_millis().min(u128::from(u32::MAX - 1)) as u32;
        let result =
            unsafe { MsgWaitForMultipleObjectsEx(1, &h, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
        if result == WAIT_FAILED {
            // A failed wait must not turn into a busy loop.
            std::thread::sleep(Duration::from_millis(45));
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{ptr::null_mut, sync::Arc, time::Instant};
    use windows_sys::Win32::{
        Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT},
        System::Threading::GetCurrentThreadId,
        UI::WindowsAndMessaging::{PeekMessageW, PostThreadMessageW, MSG, PM_REMOVE, WM_APP},
    };

    #[test]
    fn event_covers_race_before_wait_and_coalesces_bursts() {
        let w = Wake::new().unwrap();
        for _ in 0..100 {
            w.signal();
        }
        assert_eq!(w.wait(Duration::ZERO), WAIT_OBJECT_0);
        assert_eq!(w.wait(Duration::ZERO), WAIT_TIMEOUT);
    }

    #[test]
    fn cross_thread_request_wakes_without_the_four_second_timeout() {
        let w = Arc::new(Wake::new().unwrap());
        let worker = w.clone();
        let sender = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(60));
            worker.signal();
        });
        let start = Instant::now();
        assert_eq!(w.wait(Duration::from_secs(4)), WAIT_OBJECT_0);
        assert!(start.elapsed() < Duration::from_secs(3));
        sender.join().unwrap();
    }

    #[test]
    fn a_queued_tile_message_also_wakes_the_sta() {
        let w = Wake::new().unwrap();
        unsafe {
            let mut msg = MSG::default();
            PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE);
            assert_ne!(PostThreadMessageW(GetCurrentThreadId(), WM_APP, 0, 0), 0);
            assert_eq!(w.wait(Duration::from_millis(500)), WAIT_OBJECT_0 + 1);
            assert_ne!(
                PeekMessageW(&mut msg, null_mut(), WM_APP, WM_APP, PM_REMOVE),
                0
            );
        }
    }

    #[test]
    fn quiet_thread_waits_for_its_deadline() {
        let start = Instant::now();
        let w = Wake::new().unwrap();
        assert_eq!(w.wait(Duration::from_millis(200)), WAIT_TIMEOUT);
        assert!(start.elapsed() >= Duration::from_millis(165));
    }
    // On a quiet STA, compare the previous polling loop with the event wait over
    // the same four-second shell reconciliation period. No Explorer or UI calls.
    #[test]
    #[ignore = "Windows lab: three paired runs / Windows 隔离实验，三组对照"]
    fn quiet_period_comparison() {
        use windows_sys::Win32::UI::WindowsAndMessaging::MsgWaitForMultipleObjects;
        for round in 1..=3 {
            let w = Wake::new().unwrap();
            let until = Instant::now() + Duration::from_secs(4);
            let mut old = 0;
            while Instant::now() < until {
                let status = unsafe { MsgWaitForMultipleObjects(0, null(), 0, 45, QS_ALLINPUT) };
                assert_eq!(status, WAIT_TIMEOUT);
                old += 1;
            }
            let time = Instant::now();
            assert_eq!(w.wait(Duration::from_secs(4)), WAIT_TIMEOUT);
            let elapsed = time.elapsed();
            assert!(old > 1 && elapsed >= Duration::from_millis(3900));
            println!(
                "round={round},poll_returns={old},event_returns=1,event_ms={}",
                elapsed.as_millis()
            );
        }

        let w = Arc::new(Wake::new().unwrap());
        let peer = w.clone();
        let (tx, rx) = std::sync::mpsc::sync_channel(0);
        let server = std::thread::spawn(move || {
            for _ in 0..100 {
                assert_eq!(peer.wait(Duration::from_secs(4)), WAIT_OBJECT_0);
                tx.send(Instant::now()).unwrap();
            }
        });
        let mut micros = vec![];
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(5));
            let t = Instant::now();
            w.signal();
            micros.push(
                rx.recv_timeout(Duration::from_secs(5))
                    .unwrap()
                    .duration_since(t)
                    .as_micros(),
            );
        }
        server.join().unwrap();
        micros.sort_unstable();
        println!(
            "worker_wake_us p50={} p95={} max={}",
            micros[49], micros[94], micros[99]
        );
    }
}
