//! Listens to what Windows is playing (WASAPI loopback on the default output) and turns it into
//! 16 log-spaced frequency bands. Runs only while an audio effect is active.

use super::effects::AudioLevels;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT,
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, WAVEFORMATEX,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED};

const BANDS: usize = 16;
const LOWEST: f32 = 40.0;
const HIGHEST: f32 = 16_000.0;
/// Enough samples to tell 50 Hz from 70 Hz; used for the low bands.
const LONG: usize = 4096;
/// Quick to react; used for the high bands and for the bass pulse.
const SHORT: usize = 1024;

pub fn spawn(levels: Arc<Mutex<AudioLevels>>, on: Arc<AtomicBool>) {
    thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        loop {
            if !on.load(Ordering::Relaxed) {
                *levels.lock() = AudioLevels::default();
                thread::sleep(Duration::from_millis(100));
                continue;
            }
            // comes back when it is no longer wanted or Windows plays through another device
            if let Err(e) = unsafe { capture(&levels, &on) } {
                log::warn!("audio capture: {e}");
                *levels.lock() = AudioLevels::default();
                thread::sleep(Duration::from_secs(1));
            }
        }
    });
}

unsafe fn id_of(dev: &IMMDevice) -> Option<String> {
    let p = dev.GetId().ok()?;
    let id = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as *const _));
    id
}

struct Format(*mut WAVEFORMATEX);

impl Drop for Format {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0 as *const _)) };
    }
}

unsafe fn capture(levels: &Mutex<AudioLevels>, on: &AtomicBool) -> windows::core::Result<()> {
    let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let dev = en.GetDefaultAudioEndpoint(eRender, eConsole)?;
    let id = id_of(&dev);
    let client: IAudioClient = dev.Activate(CLSCTX_ALL, None)?;
    let fmt = Format(client.GetMixFormat()?);
    let channels = (*fmt.0).nChannels.max(1) as usize;
    let rate = (*fmt.0).nSamplesPerSec as f32;
    let bits = (*fmt.0).wBitsPerSample;
    client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 1_000_000, 0, fmt.0, None)?;
    let cap: IAudioCaptureClient = client.GetService()?;
    client.Start()?;
    let mut an = Analyzer::new(rate);
    let (mut last, mut heard, mut checked) = (Instant::now(), Instant::now(), Instant::now());
    while on.load(Ordering::Relaxed) {
        thread::sleep(Duration::from_millis(12));
        if checked.elapsed() > Duration::from_secs(1) {
            checked = Instant::now();
            // headphones plugged in, another output chosen: the old device would only go silent
            if en.GetDefaultAudioEndpoint(eRender, eConsole).ok().and_then(|d| id_of(&d)) != id {
                break;
            }
        }
        while cap.GetNextPacketSize()? > 0 {
            let mut data: *mut u8 = std::ptr::null_mut();
            let (mut frames, mut flags) = (0u32, 0u32);
            cap.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || bits != 32 || data.is_null() {
                an.silence(frames as usize);
            } else {
                for f in std::slice::from_raw_parts(data as *const f32, frames as usize * channels).chunks_exact(channels) {
                    an.push(f.iter().sum::<f32>() / channels as f32);
                }
            }
            cap.ReleaseBuffer(frames)?;
            heard = Instant::now();
        }
        let dt = last.elapsed().as_secs_f32();
        last = Instant::now();
        // nothing plays at all: Windows sends no packets, not even silent ones
        if heard.elapsed() > Duration::from_millis(60) {
            an.silence((dt * rate) as usize);
        }
        *levels.lock() = an.levels(dt);
    }
    let _ = client.Stop();
    Ok(())
}

/// Turns samples into levels. Knows nothing about Windows, so it can be tested with any signal.
struct Analyzer {
    rate: f32,
    ring: Vec<f32>,
    pos: usize,
    long: Fft,
    short: Fft,
    peak: f32,
    peaks: [f32; BANDS],
    bass_peak: f32,
    smooth: [f32; BANDS],
    bass: f32,
}

/// Quieter than this (about -80 dB) counts as silence instead of being turned up. Players that are
/// turned down still come out well above it.
const FLOOR: f32 = 4e-5;

fn band_edge(b: usize) -> f32 {
    LOWEST * (HIGHEST / LOWEST).powf(b as f32 / BANDS as f32)
}

