//! Still pictures shown without a web page or the graphics card: the picture is scaled once to
//! cover the monitor and handed to Windows as a single bitmap in a layered window, so it costs no
//! CPU between changes and about one screenful of memory. The clock and calendar are drawn into
//! the bitmap. (A plain painted window would stay invisible: since Windows 11 24H2 the desktop
//! window it sits in has no surface for such painting.)
use crate::clock::{self, Cards, Stamp};
use std::path::Path;
use windows::Win32::Foundation::{COLORREF, GENERIC_READ, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, w};

pub struct Picture {
    /// The layered window that shows the bitmap, inside the wallpaper's window.
    hwnd: HWND,
    file: std::path::PathBuf,
    width: usize,
    height: usize,
    bitmap: HBITMAP,
    /// The bitmap's pixels: blue, green, red, unused; top row first.
    bits: *mut u8,
    brightness: f32,
    cards: Option<Cards>,
    /// Where the cards are drawn (left, top, width, height), the pixels under them, and the
    /// minute they show.
    under: Option<([usize; 4], Vec<u8>, Stamp)>,
}

impl Picture {
    pub fn show(parent: HWND, width: i32, height: i32, file: &Path, brightness: f32) -> Result<Picture, String> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) }
            .map_err(|e| format!("no memory for the picture: {}", e.message()))?;
        let hwnd = unsafe {
            let instance = GetModuleHandleW(None).unwrap_or_default().into();
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: w!("gitwallPicture"),
                ..Default::default()
            };
            RegisterClassW(&class); // fails harmlessly once registered
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_NOACTIVATE,
                w!("gitwallPicture"),
                None,
                WS_CHILD | WS_VISIBLE | WS_DISABLED,
                0,
                0,
                width,
                height,
                Some(parent),
                None,
                Some(instance),
                None,
            )
        };
        let hwnd = match hwnd {
            Ok(h) => h,
            Err(e) => {
                let _ = unsafe { DeleteObject(bitmap.into()) };
                return Err(format!("can't show the picture: {}", e.message()));
            }
        };
        let mut picture = Picture {
            hwnd,
            file: file.to_path_buf(),
            width: width as usize,
            height: height as usize,
            bitmap,
            bits: bits.cast(),
            brightness,
            cards: None,
            under: None,
        };
        picture.fill().map_err(|e| format!("can't read the picture: {}", e.message()))?;
        picture.redraw();
        Ok(picture)
    }

    /// Apply the panel's brightness and the cards to show (`None` for neither).
    pub fn set(&mut self, brightness: f32, cards: Option<Cards>) {
        if brightness != self.brightness {
            self.brightness = brightness;
            self.under = None;
            if self.fill().is_err() {
                return;
            }
        } else if cards == self.cards {
            return;
        }
        self.cards = cards;
        self.paint_cards();
    }

    /// Keep the clock to the minute.
    pub fn tick(&mut self) {
        if self.under.as_ref().is_some_and(|(_, _, minute)| *minute != clock::minute()) {
            self.paint_cards();
        }
    }

    fn pixels(&mut self) -> &mut [u8] {
        // SAFETY: the bitmap holds width × height pixels of 4 bytes and lives as long as `self`.
        unsafe { std::slice::from_raw_parts_mut(self.bits, self.width * self.height * 4) }
    }

    /// Decode the picture into the bitmap, scaled to cover it, keeping the middle.
    fn fill(&mut self) -> windows::core::Result<()> {
        let (w, h) = (self.width as u32, self.height as u32);
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let decoder = wic.CreateDecoderFromFilename(
                &HSTRING::from(self.file.as_os_str()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )?;
            let converter = wic.CreateFormatConverter()?;
            converter.Initialize(
                &decoder.GetFrame(0)?,
                &GUID_WICPixelFormat32bppBGR,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            let (mut iw, mut ih) = (0, 0);
            converter.GetSize(&mut iw, &mut ih)?;
            let scale = (w as f64 / iw.max(1) as f64).max(h as f64 / ih.max(1) as f64);
            let (sw, sh) = (((iw as f64 * scale).ceil() as u32).max(w), ((ih as f64 * scale).ceil() as u32).max(h));
            let scaler = wic.CreateBitmapScaler()?;
            scaler.Initialize(&converter, sw, sh, WICBitmapInterpolationModeHighQualityCubic)?;
            let middle =
                WICRect { X: ((sw - w) / 2) as i32, Y: ((sh - h) / 2) as i32, Width: w as i32, Height: h as i32 };
            scaler.CopyPixels(&middle, w * 4, self.pixels())?;
        }
        if self.brightness < 1.0 {
            let b = (self.brightness.clamp(0.1, 1.0) * 256.0) as u32;
            for c in self.pixels() {
                *c = ((*c as u32 * b) >> 8) as u8;
            }
        }
        Ok(())
    }

    /// Put back what was under the cards, then paint them again for this minute.
    fn paint_cards(&mut self) {
        let stride = self.width * 4;
        if let Some(([x, y, w, h], under, _)) = self.under.take() {
            let px = self.pixels();
            for row in 0..h {
                let at = (y + row) * stride + x * 4;
                px[at..at + w * 4].copy_from_slice(&under[row * w * 4..(row + 1) * w * 4]);
            }
        }
        let minute = clock::minute();
        if let Some(cards) = &self.cards
            && let Ok(Some((cw, ch, rgba))) = clock::paint(cards)
        {
            let x = (self.width as f32 - clock::RIGHT * cards.scale - cw as f32).max(0.0) as usize;
            let y = (clock::TOP * cards.scale) as usize;
            let (w, h) = ((cw as usize).min(self.width - x), (ch as usize).min(self.height.saturating_sub(y)));
            let mut under = Vec::with_capacity(w * h * 4);
            let px = self.pixels();
            for row in 0..h {
                let at = (y + row) * stride + x * 4;
                under.extend_from_slice(&px[at..at + w * 4]);
                for col in 0..w {
                    let [r, g, b, a] = rgba.as_chunks::<4>().0[row * cw as usize + col].map(u32::from);
                    let d = &mut px[at + col * 4..at + col * 4 + 3];
                    for (dst, src) in d.iter_mut().zip([b, g, r]) {
                        *dst = ((src * a + *dst as u32 * (255 - a)) / 255) as u8;
                    }
                }
            }
            self.under = Some(([x, y, w, h], under, minute));
        }
        self.redraw();
    }

    fn redraw(&self) {
        unsafe {
            let _ = GdiFlush();
            let memory = CreateCompatibleDC(None);
            let old = SelectObject(memory, self.bitmap.into());
            let size = SIZE { cx: self.width as i32, cy: self.height as i32 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, ..Default::default() };
            let _ = UpdateLayeredWindow(
                self.hwnd,
                None,
                None,
                Some(&size),
                Some(memory),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_OPAQUE,
            );
            SelectObject(memory, old);
            let _ = DeleteDC(memory);
        }
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            // The window may already be gone with its parent's other children (`Host::clear`).
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
