//! Live data for wallpapers that ask for it, in Lively's format. A wallpaper opts in through
//! `Arguments` in its `LivelyInfo.json`:
//! - `--system-information`: `livelySystemInformation(json)` every second with CPU, GPU, memory
//!   and network use.
//! - `--system-nowplaying`: `livelyCurrentTrack(json)` when the playing song changes, or `null`.
//! - `--audio`: `livelyAudioListener(levels)` about 30 times a second while sound plays.
//!
//! Nothing is measured while no showing wallpaper wants it.
use crate::audio::Capture;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Sessions,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Graphics::Gdi::{DISPLAY_DEVICEW, EnumDisplayDevicesW};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Performance::*;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::core::{Interface, w};

/// Which feeds the showing wallpapers want. Shared with the measuring thread.
#[derive(Default)]
pub struct Wants {
    pub system: AtomicBool,
    pub music: AtomicBool,
    pub audio: AtomicBool,
    /// The latest audio levels, for wallpapers gitwall draws itself; empty when not listening.
    pub levels: Mutex<Vec<f32>>,
}

pub enum Feed {
    /// Argument for `livelySystemInformation`.
    System(String),
    /// Argument for `livelyCurrentTrack`: the track as JSON, or `null`.
    Track(String),
    /// Argument for `livelyAudioListener`: the levels as a JSON array.
    Audio(String),
}

/// Start measuring on a background thread. `send` is called with every new reading.
pub fn start(send: impl Fn(Feed) + Clone + Send + 'static) -> Arc<Wants> {
    let wants = Arc::new(Wants::default());
    let (w, s) = (wants.clone(), send.clone());
    std::thread::spawn(move || listen(&w, &s));
    let w = wants.clone();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let (mut system, mut music) = (None::<System>, None::<Music>);
        loop {
            if w.system.load(Relaxed) {
                send(Feed::System(system.get_or_insert_with(System::new).sample().to_string()));
            } else {
                system = None;
            }
            if w.music.load(Relaxed) {
                let m = music.get_or_insert_with(Music::default);
                if let Some(track) = m.changed() {
                    send(Feed::Track(track));
                }
            } else {
                music = None;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
    wants
}

/// Follow the audio levels while a showing wallpaper wants them.
fn listen(wants: &Wants, send: &dyn Fn(Feed)) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut capture = None;
    let mut quiet = true;
    loop {
        if !wants.audio.load(Relaxed) {
            capture = None;
            wants.levels.lock().unwrap_or_else(|e| e.into_inner()).clear();
            std::thread::sleep(Duration::from_millis(250));
            continue;
        }
        if capture.is_none() {
            capture = Capture::new().ok();
        }
        match capture.as_mut().map(Capture::levels) {
            Some(Ok(levels)) => {
                *wants.levels.lock().unwrap_or_else(|e| e.into_inner()) = levels.to_vec();
                // While nothing plays, say so once rather than 30 times a second.
                let silent = levels.iter().all(|l| *l < 0.001);
                if !(silent && quiet) {
                    let rounded: Vec<f32> = levels.iter().map(|l| (l * 1000.0).round() / 1000.0).collect();
                    send(Feed::Audio(serde_json::to_string(&rounded).unwrap_or_default()));
                }
                quiet = silent;
            }
            // No playback device, or it changed: try again shortly.
            _ => capture = None,
        }
        std::thread::sleep(Duration::from_millis(33));
    }
}

/// CPU, GPU, memory and network use, measured as the change since the last sample.
struct System {
    names: Value,
    cpu: (u64, u64),
    net: (u64, u64, Instant),
    gpu: Option<GpuCounter>,
}

impl System {
    fn new() -> System {
        let mut s = System { names: json!({}), cpu: cpu_times(), net: (0, 0, Instant::now()), gpu: GpuCounter::new() };
        let (down, up, card) = net_totals();
        s.net = (down, up, Instant::now());
        s.names = json!({ "NameCpu": cpu_name(), "NameGpu": gpu_name(), "NameNetCard": card });
        s
    }

    fn sample(&mut self) -> Value {
        let (idle, total) = cpu_times();
        let busy = (total - self.cpu.1).saturating_sub(idle - self.cpu.0);
        let cpu = 100.0 * busy as f64 / (total - self.cpu.1).max(1) as f64;
        self.cpu = (idle, total);

        let (down, up, _) = net_totals();
        let secs = self.net.2.elapsed().as_secs_f64().max(0.001);
        let rate = |now: u64, before: u64| now.saturating_sub(before) as f64 / secs;
        let (net_down, net_up) = (rate(down, self.net.0), rate(up, self.net.1));
        self.net = (down, up, Instant::now());

        let mut mem = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        let _ = unsafe { GlobalMemoryStatusEx(&mut mem) };
        const MB: u64 = 1024 * 1024;

        let mut out = self.names.clone();
        let o = out.as_object_mut().expect("object");
        o.insert("CurrentCpu".into(), json!(cpu.clamp(0.0, 100.0)));
        o.insert("CurrentGpu3D".into(), json!(self.gpu.as_ref().map_or(0.0, |g| g.busy(None))));
        o.insert("TotalRam".into(), json!(mem.ullTotalPhys / MB));
        o.insert("CurrentRamAvail".into(), json!(mem.ullAvailPhys / MB));
        o.insert("CurrentNetDown".into(), json!(net_down));
        o.insert("CurrentNetUp".into(), json!(net_up));
        out
    }
}

/// (idle, idle + kernel + user) time of all cores, in 100 ns units. Kernel time includes idle.
fn cpu_times() -> (u64, u64) {
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    let _ = unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) };
    let t = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    (t(idle), t(kernel) + t(user))
}

