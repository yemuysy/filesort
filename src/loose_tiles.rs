//! Each ungrouped shell item has its own small layered popup, on one STA.
//! Its window title is the original item name. No shell paths are executed here.
use std::{
    cell::Cell,
    mem::size_of,
    ptr::{null, null_mut},
    rc::Rc,
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT, SIZE},
    Graphics::Gdi::*,
    UI::{
        HiDpi::{GetDpiForWindow, SystemParametersInfoForDpi},
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::*,
    },
};
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> windows_sys::Win32::Foundation::HINSTANCE;
}

const CLASS: *const u16 = windows_sys::w!("FileSort.DesktopItem.v1");
const LEAVE: u32 = 0x02a3;
const WATCH: usize = 1;

struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    pixels: *mut u32,
    size: SIZE,
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
impl Canvas {
    unsafe fn new(width: i32, height: i32) -> Option<Self> {
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as _,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let previous = if bitmap.is_null() {
            null_mut()
        } else {
            SelectObject(dc, bitmap)
        };
        if previous.is_null() || bits.is_null() {
            DeleteDC(dc);
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            return None;
        }
        Some(Self {
            dc,
            bitmap,
            previous,
            pixels: bits.cast(),
            size: SIZE {
                cx: width,
                cy: height,
            },
        })
    }
    unsafe fn data(&mut self) -> &mut [u32] {
        GdiFlush();
        std::slice::from_raw_parts_mut(self.pixels, (self.size.cx * self.size.cy) as usize)
    }
    // Black and white passes recover opacity for both mask-based and ARGB icons.
    unsafe fn image(&mut self, icon: HICON, name: &[u16], side: i32, dpi: u32) -> Option<Vec<u32>> {
        let SIZE { cx: w, cy: h } = self.size;
        let pad = (dpi as i32 / 48).max(1);
        let side = side.min(w - 2 * pad).min(h - 3 * pad - 8).max(1);
        let draw = |dc| {
            DrawIconEx(
                dc,
                (w - side) / 2,
                pad,
                icon,
                side,
                side,
                0,
                null_mut(),
                DI_NORMAL,
            ) != 0
        };
        self.data().fill(0);
        if !draw(self.dc) {
            return None;
        }
        let mut out = self.data().to_vec();
        self.data().fill(u32::MAX);
        if !draw(self.dc) {
            return None;
        }
        for (fg, &bg) in out.iter_mut().zip(self.data().iter()) {
            let alpha = 255 - (bg & 255).saturating_sub(*fg & 255);
            *fg = (*fg & 0xffffff) | (alpha << 24);
        }
        self.data().fill(0);
        let mut lf = LOGFONTW::default();
        if SystemParametersInfoForDpi(
            SPI_GETICONTITLELOGFONT,
            size_of::<LOGFONTW>() as _,
            (&mut lf as *mut LOGFONTW).cast(),
            0,
            dpi,
        ) == 0
        {
            SystemParametersInfoW(
                SPI_GETICONTITLELOGFONT,
                size_of::<LOGFONTW>() as _,
                (&mut lf as *mut LOGFONTW).cast(),
                0,
            );
        }
        lf.lfQuality = ANTIALIASED_QUALITY;
        let font = CreateFontIndirectW(&lf);
        let old = SelectObject(
            self.dc,
            if font.is_null() {
                GetStockObject(DEFAULT_GUI_FONT)
            } else {
                font
            },
        );
        SetTextColor(self.dc, 0xffffff);
        SetBkMode(self.dc, TRANSPARENT as _);
        let mut rect = RECT {
            left: pad,
            right: w - pad,
            top: side + 2 * pad,
            bottom: h - pad,
        };
        DrawTextW(
            self.dc,
            name.as_ptr(),
            -1,
            &mut rect,
            DT_CENTER | DT_NOPREFIX | DT_WORDBREAK | DT_END_ELLIPSIS | DT_EDITCONTROL,
        );
        SelectObject(self.dc, old);
        if !font.is_null() {
            DeleteObject(font);
        }
        let mask = self.data();
        // Composite a dark soft shadow beneath the white glyphs. Their mask
        // stays grayscale so ClearType subpixels cannot create colored fringes.
        for y in side + pad..h {
            for x in 1..w - 1 {
                let i = (x + y * w) as usize;
                let mut sum = 0;
                for j in [i, i - w as usize, i - 2 * w as usize] {
                    sum += (mask[j - 1] & 255) + 2 * (mask[j] & 255) + (mask[j + 1] & 255);
                }
                let a = mask[i] & 255;
                let shadow = (sum / 5).min(226);
                out[i] = ((a + shadow * (255 - a) / 255) << 24) | (a * 0x010101);
            }
        }
        Some(out)
    }
}
// Premultiplied BGRA pixels. A nearly invisible backing keeps the space
// between the name and icon clickable on a per-pixel layered window.
fn over(pixel: u32, bg: u32) -> u32 {
    let inv = 255 - (pixel >> 24);
    let mut result = 0;
    for shift in [0, 8, 16, 24] {
        let c = ((pixel >> shift) & 255) + ((bg >> shift) & 255) * inv / 255;
        result |= c.min(255) << shift;
    }
    result
}

