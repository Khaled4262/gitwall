//! The clock and calendar over web wallpapers. gitwall paints them into a see-through window of
//! their own above the page, as the page would otherwise have to be given the user's calendar to
//! draw it.
use crate::clock::{self, Cards, Stamp};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

pub struct CardLayer {
    hwnd: HWND,
    cards: Option<Cards>,
    /// The minute the window shows, if it shows anything.
    painted: Option<Stamp>,
    /// Set while the wallpaper under it is paused.
    hidden: bool,
}

impl CardLayer {
    /// An empty layer in the wallpaper window `parent`, above everything already in it.
    pub fn new(parent: HWND) -> Option<CardLayer> {
        let hwnd = unsafe {
            let instance = GetModuleHandleW(None).ok()?.into();
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: w!("gitwallCards"),
                ..Default::default()
            };
            RegisterClassW(&class); // fails harmlessly once registered
            // Transparent to the mouse, which goes on to the page as before.
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
                w!("gitwallCards"),
                None,
                WS_CHILD | WS_DISABLED,
                0,
                0,
                0,
                0,
                Some(parent),
                None,
                Some(instance),
                None,
            )
            .ok()?
        };
        Some(CardLayer { hwnd, cards: None, painted: None, hidden: false })
    }

    /// Show `cards`, or nothing for `None`.
    pub fn set(&mut self, cards: Option<Cards>) {
        if cards != self.cards {
            self.cards = cards;
            self.paint();
        }
    }

    /// Hide the cards while the wallpaper under them is paused, and show them again after.
    pub fn hide(&mut self, hidden: bool) {
        self.hidden = hidden;
        self.show();
    }

    /// Keep the clock to the minute.
    pub fn tick(&mut self) {
        if self.cards.is_some() && self.painted != Some(clock::minute()) {
            self.paint();
        }
    }

    fn paint(&mut self) {
        self.painted = None;
        let minute = clock::minute();
        if let Some(cards) = &self.cards
            && let Ok(Some((w, h, bgra))) = clock::paint_bgra(cards)
            && self.update(cards, w as i32, h as i32, &bgra)
        {
            self.painted = Some(minute);
        }
        self.show();
    }

    /// Put the painted cards in the top right corner of the wallpaper window.
    fn update(&self, cards: &Cards, w: i32, h: i32, bgra: &[u8]) -> bool {
        unsafe {
            let mut parent = RECT::default();
            let _ = GetClientRect(GetParent(self.hwnd).unwrap_or_default(), &mut parent);
            let x = parent.right - (clock::RIGHT * cards.scale) as i32 - w;
            let y = (clock::TOP * cards.scale) as i32;
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOP), x, y, w, h, SWP_NOACTIVATE);
            let info = BITMAPINFO {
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
            };
            let mut bits = std::ptr::null_mut();
            let Ok(bitmap) = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) else { return false };
            // SAFETY: the bitmap holds w × h pixels of 4 bytes, as many as `bgra`.
            std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits.cast(), bgra.len());
            let memory = CreateCompatibleDC(None);
            let old = SelectObject(memory, bitmap.into());
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
                ..Default::default()
            };
            let done = UpdateLayeredWindow(
                self.hwnd,
                None,
                None,
                Some(&SIZE { cx: w, cy: h }),
                Some(memory),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
            .is_ok();
            SelectObject(memory, old);
            let _ = DeleteDC(memory);
            let _ = DeleteObject(bitmap.into());
            done
        }
    }

    fn show(&self) {
        let on = !self.hidden && self.painted.is_some();
        unsafe {
            let _ = ShowWindow(self.hwnd, if on { SW_SHOWNA } else { SW_HIDE });
        }
    }
}

impl Drop for CardLayer {
    fn drop(&mut self) {
        unsafe {
            // The window may already be gone with its parent's other children (`Host::clear`).
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
