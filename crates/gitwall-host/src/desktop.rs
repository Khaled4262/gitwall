//! The wallpaper layer: windows that sit behind the desktop icons, one per monitor.
use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle};
use std::num::NonZeroIsize;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{DPI_HOSTING_BEHAVIOR_MIXED, GetDpiForWindow, SetThreadDpiHostingBehavior};
use windows::Win32::UI::Shell::{DSS_SLIDESHOW, DesktopWallpaper, IDesktopWallpaper};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR, w};

/// Screen rectangle in physical pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    fn from_win(r: RECT) -> Rect {
        Rect { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top }
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Monitor {
    pub name: String,
    pub rect: Rect,
    pub primary: bool,
}

pub fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        unsafe {
            let mut info = MONITORINFOEXW::default();
            info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(m, &mut info.monitorInfo).as_bool() {
                let name = String::from_utf16_lossy(&info.szDevice).trim_end_matches('\0').to_string();
                (*(out.0 as *mut Vec<Monitor>)).push(Monitor {
                    name,
                    rect: Rect::from_win(info.monitorInfo.rcMonitor),
                    primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                });
            }
        }
        TRUE
    }
    let mut list: Vec<Monitor> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut list as *mut _ as isize));
    }
    list
}

/// The window procedure of gitwall's own windows: Windows' defaults.
pub unsafe extern "system" fn def_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Describes a top-down 32-bit bitmap of `w` by `h` pixels.
pub fn bitmap_info(w: i32, h: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// A plain black window that shows one wallpaper: a WebView in it, or GPU drawing on it.
pub struct Host(pub HWND);

impl Host {
    pub fn new(rect: Rect) -> Host {
        unsafe {
            let class = w!("gitwallHost");
            let hinstance = GetModuleHandleW(None).unwrap_or_default().into();
            let wc = WNDCLASSW {
                lpfnWndProc: Some(def_proc),
                hInstance: hinstance,
                lpszClassName: class,
                hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
                ..Default::default()
            };
            RegisterClassW(&wc); // fails harmlessly once registered
            // Explorer's windows and ours may use different DPI modes; allow them to mix.
            SetThreadDpiHostingBehavior(DPI_HOSTING_BEHAVIOR_MIXED);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class,
                w!("gitwall wallpaper"),
                WS_POPUP | WS_CLIPCHILDREN,
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                None,
                None,
                Some(hinstance),
                None,
            )
            .unwrap_or_default();
            Host(hwnd)
        }
    }

    pub fn show(&self, on: bool) {
        unsafe {
            let _ = ShowWindow(self.0, if on { SW_SHOWNA } else { SW_HIDE });
        }
    }

    /// Remove what the last wallpaper left in the window: a closed WebView keeps its (empty)
    /// container window, which would cover anything drawn on this one.
    pub fn clear(&self) {
        unsafe {
            while let Ok(child) = GetWindow(self.0, GW_CHILD) {
                if DestroyWindow(child).is_err() {
                    break;
                }
            }
        }
    }

    /// Where the window really is on screen.
    pub fn screen_rect(&self) -> Rect {
        let mut r = RECT::default();
        unsafe {
            let _ = GetWindowRect(self.0, &mut r);
        }
        Rect::from_win(r)
    }

    pub fn dpi(&self) -> u32 {
        unsafe { GetDpiForWindow(self.0) }
    }
}

impl HasWindowHandle for Host {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let handle = NonZeroIsize::new(self.0.0 as isize).ok_or(HandleError::Unavailable)?;
        // SAFETY: the window lives as long as `self`.
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(Win32WindowHandle::new(handle))) })
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

/// Explorer's windows that wallpapers are placed under.
pub struct Desktop {
    parent: HWND,
    defview: HWND,
    workerw: HWND,
    raised: bool, // Windows 11 24H2+: the icons live directly in Progman
}