fn cpu_name() -> String {
    winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
        .open_subkey(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")
        .and_then(|k| k.get_value::<String, _>("ProcessorNameString"))
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn gpu_name() -> String {
    let mut dev = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
    if unsafe { EnumDisplayDevicesW(None, 0, &mut dev, 0) }.as_bool() { wide(&dev.DeviceString) } else { String::new() }
}

/// Bytes received and sent by all connected network cards, and the name of the busiest one.
fn net_totals() -> (u64, u64, String) {
    let (mut down, mut up, mut busiest, mut card) = (0, 0, 0, String::new());
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table).is_err() {
            return (0, 0, card);
        }
        // `Table` declares one row and the rest follow it, so they are reached from a pointer to the
        // table itself: one made from a reference to the declared row may reach that row only.
        let first = (&raw const (*table).Table).cast::<MIB_IF_ROW2>();
        for i in 0..(*table).NumEntries as usize {
            let row = &*first.add(i);
            // A physical card that is up; virtual adapters would count the same bytes twice.
            if row.InterfaceAndOperStatusFlags._bitfield & 1 == 0 || row.OperStatus != IfOperStatusUp {
                continue;
            }
            down += row.InOctets;
            up += row.OutOctets;
            if row.InOctets >= busiest {
                busiest = row.InOctets;
                card = wide(&row.Description);
            }
        }
        FreeMibTable(table as *const _);
    }
    (down, up, card)
}

/// A counter for every 3D engine of every graphics adapter.
pub struct GpuCounter {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}

impl GpuCounter {
    pub fn new() -> Option<GpuCounter> {
        unsafe {
            let (mut query, mut counter) = (PDH_HQUERY::default(), PDH_HCOUNTER::default());
            if PdhOpenQueryW(None, 0, &mut query) != 0 {
                return None;
            }
            let path = w!(r"\GPU Engine(*engtype_3D)\Utilization Percentage");
            if PdhAddEnglishCounterW(query, path, 0, &mut counter) != 0 {
                PdhCloseQuery(query);
                return None;
            }
            PdhCollectQueryData(query);
            Some(GpuCounter { query, counter })
        }
    }

