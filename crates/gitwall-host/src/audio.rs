//! Levels of the sound the PC is playing, for music-reactive wallpapers: what goes to the
//! speakers is captured (WASAPI loopback, nothing is recorded from a microphone), and split into
//! 128 bands from low to high, each mostly between 0 and 1, as Lively's `livelyAudioListener` has it.
//! It also reads and sets the PC's volume, for wallpapers the user allowed to.
use std::collections::VecDeque;
use std::f32::consts::PI;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::KernelStreaming::{KSDATAFORMAT_SUBTYPE_PCM, WAVE_FORMAT_EXTENSIBLE};
use windows::Win32::Media::Multimedia::{KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::core::Interface;

pub const BANDS: usize = 128;
/// Samples per analysis: about 43 ms at 48 kHz, fine enough to tell the low notes apart.
const SIZE: usize = 2048;

/// The volume of the speakers, from 0 to 1.
pub fn volume() -> Option<f32> {
    unsafe { endpoint()?.GetMasterVolumeLevelScalar().ok() }
}

/// Set the volume of the speakers to `level`, from 0 to 1.
pub fn set_volume(level: f32) {
    if let Some(endpoint) = endpoint() {
        let _ = unsafe { endpoint.SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null()) };
    }
}

fn endpoint() -> Option<IAudioEndpointVolume> {
    default_output().ok()
}

/// An interface of the default playback device, such as its volume or its audio client.
fn default_output<T: Interface>() -> windows::core::Result<T> {
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        devices.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)
    }
}

/// How the sound card's mix format stores one sample.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Sample {
    Float,
    Int16,
    Int32,
}

impl Sample {
    /// How to read samples of `format`, if gitwall can: from its tag, or the sub-format of a
    /// `WAVEFORMATEXTENSIBLE`, and only if a frame holds every channel's sample.
    ///
    /// # Safety
    /// `format` points to a `WAVEFORMATEX`, followed by the rest of a `WAVEFORMATEXTENSIBLE` when
    /// its tag says so, as `GetMixFormat` gives.
    unsafe fn of(format: *const WAVEFORMATEX) -> Option<Sample> {
        let f = unsafe { *format };
        let float = match u32::from(f.wFormatTag) {
            WAVE_FORMAT_IEEE_FLOAT => true,
            WAVE_FORMAT_PCM => false,
            WAVE_FORMAT_EXTENSIBLE if f.cbSize >= 22 => {
                let sub = unsafe { (*format.cast::<WAVEFORMATEXTENSIBLE>()).SubFormat };
                match sub {
                    KSDATAFORMAT_SUBTYPE_IEEE_FLOAT => true,
                    KSDATAFORMAT_SUBTYPE_PCM => false,
                    _ => return None,
                }
            }
            _ => return None,
        };
        let sample = match (float, f.wBitsPerSample) {
            (true, 32) => Sample::Float,
            (false, 16) => Sample::Int16,
            (false, 32) => Sample::Int32,
            _ => return None,
        };
        let channels = usize::from(f.nChannels);
        (channels > 0 && usize::from(f.nBlockAlign) >= channels * sample.size()).then_some(sample)
    }

    fn size(self) -> usize {
        if self == Sample::Int16 { 2 } else { 4 }
    }

    /// The sample at `data`, from -1 to 1.
    ///
    /// # Safety
    /// `data` points to `size()` readable bytes.
    unsafe fn read(self, data: *const u8) -> f32 {
        unsafe {
            match self {
                Sample::Float => data.cast::<f32>().read_unaligned(),
                Sample::Int16 => f32::from(data.cast::<i16>().read_unaligned()) / 32768.0,
                Sample::Int32 => data.cast::<i32>().read_unaligned() as f32 / 2_147_483_648.0,
            }
        }
    }
}

/// The default playback device, listened to.
pub struct Capture {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    channels: usize,
    sample: Sample,
    /// Bytes from one frame to the next.
    frame: usize,
    rate: f32,
    samples: VecDeque<f32>,
    levels: [f32; BANDS],
}

impl Capture {
    pub fn new() -> windows::core::Result<Capture> {
        unsafe {
            let client: IAudioClient = default_output()?;
            let format = client.GetMixFormat()?;
            let f = *format;
            let started = match Sample::of(format) {
                Some(sample) => client
                    .Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 1_000_000, 0, format, None)
                    .map(|()| sample),
                None => Err(windows::core::Error::new(
                    AUDCLNT_E_UNSUPPORTED_FORMAT,
                    "the sound card mixes in an unknown format",
                )),
            };
            CoTaskMemFree(Some(format as _));
            let sample = started?;
            let capture: IAudioCaptureClient = client.GetService()?;
            client.Start()?;
            Ok(Capture {
                client,
                capture,
                channels: f.nChannels as usize,
                sample,
                frame: f.nBlockAlign as usize,
                rate: f.nSamplesPerSec as f32,
                samples: VecDeque::from(vec![0.0; SIZE]),
                levels: [0.0; BANDS],
            })
        }
    }

    /// Take in what played since the last call and return the levels now. Fails when the
    /// device goes away, such as when headphones are unplugged.
    pub fn levels(&mut self) -> windows::core::Result<[f32; BANDS]> {
        let mut heard = false;
        unsafe {
            while self.capture.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                self.capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                for frame in 0..frames as usize {
                    let mut sum = 0.0;
                    if !silent {
                        for c in 0..self.channels {
                            // SAFETY: the buffer holds `frames` frames, each with every channel's sample.
                            sum += self.sample.read(data.add(frame * self.frame + c * self.sample.size()));
                        }
                    }
                    self.samples.push_back(sum / self.channels as f32);
                }
                self.capture.ReleaseBuffer(frames)?;
                heard = true;
            }
        }
        let excess = self.samples.len().saturating_sub(SIZE);
        self.samples.drain(..excess);
        let now = if heard { spectrum(self.samples.make_contiguous(), self.rate) } else { [0.0; BANDS] };
        // Rise at once, fall back gently, so the levels don't flicker.
        for (level, new) in self.levels.iter_mut().zip(now) {
            *level = if new > *level { new } else { *level * 0.85 + new * 0.15 };
        }
        Ok(self.levels)
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}

