//! Mouse pass-through: wallpapers sit behind the desktop icons, so they never get mouse input
//! themselves. A low-level mouse hook forwards moves and clicks made on the desktop to the
//! wallpaper's page.
use crate::desktop::{Rect, class_of, is_desktop};
use std::cell::Cell;
use std::sync::Mutex;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

const MK_LBUTTON: usize = 0x0001;

/// Screen rectangle and page window of each wallpaper.
static TARGETS: Mutex<Vec<(Rect, isize)>> = Mutex::new(Vec::new());

thread_local! {
    /// The thread the hook runs on, while it is on.
    static HOOK: Cell<Option<u32>> = const { Cell::new(None) };
}

/// Turn forwarding on or off. Always called from gitwall's main thread.
pub fn enable(on: bool) {
    match (on, HOOK.take()) {
        (true, None) => HOOK.set(start()),
        (false, Some(thread)) => {
            let _ = unsafe { PostThreadMessageW(thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
        }
        (_, unchanged) => HOOK.set(unchanged),
    }
}

/// Start the hook on a thread of its own and return the thread's id. The whole PC's mouse waits for
/// the hook, so the main thread, busy at times with a wallpaper, can't run it.
fn start() -> Option<u32> {
    let (ready, id) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        let Ok(hook) = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0) else { return };
        let mut msg = MSG::default();
        // Looking for messages gives the thread a queue for them, where WM_QUIT can reach it.
        let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
        let _ = ready.send(GetCurrentThreadId());
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {}
        let _ = UnhookWindowsHookEx(hook);
    });
    id.recv().ok()
}

/// Update where to send input: the wallpaper screen rectangles and their host windows.
pub fn set_targets(hosts: &[(Rect, HWND)]) {
    let targets =
        hosts.iter().filter_map(|&(rect, host)| page_window(host).map(|page| (rect, page.0 as isize))).collect();
    *TARGETS.lock().unwrap_or_else(|e| e.into_inner()) = targets;
}

/// The WebView's input window (Chromium's render widget) inside a host window.
pub(crate) fn page_window(host: HWND) -> Option<HWND> {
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

/// WM_MOUSE messages carry signed client coordinates. Chromium converts those to CSS
/// pixels itself. Scaling here as well would move the pointer twice on high-DPI displays.
pub(crate) fn mouse_position(pt: POINT) -> LPARAM {
    LPARAM(((pt.x as u16 as u32) | ((pt.y as u16 as u32) << 16)) as isize)
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        let msg = wparam.0 as u32;
        if code == HC_ACTION as i32 && matches!(msg, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP) {
            let pt = (*(lparam.0 as *const MSLLHOOKSTRUCT)).pt;
            if is_desktop(WindowFromPoint(pt)) {
                let targets = TARGETS.lock().unwrap_or_else(|e| e.into_inner());
                if let Some((_, page)) = targets.iter().find(|(r, _)| r.contains(pt.x, pt.y)) {
                    let (page, mut client) = (HWND(*page as _), pt);
                    if ScreenToClient(page, &mut client).as_bool() {
                        let keys = if msg == WM_LBUTTONDOWN { MK_LBUTTON } else { 0 };
                        let _ = PostMessageW(Some(page), msg, WPARAM(keys), mouse_position(client));
                    }
                }
            }
        }
        CallNextHookEx(None, code, wparam, lparam)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_messages_keep_client_pixels_on_both_axes() {
        assert_eq!(mouse_position(POINT { x: 1920, y: 1080 }).0, (1080 << 16) | 1920);
        assert_eq!(mouse_position(POINT { x: -1, y: 20 }).0, (20 << 16) | 65535);
    }

    /// Whatever gitwall is busy with, the mouse doesn't wait for it.
    #[test]
    #[ignore = "needs an interactive desktop; scripts/check.ps1 runs it"]
    fn the_hook_has_a_thread_of_its_own() {
        enable(true);
        let thread = HOOK.get().expect("the hook didn't start");
        enable(false);
        assert_ne!(thread, unsafe { GetCurrentThreadId() });
        // Its messages end with the thread itself.
        let ended = (0..100).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(10));
            unsafe { PostThreadMessageW(thread, WM_NULL, WPARAM(0), LPARAM(0)) }.is_err()
        });
        assert!(ended, "the hook didn't stop");
    }
}