impl Analyzer {
    fn new(rate: f32) -> Self {
        Analyzer { rate, ring: vec![0.0; LONG], pos: 0, long: Fft::new(LONG), short: Fft::new(SHORT), peak: FLOOR, peaks: [FLOOR; BANDS], bass_peak: FLOOR, smooth: [0.0; BANDS], bass: 0.0 }
    }

    fn push(&mut self, v: f32) {
        self.ring[self.pos] = v;
        self.pos = (self.pos + 1) % LONG;
    }

    fn silence(&mut self, n: usize) {
        for _ in 0..n.min(LONG) {
            self.push(0.0);
        }
    }

    /// Loudness of each band before any scaling to the music.
    fn raw(&mut self) -> ([f32; BANDS], f32) {
        self.long.run(&self.ring, self.pos);
        self.short.run(&self.ring, self.pos);
        let mut out = [0f32; BANDS];
        for (b, v) in out.iter_mut().enumerate() {
            let (lo, hi) = (band_edge(b), band_edge(b + 1));
            let fft = if hi < 800.0 { &self.long } else { &self.short };
            // music gets quieter towards the treble; without this the right side would stay dark
            *v = fft.loudness(lo, hi, self.rate) * ((lo * hi).sqrt() / 1000.0).powf(0.25);
        }
        (out, self.short.loudness(LOWEST, 140.0, self.rate))
    }

    fn levels(&mut self, dt: f32) -> AudioLevels {
        let (raw, bass) = self.raw();
        let fall = (-0.4 * dt).exp();
        self.peak = (self.peak * fall).max(raw.iter().fold(0.0, |a, v| a.max(*v))).max(FLOOR);
        // a track without bass must not have its faintest rumble turned into full pulses
        self.bass_peak = (self.bass_peak * fall).max(bass).max(self.peak * 0.25);
        let release = (-dt / 0.06).exp();
        let ease = |old: f32, v: f32| if v > old { v } else { v + (old - v) * release };
        let mut out = AudioLevels::default();
        let slow = (-0.1 * dt).exp();
        for b in 0..BANDS {
            // measured halfway against the whole sound and halfway against the band's own past:
            // the shape of the music stays, and a band that is always weak still moves
            self.peaks[b] = (self.peaks[b] * slow).max(raw[b]).max(self.peak * 0.05);
            let full = (self.peak * self.peaks[b]).sqrt();
            self.smooth[b] = ease(self.smooth[b], (raw[b] / full).clamp(0.0, 1.0).powf(0.6));
            out.bands[b] = self.smooth[b];
        }
        self.bass = ease(self.bass, (bass / self.bass_peak).sqrt().clamp(0.0, 1.0));
        out.bass = self.bass;
        out.level = self.smooth.iter().sum::<f32>() / BANDS as f32 * 1.6;
        out
    }
}

/// Fixed-size FFT of the latest samples, with everything that never changes worked out once.
struct Fft {
    window: Vec<f32>,
    cos: Vec<f32>,
    sin: Vec<f32>,
    re: Vec<f32>,
    im: Vec<f32>,
}

impl Fft {
    fn new(n: usize) -> Self {
        let turn = |i: usize| std::f32::consts::TAU * i as f32 / n as f32;
        Fft {
            window: (0..n).map(|i| 0.5 - 0.5 * turn(i).cos()).collect(),
            cos: (0..n / 2).map(|i| turn(i).cos()).collect(),
            sin: (0..n / 2).map(|i| -turn(i).sin()).collect(),
            re: vec![0.0; n],
            im: vec![0.0; n],
        }
    }

    /// `pos` is where the oldest sample of `ring` is.
    fn run(&mut self, ring: &[f32], pos: usize) {
        let n = self.window.len();
        let start = pos + ring.len() - n;
        for i in 0..n {
            self.re[i] = ring[(start + i) % ring.len()] * self.window[i];
            self.im[i] = 0.0;
        }
        self.transform();
    }

