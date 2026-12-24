//! The clock and calendar cards, painted with Direct2D into a picture once a minute. gitwall
//! draws the picture into shaders, scenes and still pictures, and over web pages in a window of
//! its own (see `layer.rs`).
use serde_json::Value;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Globalization::{GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::core::{PCWSTR, w};

/// What the cards show.
#[derive(Clone, PartialEq)]
pub struct Cards {
    pub clock: bool,
    pub calendar: bool,
    pub events: Vec<Value>,
    /// Display scale: 1.25 at 125%.
    pub scale: f32,
}

/// Width of the cards, and their distance from the top and right of the screen, in pixels at 100%.
pub const WIDTH: f32 = 270.0;
pub const TOP: f32 = 48.0;
pub const RIGHT: f32 = 56.0;

/// The minute the cards show, to know when to paint them again.
pub fn minute() -> Stamp {
    let t = unsafe { GetLocalTime() };
    (t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute)
}

/// Paint the cards: (width, height, RGBA pixels, not premultiplied), or `None` if they are off.
pub fn paint(cards: &Cards) -> windows::core::Result<Option<(u32, u32, Vec<u8>)>> {
    let Some((w, h, mut px)) = paint_bgra(cards)? else { return Ok(None) };
    // Premultiplied BGRA to straight RGBA.
    for p in px.as_chunks_mut::<4>().0 {
        let a = p[3] as u16;
        let un = |c: u8| (c as u16 * 255).checked_div(a).map_or(0, |v| v.min(255) as u8);
        let (b, g, r) = (un(p[0]), un(p[1]), un(p[2]));
        p[..3].copy_from_slice(&[r, g, b]);
    }
    Ok(Some((w, h, px)))
}

/// Paint the cards: (width, height, premultiplied BGRA pixels), or `None` if they are off.
pub fn paint_bgra(cards: &Cards) -> windows::core::Result<Option<(u32, u32, Vec<u8>)>> {
    if !cards.clock && !cards.calendar {
        return Ok(None);
    }
    let now = unsafe { GetLocalTime() };
    let s = cards.scale;
    let month_rows = (first_weekday(now.wYear, now.wMonth) + days_in(now.wYear, now.wMonth)).div_ceil(7) as f32;
    let shown = upcoming(&cards.events, &now);
    let list_rows = shown.len().max(1) as f32;
    let clock_h = 16.0 + 64.0 + 6.0 + 24.0 + 16.0;
    let calendar_h = 16.0 + 20.0 + 8.0 + 18.0 + month_rows * 30.0 + 12.0 + list_rows * 23.0 + 16.0;
    let height =
        [(cards.clock, clock_h), (cards.calendar, calendar_h)].iter().filter(|c| c.0).map(|c| c.1).sum::<f32>()
            + if cards.clock && cards.calendar { 14.0 } else { 0.0 };
    let (w, h) = ((WIDTH * s).ceil() as u32, (height * s).ceil() as u32);
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bitmap = wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
        let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0 * s,
            dpiY: 96.0 * s,
            ..Default::default()
        };
        let rt = d2d.CreateWicBitmapRenderTarget(&bitmap, &props)?;
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let mut p = Painter { rt: &rt, dw: &dw };
        rt.BeginDraw();
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        rt.Clear(Some(&D2D1_COLOR_F::default()));
        let mut y = 0.0;
        if cards.clock {
            p.card(y, clock_h)?;
            let time = time_text(&now);
            p.text(
                &time,
                [20.0, y + 16.0, WIDTH - 40.0, 64.0],
                64.0,
                DWRITE_FONT_WEIGHT_LIGHT,
                Align::Right,
                Ink::White(1.0),
            )?;
            let date = date_text(&now, w!("dddd, MMMM d"));
            p.text(
                &date,
                [20.0, y + 86.0, WIDTH - 40.0, 24.0],
                18.0,
                DWRITE_FONT_WEIGHT_NORMAL,
                Align::Right,
                Ink::White(0.9),
            )?;
            y += clock_h + 14.0;
        }
        if cards.calendar {
            p.card(y, calendar_h)?;
            let mut row = y + 16.0;
            let month = date_text(&now, w!("MMMM yyyy"));
            p.text(
                &month,
                [20.0, row, WIDTH - 40.0, 20.0],
                15.0,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                Align::Left,
                Ink::White(1.0),
            )?;
            row += 28.0;
            // The grid: 7 columns of 30 pixels with 2 between, centred in the card.
            let left = (WIDTH - (7.0 * 30.0 + 6.0 * 2.0)) / 2.0;
            let column = |i: u16| left + (i % 7) as f32 * 32.0;
            for (i, d) in ["S", "M", "T", "W", "T", "F", "S"].iter().enumerate() {
                p.text(
                    d,
                    [column(i as u16), row, 30.0, 18.0],
                    11.0,
                    DWRITE_FONT_WEIGHT_SEMI_BOLD,
                    Align::Centre,
                    Ink::White(0.6),
                )?;
            }
            row += 18.0;
            let first = first_weekday(now.wYear, now.wMonth);
            let marked: Vec<u16> = cards
                .events
                .iter()
                .filter_map(|e| parse(e["start"].as_str()?))
                .filter(|t| (t.0, t.1) == (now.wYear, now.wMonth))
                .map(|t| t.2)
                .collect();
            for d in 1..=days_in(now.wYear, now.wMonth) {
                let cell = first + d - 1;
                let (x, top) = (column(cell), row + (cell / 7) as f32 * 30.0);
                let today = d == now.wDay;
                if today {
                    p.dot(x + 15.0, top + 14.0, 14.0, [1.0, 1.0, 1.0, 1.0])?;
                }
                if marked.contains(&d) {
                    p.dot(x + 15.0, top + 24.0, 2.0, [0.49, 0.83, 1.0, 1.0])?;
                }
                let weight = if today { DWRITE_FONT_WEIGHT_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
                let ink = if today { Ink::Solid([0.04, 0.15, 0.25, 1.0]) } else { Ink::White(1.0) };
                p.text(&d.to_string(), [x, top, 30.0, 28.0], 13.0, weight, Align::Centre, ink)?;
            }
            row += month_rows * 30.0 + 12.0;
            if shown.is_empty() {
                p.text(
                    "No upcoming events",
                    [20.0, row + 6.0, 230.0, 17.0],
                    13.0,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    Align::Left,
                    Ink::White(0.65),
                )?;
            }
            for (when, title) in &shown {
                p.text(
                    when,
                    [20.0, row + 6.0, 80.0, 17.0],
                    13.0,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    Align::Left,
                    Ink::White(0.7),
                )?;
                let indent = 26.0 + 7.0 * when.chars().count() as f32;
                p.text(
                    title,
                    [indent, row + 6.0, 250.0 - indent, 17.0],
                    13.0,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    Align::Left,
                    Ink::White(1.0),
                )?;
                row += 23.0;
            }
        }
        rt.EndDraw(None, None)?;
        let mut px = vec![0u8; (w * h * 4) as usize];
        bitmap.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
        Ok(Some((w, h, px)))
    }
}