struct State {
    key: String,
    size: SIZE,
    image: Vec<u32>,
    hot: Cell<bool>,
    selected: Cell<bool>,
    pressed: Cell<Option<POINT>>,
    dragging: Cell<bool>,
}
impl State {
    unsafe fn paint(&self, h: HWND) -> bool {
        let SIZE { cx: w, cy: height } = self.size;
        let Some(mut surface) = Canvas::new(w, height) else {
            return false;
        };
        let hot = self.hot.get();
        let selected = self.selected.get();
        let (fill, line) = if self.dragging.get() {
            (0x88356388, 0xf0e8eff0)
        } else if selected {
            (0x791d4679, 0xd4b0cad4)
        } else if hot {
            (0x3523262a, 0x65565a61)
        } else {
            (0x01000000, 0x01000000)
        };
        let r = (w / 14).clamp(3, 12);
        for (i, (dst, &fg)) in surface.data().iter_mut().zip(self.image.iter()).enumerate() {
            let x = i as i32 % w;
            let y = i as i32 / w;
            let dx = (r - x.min(w - 1 - x)).max(0);
            let dy = (r - y.min(height - 1 - y)).max(0);
            let d = dx * dx + dy * dy;
            let bg = if d > r * r {
                0x01000000
            } else if d > (r - 1) * (r - 1) {
                line
            } else {
                fill
            };
            *dst = over(fg, bg);
        }
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as _,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as _,
        };
        UpdateLayeredWindow(
            h,
            null_mut(),
            null(),
            &self.size,
            surface.dc,
            &POINT::default(),
            0,
            &blend,
            ULW_ALPHA,
        ) != 0
    }
    unsafe fn finish(&self, h: HWND, at: Option<POINT>) {
        let Some(start) = self.pressed.take() else {
            return;
        };
        KillTimer(h, WATCH);
        let moved = self.dragging.replace(false);
        if GetCapture() == h {
            ReleaseCapture();
        }
        if moved {
            self.paint(h);
        }
        if let Some(point) = at.filter(|p| moved || far(start, *p)) {
            crate::loose::notify(self.key.clone(), "drop", point.x, point.y);
        }
    }
}
fn far(a: POINT, b: POINT) -> bool {
    a.x.abs_diff(b.x).max(a.y.abs_diff(b.y)) > 6
}
unsafe fn cursor() -> Option<POINT> {
    let mut p = POINT::default();
    (GetCursorPos(&mut p) != 0).then_some(p)
}
unsafe extern "system" fn proc(h: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    let raw = GetWindowLongPtrW(h, GWLP_USERDATA) as *const State;
    if msg == WM_NCDESTROY {
        SetWindowLongPtrW(h, GWLP_USERDATA, 0);
        if !raw.is_null() {
            drop(Rc::from_raw(raw));
        }
        return DefWindowProcW(h, msg, wp, lp);
    }
    if raw.is_null() {
        return DefWindowProcW(h, msg, wp, lp);
    }
    // GWLP_USERDATA owns one Rc. Pin it for this dispatch because a
    // notification may cause a synchronous menu or even destroy this tile.
    Rc::increment_strong_count(raw);
    let state = Rc::from_raw(raw);
    let s = &*state;
    match msg {
        WM_MOUSEMOVE => {
            if !s.hot.replace(true) {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut t);
                s.paint(h);
            }
            if let (Some(a), Some(p)) = (s.pressed.get(), cursor()) {
                if far(a, p) && !s.dragging.replace(true) {
                    s.paint(h);
                }
            }
        }
        LEAVE => {
            if s.hot.replace(false) {
                s.paint(h);
            }
        }
        WM_LBUTTONDOWN => {
            if let Some(p) = cursor() {
                s.pressed.set(Some(p));
                SetCapture(h);
                SetTimer(h, WATCH, 16, None);
            }
        }
        WM_TIMER if wp == WATCH && s.pressed.get().is_some() => {
            let primary = if GetSystemMetrics(SM_SWAPBUTTON) == 0 {
                VK_LBUTTON
            } else {
                VK_RBUTTON
            };
            if GetAsyncKeyState(VK_ESCAPE as i32) < 0 {
                s.finish(h, None);
            } else if GetAsyncKeyState(primary as i32) >= 0 {
                s.finish(h, cursor());
            }
        }
        WM_LBUTTONUP => s.finish(h, cursor()),
        WM_LBUTTONDBLCLK => {
            s.finish(h, None);
            let p = cursor().unwrap_or_default();
            crate::loose::notify(s.key.clone(), "open", p.x, p.y);
        }
        WM_SETFOCUS => {
            s.selected.set(true);
            s.paint(h);
        }
        WM_KILLFOCUS => {
            s.finish(h, None);
            s.selected.set(false);
            s.paint(h);
        }
        WM_CANCELMODE | WM_CAPTURECHANGED => s.finish(h, None),
        WM_KEYDOWN if wp == VK_ESCAPE as usize => s.finish(h, None),
        WM_KEYDOWN if wp == VK_RETURN as usize || wp == VK_SPACE as usize => {
            if lp & (1 << 30) == 0 {
                let mut p = POINT {
                    x: s.size.cx / 2,
                    y: s.size.cy / 2,
                };
                ClientToScreen(h, &mut p);
                crate::loose::notify(
                    s.key.clone(),
                    if wp == VK_RETURN as usize {
                        "open"
                    } else {
                        "menu"
                    },
                    p.x,
                    p.y,
                );
            }
        }
        WM_CONTEXTMENU => {
            let p = if lp == -1 {
                let mut p = POINT {
                    x: s.size.cx / 2,
                    y: s.size.cy / 2,
                };
                ClientToScreen(h, &mut p);
                p
            } else {
                POINT {
                    x: lp as i16 as i32,
                    y: (lp >> 16) as i16 as i32,
                }
            };
            crate::loose::notify(s.key.clone(), "menu", p.x, p.y);
        }
        // Explicit click may request keyboard focus, but avoid raising the
        // tile in front of ordinary apps. Creation and moves never activate.
        WM_WINDOWPOSCHANGING if lp != 0 => {
            let pos = &mut *(lp as *mut WINDOWPOS);
            if pos.flags & SWP_NOZORDER == 0
                && pos.hwndInsertAfter == HWND_TOP
                && pos.flags & SWP_NOACTIVATE == 0
            {
                pos.flags |= SWP_NOZORDER;
            }
            return DefWindowProcW(h, msg, wp, lp);
        }
        WM_CLOSE => {}
        WM_DESTROY => {
            KillTimer(h, WATCH);
        }
        _ => return DefWindowProcW(h, msg, wp, lp),
    }
    0
}