impl Desktop {
    pub fn find() -> Option<Desktop> {
        unsafe {
            let progman = FindWindowW(w!("Progman"), PCWSTR::null()).ok()?;
            // Ask Explorer to create the WorkerW layer behind the icons.
            let _ = SendMessageTimeoutW(progman, 0x052C, WPARAM(0xD), LPARAM(1), SMTO_NORMAL, 1000, None);
            let raised = GetWindowLongPtrW(progman, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP.0 != 0;
            if raised {
                let defview =
                    FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), PCWSTR::null()).unwrap_or_default();
                let workerw = FindWindowExW(Some(progman), None, w!("WorkerW"), PCWSTR::null()).unwrap_or_default();
                return Some(Desktop { parent: progman, defview, workerw, raised });
            }
            // Classic: the WorkerW right after the top-level window that holds the icons.
            let mut found = [HWND::default(); 2]; // [defview, workerw]
            let _ = EnumWindows(Some(find_defview), LPARAM(found.as_mut_ptr() as isize));
            let [defview, workerw] = found;
            let parent = if workerw.is_invalid() { progman } else { workerw };
            Some(Desktop { parent, defview, workerw: HWND::default(), raised })
        }
    }

    pub fn alive(&self) -> bool {
        unsafe { IsWindow(Some(self.parent)).as_bool() }
    }

    /// Move `host` behind the icons so that it covers `rect` exactly.
    pub fn attach(&self, host: &Host, rect: Rect) {
        let win = host.0;
        unsafe {
            let style = (GetWindowLongPtrW(win, GWL_STYLE) as u32 & !WS_POPUP.0) | WS_CHILD.0;
            SetWindowLongPtrW(win, GWL_STYLE, style as isize);
            if self.raised {
                let ex = GetWindowLongPtrW(win, GWL_EXSTYLE) as u32 | WS_EX_LAYERED.0;
                SetWindowLongPtrW(win, GWL_EXSTYLE, ex as isize);
                let _ = SetLayeredWindowAttributes(win, COLORREF(0), 255, LWA_ALPHA);
            }
            let _ = SetParent(win, Some(self.parent));
            let mut origin = [POINT { x: rect.x, y: rect.y }];
            MapWindowPoints(None, Some(self.parent), &mut origin);
            let (mut x, mut y, mut w, mut h) = (origin[0].x, origin[0].y, rect.w, rect.h);
            // When Explorer and gitwall see different DPI scales, Windows rescales the coordinates
            // we pass. Measure where the window actually landed and correct for it.
            for _ in 0..3 {
                let flags = SWP_NOACTIVATE | SWP_FRAMECHANGED;
                let _ = if self.raised && !self.defview.is_invalid() {
                    SetWindowPos(win, Some(self.defview), x, y, w, h, flags)
                } else {
                    SetWindowPos(win, None, x, y, w, h, flags | SWP_NOZORDER)
                };
                let got = host.screen_rect();
                if got == rect || got.w <= 0 || got.h <= 0 {
                    break;
                }
                w = (w as i64 * rect.w as i64 / got.w as i64) as i32;
                h = (h as i64 * rect.h as i64 / got.h as i64) as i32;
                x += ((rect.x - got.x) as i64 * w as i64 / rect.w as i64) as i32;
                y += ((rect.y - got.y) as i64 * h as i64 / rect.h as i64) as i32;
            }
            if self.raised && !self.workerw.is_invalid() {
                let _ =
                    SetWindowPos(self.workerw, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    /// One line about the desktop layer, for the diagnostics log.
    pub fn describe(&self) -> String {
        let mode = if self.raised { "raised desktop (Windows 11 24H2+)" } else { "classic WorkerW" };
        format!("desktop: {mode}, parent {} dpi {}", class_of(self.parent), unsafe { GetDpiForWindow(self.parent) })
    }

    /// Repaint the normal Windows wallpaper after our windows are gone. The raised desktop does
    /// this by itself. The classic WorkerW can keep showing our last frame, so Windows is asked to
    /// apply its current picture again, unless a slideshow runs: that would replace it with one picture.
    pub fn restore_wallpaper(&self) {
        if self.raised || slideshow() {
            return;
        }
        unsafe {
            let mut path = [0u16; 260];
            let p = path.as_mut_ptr() as *mut _;
            let none = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
            let _ = SystemParametersInfoW(SPI_GETDESKWALLPAPER, path.len() as u32, Some(p), none);
            let _ = SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(p), none);
        }
    }

    /// Show or hide the desktop icons.
    pub fn show_icons(&self, on: bool) {
        if self.defview.is_invalid() {
            return;
        }
        unsafe {
            if let Ok(list) = FindWindowExW(Some(self.defview), None, w!("SysListView32"), PCWSTR::null()) {
                let _ = ShowWindow(list, if on { SW_SHOW } else { SW_HIDE });
            }
        }
    }
}

unsafe extern "system" fn find_defview(top: HWND, out: LPARAM) -> BOOL {
    unsafe {
        if let Ok(defview) = FindWindowExW(Some(top), None, w!("SHELLDLL_DefView"), PCWSTR::null()) {
            let found = out.0 as *mut HWND;
            *found = defview;
            if let Ok(workerw) = FindWindowExW(None, Some(top), w!("WorkerW"), PCWSTR::null()) {
                *found.add(1) = workerw;
            }
        }
    }
    TRUE
}

/// True if the Windows background is set to a slideshow.
fn slideshow() -> bool {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL)
            .and_then(|w| w.GetStatus())
            .is_ok_and(|status| status.0 & DSS_SLIDESHOW.0 != 0)
    }
}

/// Class name of a window, e.g. "Progman".
pub fn class_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

/// True for the shell windows that make up the desktop itself.
pub fn is_desktop(hwnd: HWND) -> bool {
    matches!(class_of(hwnd).as_str(), "Progman" | "WorkerW" | "SHELLDLL_DefView" | "SysListView32")
}

/// The monitor rectangle covered by a full-screen or maximized app in front, if any.
pub fn covered_monitor() -> Option<Rect> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_invalid()
            || is_desktop(fg)
            || matches!(class_of(fg).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
        {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == std::process::id() {
            return None;
        }
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONULL);
        if mon.is_invalid() || !GetMonitorInfoW(mon, &mut mi).as_bool() {
            return None;
        }
        let mut r = RECT::default();
        let _ = GetWindowRect(fg, &mut r);
        let m = mi.rcMonitor;
        let full = r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
        (full || IsZoomed(fg).as_bool()).then(|| Rect::from_win(m))
    }
}

#[cfg(test)]
mod tests {
    use super::Rect;

    #[test]
    fn rect_contains_its_edges_correctly() {
        let second = Rect { x: 0, y: -1080, w: 1920, h: 1080 };
        assert!(second.contains(0, -1080));
        assert!(second.contains(1919, -1));
        assert!(!second.contains(1920, -500));
        assert!(!second.contains(100, 0));
    }
}