/// 128 bands spread evenly in pitch from 40 Hz to 16 kHz: 0 is quiet, 1 is a loud full-scale tone.
fn spectrum(samples: &[f32], rate: f32) -> [f32; BANDS] {
    let n = samples.len();
    let mut re: Vec<f32> = samples
        .iter()
        .enumerate()
        .map(|(i, s)| s * (0.5 - 0.5 * (2.0 * PI * i as f32 / (n - 1) as f32).cos()))
        .collect();
    let mut im = vec![0.0; n];
    fft(&mut re, &mut im);
    // A full-scale sine wave gives a magnitude of n/4 with the Hann window.
    let magnitude = |bin: usize| (re[bin].hypot(im[bin]) / (n as f32 / 4.0)).max(1e-9);
    let bin_of = |hz: f32| ((hz / rate * n as f32) as usize).clamp(1, n / 2 - 1);
    std::array::from_fn(|band| {
        let edge = |b: usize| 40.0 * (16000.0f32 / 40.0).powf(b as f32 / BANDS as f32);
        let (lo, hi) = (bin_of(edge(band)), bin_of(edge(band + 1)));
        let peak = (lo..=hi.max(lo)).map(magnitude).fold(0.0, f32::max);
        // -60 dB to 0 dB becomes 0 to 1.
        ((20.0 * peak.log10() + 60.0) / 60.0).max(0.0)
    })
}

/// In-place radix-2 FFT; the length must be a power of two.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = -2.0 * PI / len as f32;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (wr, wi) = ((angle * k as f32).cos(), (angle * k as f32).sin());
                let (a, b) = (start + k, start + k + len / 2);
                let (xr, xi) = (re[b] * wr - im[b] * wi, re[b] * wi + im[b] * wr);
                re[b] = re[a] - xr;
                im[b] = im[a] - xi;
                re[a] += xr;
                im[a] += xi;
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::GUID;

    #[test]
    fn reads_the_sample_formats_windows_mixes_in() {
        let of = |tag: u32, bits: u16, sub: GUID| {
            let format = WAVEFORMATEXTENSIBLE {
                Format: WAVEFORMATEX {
                    wFormatTag: tag as u16,
                    nChannels: 2,
                    nBlockAlign: 2 * bits / 8,
                    wBitsPerSample: bits,
                    cbSize: 22,
                    ..Default::default()
                },
                SubFormat: sub,
                ..Default::default()
            };
            unsafe { Sample::of(&raw const format.Format) }
        };
        let none = GUID::zeroed();
        assert_eq!(of(WAVE_FORMAT_IEEE_FLOAT, 32, none), Some(Sample::Float));
        assert_eq!(of(WAVE_FORMAT_PCM, 16, none), Some(Sample::Int16));
        assert_eq!(of(WAVE_FORMAT_EXTENSIBLE, 32, KSDATAFORMAT_SUBTYPE_IEEE_FLOAT), Some(Sample::Float));
        assert_eq!(of(WAVE_FORMAT_EXTENSIBLE, 32, KSDATAFORMAT_SUBTYPE_PCM), Some(Sample::Int32));
        assert_eq!(of(WAVE_FORMAT_EXTENSIBLE, 16, KSDATAFORMAT_SUBTYPE_PCM), Some(Sample::Int16));
        assert_eq!(of(WAVE_FORMAT_PCM, 8, none), None, "8-bit samples would be read past the buffer");
        assert_eq!(of(WAVE_FORMAT_EXTENSIBLE, 24, KSDATAFORMAT_SUBTYPE_PCM), None);
        assert_eq!(of(WAVE_FORMAT_EXTENSIBLE, 32, none), None);
        let short = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_IEEE_FLOAT as u16,
            nChannels: 2,
            nBlockAlign: 4,
            wBitsPerSample: 32,
            ..Default::default()
        };
        assert_eq!(unsafe { Sample::of(&short) }, None, "a frame must hold every channel's sample");
        unsafe {
            assert_eq!(Sample::Float.read(0.25f32.to_le_bytes().as_ptr()), 0.25);
            assert_eq!(Sample::Int16.read((-16384i16).to_le_bytes().as_ptr()), -0.5);
            assert_eq!(Sample::Int32.read(i32::MIN.to_le_bytes().as_ptr()), -1.0);
        }
    }

    #[test]
    fn a_tone_lights_its_own_band() {
        let rate = 48000.0;
        let tone: Vec<f32> = (0..SIZE).map(|i| (2.0 * PI * 1000.0 * i as f32 / rate).sin()).collect();
        let levels = spectrum(&tone, rate);
        let loudest = (0..BANDS).max_by(|&a, &b| levels[a].total_cmp(&levels[b])).unwrap();
        let band_hz = 40.0 * (16000.0f32 / 40.0).powf(loudest as f32 / BANDS as f32);
        assert!((700.0..1100.0).contains(&band_hz), "1 kHz landed in the {band_hz} Hz band");
        assert!(levels[loudest] > 0.9 && levels[0] < 0.4 && levels[BANDS - 1] < 0.4, "{levels:?}");
        assert_eq!(spectrum(&[0.0; SIZE], rate), [0.0; BANDS]);
    }
}
