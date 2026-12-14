//! Mouse pass-through: wallpapers sit behind the desktop icons, so they never get mouse input
//! themselves. A low-level mouse hook forwards moves and clicks made on the desktop to the
//! wallpaper's page.
use crate::desktop::{Rect, class_of, is_desktop};
use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

const MK_LBUTTON: usize = 0x0001;

thread_local! {
    /// Screen rectangle and page window of each wallpaper.
    static TARGETS: RefCell<Vec<(Rect, HWND)>> = const { RefCell::new(Vec::new()) };
    static HOOK: RefCell<Option<HHOOK>> = const { RefCell::new(None) };
}

/// Turn forwarding on or off. Must be called from the thread that runs the message loop.
pub fn enable(on: bool) {
    HOOK.with_borrow_mut(|hook| unsafe {
        match (on, hook.take()) {
            (true, None) => *hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0).ok(),
            (true, Some(h)) => *hook = Some(h),
            (false, Some(h)) => {
                let _ = UnhookWindowsHookEx(h);
            }
            (false, None) => {}
        }
    });
}

/// Update where to send input: the wallpaper screen rectangles and their host windows.
pub fn set_targets(hosts: &[(Rect, HWND)]) {
    let targets = hosts.iter().filter_map(|&(rect, host)| page_window(host).map(|page| (rect, page))).collect();
    TARGETS.set(targets);
}

/// The WebView's input window (Chromium's render widget) inside a host window.
fn page_window(host: HWND) -> Option<HWND> {
    unsafe extern "system" fn each(hwnd: HWND, out: LPARAM) -> BOOL {
        if class_of(hwnd) == "Chrome_RenderWidgetHostHWND" {
            unsafe { *(out.0 as *mut HWND) = hwnd };
            return FALSE;
        }
        TRUE
    }
    let mut found = HWND::default();
    unsafe {
        let _ = EnumChildWindows(Some(host), Some(each), LPARAM(&mut found as *mut HWND as isize));
    }
    (!found.is_invalid()).then_some(found)
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        let msg = wparam.0 as u32;
        if code == HC_ACTION as i32 && matches!(msg, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP) {
            let pt = (*(lparam.0 as *const MSLLHOOKSTRUCT)).pt;
            if is_desktop(WindowFromPoint(pt)) {
                TARGETS.with_borrow(|targets| {
                    if let Some((r, page)) = targets.iter().find(|(r, _)| r.contains(pt.x, pt.y)) {
                        let (x, y) = ((pt.x - r.x) as u32 & 0xFFFF, (pt.y - r.y) as u32 & 0xFFFF);
                        let keys = if msg == WM_LBUTTONDOWN { MK_LBUTTON } else { 0 };
                        let _ = PostMessageW(Some(*page), msg, WPARAM(keys), LPARAM((x | (y << 16)) as isize));
                    }
                });
            }
        }
        CallNextHookEx(None, code, wparam, lparam)
    }
}