    /// In-place iterative radix-2 (the length is a power of two).
    fn transform(&mut self) {
        let (re, im) = (&mut self.re, &mut self.im);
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
            let step = n / len;
            for start in (0..n).step_by(len) {
                for k in 0..len / 2 {
                    let (wr, wi) = (self.cos[k * step], self.sin[k * step]);
                    let (a, b) = (start + k, start + k + len / 2);
                    let (xr, xi) = (re[b] * wr - im[b] * wi, re[b] * wi + im[b] * wr);
                    (re[b], im[b]) = (re[a] - xr, im[a] - xi);
                    re[a] += xr;
                    im[a] += xi;
                }
            }
            len <<= 1;
        }
    }

    /// Loudness between two frequencies. Bins on the border count for the part that is inside.
    fn loudness(&self, lo: f32, hi: f32, rate: f32) -> f32 {
        let n = self.re.len();
        let bin = rate / n as f32;
        let last = ((hi / bin + 0.5) as usize).min(n / 2 - 1);
        let mut sum = 0.0;
        for i in ((lo / bin + 0.5) as usize).max(1)..=last {
            let (from, to) = ((i as f32 - 0.5) * bin, (i as f32 + 0.5) * bin);
            let inside = ((hi.min(to) - lo.max(from)) / bin).clamp(0.0, 1.0);
            sum += (self.re[i] * self.re[i] + self.im[i] * self.im[i]) * inside;
        }
        sum.sqrt() / n as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    /// Play a signal for a second in 12 ms steps and return the last levels.
    fn play(an: &mut Analyzer, secs: f32, signal: impl Fn(f32) -> f32) -> AudioLevels {
        let step = (RATE * 0.012) as usize;
        let mut out = AudioLevels::default();
        for f in 0..(secs / 0.012) as usize {
            for i in 0..step {
                an.push(signal((f * step + i) as f32 / RATE));
            }
            out = an.levels(0.012);
        }
        out
    }
    fn sine(hz: f32) -> impl Fn(f32) -> f32 {
        move |t| (std::f32::consts::TAU * hz * t).sin() * 0.3
    }
    fn loudest(l: &AudioLevels) -> usize {
        l.bands.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0
    }

    #[test]
    fn fft_finds_a_sine() {
        for n in [SHORT, LONG] {
            let mut f = Fft::new(n);
            let ring: Vec<f32> = (0..n).map(|i| (std::f32::consts::TAU * 64.0 * i as f32 / n as f32).sin()).collect();
            f.run(&ring, 0);
            let peak = (0..n / 2).max_by(|a, b| (f.re[*a].hypot(f.im[*a])).total_cmp(&f.re[*b].hypot(f.im[*b]))).unwrap();
            assert_eq!(peak, 64);
        }
    }

    /// Every band answers to its own frequency. The two lowest used to be one and the same.
    #[test]
    fn every_band_has_its_own_tone() {
        for b in 0..BANDS {
            let hz = (band_edge(b) * band_edge(b + 1)).sqrt();
            let l = play(&mut Analyzer::new(RATE), 0.6, sine(hz));
            assert_eq!(loudest(&l), b, "{hz:.0} Hz: {:?}", l.bands);
        }
        let low = play(&mut Analyzer::new(RATE), 0.6, sine(48.0));
        assert!(low.bands[0] - low.bands[1] > 0.2 && low.bands[2] < 0.3, "{:?}", low.bands);
    }

    #[test]
    fn silence_is_dark_even_after_loud_music() {
        let mut an = Analyzer::new(RATE);
        assert!(play(&mut an, 0.5, sine(100.0)).bass > 0.9);
        let l = play(&mut an, 1.0, |_| 0.0);
        assert!(l.level < 0.02 && l.bass < 0.02, "{} {}", l.level, l.bass);
        // music from a player that is turned far down is still music
        assert!(play(&mut Analyzer::new(RATE), 0.6, |t| sine(100.0)(t) * 0.003).bands[2] > 0.9);
        // hiss far below anything audible stays dark too
        let hiss = play(&mut an, 8.0, |t| ((t * 91_237.0).sin() * 43_758.55).fract() * 2e-5);
        assert!(hiss.level < 0.5, "{}", hiss.level);
    }

    #[test]
    fn treble_alone_makes_no_bass_pulse() {
        let l = play(&mut Analyzer::new(RATE), 0.6, sine(4000.0));
        assert!(l.bass < 0.15, "{}", l.bass);
    }

    /// `cargo test --lib hears_this_pc -- --ignored --nocapture`
    #[test]
    #[ignore = "listens to what this PC plays"]
    fn hears_this_pc() {
        let (levels, on) = (Arc::new(Mutex::new(AudioLevels::default())), Arc::new(AtomicBool::new(true)));
        spawn(levels.clone(), on.clone());
        for _ in 0..12 {
            thread::sleep(Duration::from_millis(400));
            let l = levels.lock().clone();
            println!("level {:.2} bass {:.2} {:.2?}", l.level, l.bass, l.bands);
        }
        on.store(false, Ordering::Relaxed);
    }
}