// Place immediately above the shell view, behind normal application windows.
unsafe fn predecessor(item: HWND) -> HWND {
    let mut shell = GetShellWindow();
    if shell.is_null() {
        return HWND_BOTTOM;
    }
    if FindWindowExW(
        shell,
        null_mut(),
        windows_sys::w!("SHELLDLL_DefView"),
        null(),
    )
    .is_null()
    {
        let mut worker = null_mut();
        loop {
            worker = FindWindowExW(null_mut(), worker, windows_sys::w!("WorkerW"), null());
            if worker.is_null() {
                break;
            }
            if !FindWindowExW(
                worker,
                null_mut(),
                windows_sys::w!("SHELLDLL_DefView"),
                null(),
            )
            .is_null()
            {
                shell = worker;
                break;
            }
        }
    }
    let mut previous = GetWindow(shell, GW_HWNDPREV);
    if previous == item {
        previous = GetWindow(previous, GW_HWNDPREV);
    }
    if previous.is_null() || GetWindowLongPtrW(previous, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0 {
        HWND_TOP
    } else {
        previous
    }
}
pub struct Tile {
    window: HWND,
    state: Rc<State>,
}
impl Tile {
    /// The caller retains the HICON. It must remain valid during construction.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        key: String,
        name: String,
        icon: isize,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        icon_size: i32,
    ) -> Option<Self> {
        if !(24..=1024).contains(&w) || !(24..=1024).contains(&h) || icon_size <= 0 {
            return None;
        }
        let title: Vec<_> = name.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let instance = GetModuleHandleW(null());
            let class = WNDCLASSW {
                hInstance: instance,
                style: CS_DBLCLKS,
                lpfnWndProc: Some(proc),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                lpszClassName: CLASS,
                ..Default::default()
            };
            if RegisterClassW(&class) == 0
                && windows_sys::Win32::Foundation::GetLastError()
                    != windows_sys::Win32::Foundation::ERROR_CLASS_ALREADY_EXISTS
            {
                return None;
            }
            let window = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_LAYERED,
                CLASS,
                title.as_ptr(),
                WS_POPUP,
                x,
                y,
                w,
                h,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if window.is_null() {
                return None;
            }
            let dpi = GetDpiForWindow(window).max(96);
            let icon = if icon == 0 {
                LoadIconW(null_mut(), IDI_APPLICATION)
            } else {
                icon as HICON
            };
            let Some(image) =
                Canvas::new(w, h).and_then(|mut c| c.image(icon, &title, icon_size, dpi))
            else {
                DestroyWindow(window);
                return None;
            };
            let state = Rc::new(State {
                key,
                image,
                size: SIZE { cx: w, cy: h },
                hot: Cell::new(false),
                selected: Cell::new(false),
                pressed: Cell::new(None),
                dragging: Cell::new(false),
            });
            let tile = Self { window, state };
            let raw = Rc::into_raw(tile.state.clone());
            SetWindowLongPtrW(window, GWLP_USERDATA, raw as isize);
            if GetWindowLongPtrW(window, GWLP_USERDATA) != raw as isize {
                drop(Rc::from_raw(raw));
                DestroyWindow(window);
                return None;
            }
            if !tile.state.paint(window)
                || SetWindowPos(
                    window,
                    predecessor(window),
                    x,
                    y,
                    w,
                    h,
                    SWP_SHOWWINDOW | SWP_NOACTIVATE,
                ) == 0
            {
                return None;
            }
            Some(tile)
        }
    }
    pub fn hwnd(&self) -> isize {
        self.window as isize
    }
    pub fn move_to(&self, x: i32, y: i32) {
        unsafe {
            SetWindowPos(
                self.window,
                predecessor(self.window),
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}
impl Drop for Tile {
    fn drop(&mut self) {
        unsafe {
            if GetWindowLongPtrW(self.window, GWLP_USERDATA) == Rc::as_ptr(&self.state) as isize {
                KillTimer(self.window, WATCH);
                DestroyWindow(self.window);
            }
        }
    }
}