#[derive(Clone, Copy)]
enum Align {
    Left,
    Centre,
    Right,
}

/// How text is coloured: white with a soft shadow at an opacity, or one flat colour.
#[derive(Clone, Copy)]
enum Ink {
    White(f32),
    Solid([f32; 4]),
}

struct Painter<'a> {
    rt: &'a ID2D1RenderTarget,
    dw: &'a IDWriteFactory,
}

impl Painter<'_> {
    fn brush(&self, c: [f32; 4]) -> windows::core::Result<ID2D1SolidColorBrush> {
        unsafe { self.rt.CreateSolidColorBrush(&D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: c[3] }, None) }
    }

    fn card(&mut self, y: f32, h: f32) -> windows::core::Result<()> {
        let rect = D2D_RECT_F { left: 0.0, top: y, right: WIDTH, bottom: y + h };
        let round = D2D1_ROUNDED_RECT { rect, radiusX: 16.0, radiusY: 16.0 };
        unsafe { self.rt.FillRoundedRectangle(&round, &self.brush([0.04, 0.08, 0.14, 0.5])?) };
        Ok(())
    }

    fn dot(&mut self, x: f32, y: f32, r: f32, c: [f32; 4]) -> windows::core::Result<()> {
        let e = D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: x, Y: y }, radiusX: r, radiusY: r };
        unsafe { self.rt.FillEllipse(&e, &self.brush(c)?) };
        Ok(())
    }

    /// `s` in the box `[x, y, width, height]`, cut short with "…" if too long.
    fn text(
        &mut self,
        s: &str,
        [x, y, w, h]: [f32; 4],
        size: f32,
        weight: DWRITE_FONT_WEIGHT,
        align: Align,
        ink: Ink,
    ) -> windows::core::Result<()> {
        unsafe {
            let f = self.dw.CreateTextFormat(
                w!("Segoe UI"),
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!(""),
            )?;
            f.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Centre => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let trim = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() };
            f.SetTrimming(&trim, &self.dw.CreateEllipsisTrimmingSign(&f)?)?;
            let text: Vec<u16> = s.encode_utf16().collect();
            let rect = |dy: f32| D2D_RECT_F { left: x, top: y + dy, right: x + w, bottom: y + h + dy };
            let draw = |r: D2D_RECT_F, c: [f32; 4]| -> windows::core::Result<()> {
                self.rt.DrawText(
                    &text,
                    &f,
                    &r,
                    &self.brush(c)?,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
                Ok(())
            };
            match ink {
                Ink::Solid(c) => draw(rect(0.0), c),
                Ink::White(alpha) => {
                    draw(rect(1.0), [0.0, 0.0, 0.0, 0.3 * alpha])?;
                    draw(rect(0.0), [1.0, 1.0, 1.0, alpha])
                }
            }
        }
    }
}