    /// How busy the busiest 3D engine is, in percent, as Task Manager shows it, counting only the
    /// processes in `only` if given. Each process has its own counter per engine, so they are added
    /// up per engine first.
    pub fn busy(&self, only: Option<&[u32]>) -> f64 {
        let (query, counter) = (self.query, self.counter);
        unsafe {
            if PdhCollectQueryData(query) != 0 {
                return 0.0;
            }
            let (mut size, mut count) = (0u32, 0u32);
            PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None);
            let mut items = vec![
                PDH_FMT_COUNTERVALUE_ITEM_W::default();
                (size as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>())
            ];
            if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(items.as_mut_ptr()))
                != 0
            {
                return 0.0;
            }
            let mut engines = std::collections::HashMap::<String, f64>::new();
            for item in &items[..count as usize] {
                // "pid_1234_luid_0x0_0x1_phys_0_eng_0_engtype_3D": the engine is everything from "luid".
                let name = item.szName.to_string().unwrap_or_default();
                let pid = name.strip_prefix("pid_").and_then(|n| n.split('_').next()?.parse::<u32>().ok());
                if only.is_some_and(|only| !pid.is_some_and(|p| only.contains(&p))) {
                    continue;
                }
                let engine = name.find("luid").map_or(name.as_str(), |i| &name[i..]).to_string();
                *engines.entry(engine).or_default() += item.FmtValue.Anonymous.doubleValue;
            }
            engines.into_values().fold(0.0, f64::max).clamp(0.0, 100.0)
        }
    }
}

impl Drop for GpuCounter {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

/// The song Windows' media controls report, from any player that supports them.
#[derive(Default)]
struct Music {
    last: Option<(String, String, bool)>,
}

impl Music {
    /// The track as JSON when the song or its playing state changed since the last call, or
    /// `null` when the music stopped.
    fn changed(&mut self) -> Option<String> {
        let now = current_track();
        let key = now.as_ref().map(|t| (t["Title"].to_string(), t["Artist"].to_string(), t["IsPlaying"] == true));
        if key == self.last {
            return None;
        }
        let same_song = matches!((&key, &self.last), (Some(a), Some(b)) if a.0 == b.0 && a.1 == b.1);
        self.last = key;
        let Some(mut track) = now else { return Some("null".into()) };
        // The cover is only read for a new song, then reused.
        if same_song {
            track.as_object_mut()?.remove("Thumbnail");
        }
        Some(track.to_string())
    }
}

/// Lively's track fields, plus `IsPlaying`, which Lively leaves out.
fn current_track() -> Option<Value> {
    let session = Sessions::RequestAsync().ok()?.join().ok()?.GetCurrentSession().ok()?;
    let p = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let title = p.Title().ok()?.to_string();
    if title.is_empty() {
        return None;
    }
    let playing = session.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|s| s == Status::Playing);
    let text = |r: windows::core::Result<windows::core::HSTRING>| r.map(|s| s.to_string()).unwrap_or_default();
    Some(json!({
        "Title": title,
        "Artist": text(p.Artist()),
        "AlbumTitle": text(p.AlbumTitle()),
        "AlbumArtist": text(p.AlbumArtist()),
        "Thumbnail": p.Thumbnail().ok().and_then(|t| read_all(&t)).map(|b| base64(&b)),
        "IsPlaying": playing,
    }))
}

fn read_all(stream: &IRandomAccessStreamReference) -> Option<Vec<u8>> {
    let stream = stream.OpenReadAsync().ok()?.join().ok()?;
    let size = u32::try_from(stream.Size().ok()?).ok().filter(|&s| s > 0 && s < 8 << 20)?;
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    reader.LoadAsync(size).ok()?.cast::<windows_future::IAsyncOperation<u32>>().ok()?.join().ok()?;
    let mut bytes = vec![0; size as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    Some(bytes)
}

fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// A NUL-terminated UTF-16 buffer as a string.
fn wide(buf: &[u16]) -> String {
    String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn system_readings_are_in_range() {
        let mut s = System::new();
        std::thread::sleep(Duration::from_millis(300));
        let v = s.sample();
        let cpu = v["CurrentCpu"].as_f64().unwrap();
        assert!((0.0..=100.0).contains(&cpu));
        assert!(v["TotalRam"].as_u64().unwrap() > v["CurrentRamAvail"].as_u64().unwrap());
        assert!(!v["NameCpu"].as_str().unwrap().is_empty());
    }
}
