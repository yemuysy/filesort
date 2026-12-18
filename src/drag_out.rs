// A captured WebView pointer can stop delivering events outside its HWND.
// Observe the primary button only during an active item gesture. No hooks,
// synthetic input, file operations or system drag-and-drop side effects.
use filesort::Result;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tauri::{Manager, WebviewWindow};
use windows_sys::Win32::{
    Foundation::POINT,
    UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON, VK_RBUTTON},
        WindowsAndMessaging::{GetCursorPos, GetSystemMetrics, SM_SWAPBUTTON},
    },
};

#[tauri::command]
pub async fn box_drag_watch(window: WebviewWindow) -> Result<Value> {
    if !window.label().starts_with("box-") {
        return Err("boxError");
    }
    tauri::async_runtime::spawn_blocking(move || {
        let primary = if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } == 0 {
            VK_LBUTTON
        } else {
            VK_RBUTTON
        };
        let held = |vk: u16| unsafe { GetAsyncKeyState(vk as i32) < 0 };
        if !held(primary) {
            // A very short gesture may already have completed in the WebView.
            return Value::Null;
        }
        let mut start = POINT::default();
        if unsafe { GetCursorPos(&mut start) } == 0 {
            return Value::Null;
        }
        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline {
            if held(VK_ESCAPE) {
                break;
            }
            if !held(primary) {
                let mut point = POINT::default();
                if unsafe { GetCursorPos(&mut point) } == 0 {
                    break;
                }
                let moved = point.x.abs_diff(start.x).max(point.y.abs_diff(start.y)) > 6;
                let dest = crate::boxes::target_at(window.app_handle(), point);
                return json!({"dest":dest, "moved":moved});
            }
            std::thread::sleep(Duration::from_millis(12));
        }
        json!({"cancel":true})
    })
    .await
    .map_err(|_| "boxError")
}