fn time_text(t: &SYSTEMTIME) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, Some(t), PCWSTR::null(), Some(&mut buf)) };
    String::from_utf16_lossy(&buf[..(n as usize).saturating_sub(1)])
}

fn date_text(t: &SYSTEMTIME, picture: PCWSTR) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe {
        GetDateFormatEx(PCWSTR::null(), Default::default(), Some(t), picture, Some(&mut buf), PCWSTR::null())
    };
    String::from_utf16_lossy(&buf[..(n as usize).saturating_sub(1)])
}

/// A local date and time to the minute: (year, month, day, hour, minute).
pub type Stamp = (u16, u16, u16, u16, u16);

/// "2026-12-11" or "2026-12-11T15:00" (seconds and anything after are ignored).
fn parse(s: &str) -> Option<Stamp> {
    let num = |r: std::ops::Range<usize>| s.get(r)?.parse::<u16>().ok();
    let (y, mo, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (h, mi) = if s.len() >= 16 { (num(11..13)?, num(14..16)?) } else { (0, 0) };
    (1..=12).contains(&mo).then_some((y, mo, d, h, mi))
}

/// Days since 1970-01-01 (Howard Hinnant's algorithm).
fn days(y: u16, m: u16, d: u16) -> i64 {
    let y = y as i64 - (m <= 2) as i64;
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

fn minutes(t: Stamp) -> i64 {
    days(t.0, t.1, t.2) * 1440 + t.3 as i64 * 60 + t.4 as i64
}

/// 0 for Sunday.
fn first_weekday(y: u16, m: u16) -> u16 {
    (days(y, m, 1) + 4).rem_euclid(7) as u16
}

fn days_in(y: u16, m: u16) -> u16 {
    (days(if m == 12 { y + 1 } else { y }, m % 12 + 1, 1) - days(y, m, 1)) as u16
}

/// Up to five events that haven't ended, as (when, title): a time today, "Today" for an
/// all-day event today, or a short day name and date.
fn upcoming(events: &[Value], now: &SYSTEMTIME) -> Vec<(String, String)> {
    let now_stamp = (now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute);
    events
        .iter()
        .filter_map(|e| {
            let start = parse(e["start"].as_str()?)?;
            let all_day = e["allDay"].as_bool().unwrap_or(false);
            let end = match e["end"].as_str().and_then(parse) {
                Some(end) => minutes(end),
                None if all_day => minutes(start) + 1440, // lasts the whole day
                None => minutes(start),
            };
            (end > minutes(now_stamp)).then_some((e, start, all_day))
        })
        .take(5)
        .map(|(e, start, all_day)| {
            let st = SYSTEMTIME {
                wYear: start.0,
                wMonth: start.1,
                wDay: start.2,
                wHour: start.3,
                wMinute: start.4,
                wDayOfWeek: (days(start.0, start.1, start.2) + 4).rem_euclid(7) as u16,
                ..Default::default()
            };
            let when = match ((start.0, start.1, start.2) == (now.wYear, now.wMonth, now.wDay), all_day) {
                (true, true) => "Today".to_string(),
                (true, false) => time_text(&st),
                (false, _) => date_text(&st, w!("ddd d")),
            };
            (when, e["title"].as_str().unwrap_or_default().to_string())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(days(1970, 1, 1), 0);
        assert_eq!(first_weekday(2026, 12), 2, "1 December 2026 is a Tuesday");
        assert_eq!((days_in(2026, 2), days_in(2028, 2), days_in(2026, 12)), (28, 29, 31));
        assert_eq!(parse("2026-12-11"), Some((2026, 12, 11, 0, 0)));
        assert_eq!(parse("2026-12-11T15:30:00"), Some((2026, 12, 11, 15, 30)));
        assert_eq!(parse("soon"), None);
    }

    #[test]
    fn lists_events_that_have_not_ended() {
        let now = SYSTEMTIME { wYear: 2026, wMonth: 12, wDay: 14, wHour: 9, ..Default::default() };
        let events: Vec<Value> = serde_json::from_str(
            r#"[ { "title": "Over", "start": "2026-12-14T07:00", "end": "2026-12-14T08:00" },
                 { "title": "Holiday", "start": "2026-12-14", "allDay": true },
                 { "title": "Later", "start": "2026-12-20T10:00" } ]"#,
        )
        .unwrap();
        let shown = upcoming(&events, &now);
        assert_eq!(shown.iter().map(|e| e.1.as_str()).collect::<Vec<_>>(), ["Holiday", "Later"]);
        assert_eq!(shown[0].0, "Today");
    }
}
