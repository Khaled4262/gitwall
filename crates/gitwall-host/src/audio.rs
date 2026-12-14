//! Levels of the sound the PC is playing, for music-reactive wallpapers: what goes to the
//! speakers is captured (WASAPI loopback, nothing is recorded from a microphone), and split into
//! 128 bands from low to high, each mostly between 0 and 1, as Lively's `livelyAudioListener` has it.
use std::collections::VecDeque;
use std::f32::consts::PI;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};

pub const BANDS: usize = 128;
/// Samples per analysis: about 43 ms at 48 kHz, fine enough to tell the low notes apart.
const SIZE: usize = 2048;

/// The default playback device, listened to.
pub struct Capture {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    channels: usize,
    float: bool,
    rate: f32,
    samples: VecDeque<f32>,
    levels: [f32; BANDS],
}

impl Capture {
    pub fn new() -> windows::core::Result<Capture> {
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let client: IAudioClient =
                devices.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
            let format = client.GetMixFormat()?;
            let f = *format;
            // The shared mode mix format is 32-bit float on current Windows; 16-bit is handled too.
            let float = f.wBitsPerSample == 32;
            let started =
                client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 1_000_000, 0, format, None);
            CoTaskMemFree(Some(format as _));
            started?;
            let capture: IAudioCaptureClient = client.GetService()?;
            client.Start()?;
            Ok(Capture {
                client,
                capture,
                channels: f.nChannels.max(1) as usize,
                float,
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
                    for c in 0..self.channels {
                        let i = frame * self.channels + c;
                        sum += match (silent, self.float) {
                            (true, _) => 0.0,
                            (false, true) => *(data as *const f32).add(i),
                            (false, false) => *(data as *const i16).add(i) as f32 / 32768.0,
                        };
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
