#[cfg(any(windows, test))]
fn managed(label: &str) -> bool {
    label == "main"
        || label.strip_prefix("box-custom").is_some_and(|id| {
            !id.is_empty() && id.len() <= 18 && id.bytes().all(|b| b.is_ascii_digit())
        })
}

/// Only the invoking webview can change its own memory hint.
#[tauri::command]
pub fn webview_memory(window: tauri::WebviewWindow, idle: bool) {
    #[cfg(windows)]
    {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        };
        use windows::core::Interface;

        if !managed(window.label()) {
            return;
        }
        // Run on the webview's UI thread. Older runtimes retain their defaults.
        let _ = window.with_webview(move |webview| unsafe {
            let Ok(core) = webview.controller().CoreWebView2() else {
                return;
            };
            let Ok(v19) = core.cast::<ICoreWebView2_19>() else {
                return;
            };
            let target = if idle {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            };
            let _ = v19.SetMemoryUsageTargetLevel(target);
        });
    }
    #[cfg(not(windows))]
    let _ = (window, idle);
}

#[cfg(test)]
mod tests {
    use super::managed;

    #[test]
    fn limits_memory_hints_to_filesort_windows() {
        assert!(managed("main"));
        assert!(managed("box-custom7"));
        assert!(managed("box-custom123456789012345678"));
        for label in [
            "main-2",
            "box-",
            "box-apps",
            "box-custom",
            "box-custom-7",
            "box-custom1234567890123456789",
        ] {
            assert!(!managed(label), "{label}");
        }
    }
}
