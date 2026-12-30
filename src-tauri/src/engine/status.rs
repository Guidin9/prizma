//! Small lights on top of any live scene: a volume bar on the number row while the volume
//! changes, a red M while the microphone is muted in Windows, a white Caps Lock while it is on.

use super::effects::Rgb;
use crate::layout::Layout;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eCapture, eConsole, eRender, EDataFlow, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL};

/// Which of the lights the user switched on.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(default)]
pub struct StatusPrefs {
    pub volume: bool,
    pub mic: bool,
    pub caps: bool,
}

impl StatusPrefs {
    pub fn any(&self) -> bool {
        self.volume || self.mic || self.caps
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Status {
    /// level 0..1, muted, and when it last changed
    pub volume: Option<(f32, bool, Instant)>,
    pub mic_muted: bool,
    pub caps: bool,
}

const ROW: [&str; 12] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "-", "="];
const SHOW: f32 = 1.6;
const FADE: f32 = 0.35;

/// Paint the lights over a finished frame.
pub fn overlay(st: &Status, want: StatusPrefs, now: Instant, layout: &Layout, out: &mut [Rgb]) {
    let mut set = |id: &str, c: Rgb, a: f32| {
        if let Some(i) = layout.keys.iter().position(|k| k.ansi == id) {
            for ch in 0..3 {
                out[i][ch] += (c[ch] - out[i][ch]) * a;
            }
        }
    };
    if let (true, Some((level, muted, at))) = (want.volume, st.volume) {
        let a = ((SHOW - now.saturating_duration_since(at).as_secs_f32()) / FADE).clamp(0.0, 1.0);
        if a > 0.0 {
            for (i, id) in ROW.iter().enumerate() {
                let lit = (level * ROW.len() as f32 - i as f32).clamp(0.0, 1.0);
                let c = if muted { [120.0, 0.0, 0.0] } else { [10.0 + 245.0 * lit; 3] };
                set(id, c, a);
            }
        }
    }
    if want.mic && st.mic_muted {
        set("M", [255.0, 0.0, 0.0], 1.0);
    }
    if want.caps && st.caps {
        set("CapsLock", [255.0; 3], 1.0);
    }
}

fn endpoint(flow: EDataFlow) -> Option<IAudioEndpointVolume> {
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        en.GetDefaultAudioEndpoint(flow, eConsole).ok()?.Activate(CLSCTX_ALL, None).ok()
    }
}

/// Looks ten times a second, only while `on` (a live scene runs and a light is switched on).
pub fn spawn(out: Arc<Mutex<Status>>, on: Arc<AtomicBool>) {
    thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut dev: Option<(Option<IAudioEndpointVolume>, Option<IAudioEndpointVolume>, Instant)> = None;
        let mut last: Option<(f32, bool)> = None;
        loop {
            if !on.load(Ordering::Relaxed) {
                if last.is_some() || dev.is_some() {
                    (dev, last) = (None, None);
                    *out.lock() = Status::default();
                }
                thread::sleep(Duration::from_millis(250));
                continue;
            }
            // asked again now and then: the default device may be another one by now
            let fresh = match &dev {
                Some((_, _, at)) => at.elapsed() > Duration::from_secs(3),
                None => true,
            };
            if fresh {
                dev = Some((endpoint(eRender), endpoint(eCapture), Instant::now()));
            }
            let (speaker, mic, _) = dev.as_ref().unwrap();
            let volume = speaker.as_ref().and_then(|v| unsafe { Some((v.GetMasterVolumeLevelScalar().ok()?, v.GetMute().ok()?.as_bool())) });
            {
                let mut s = out.lock();
                s.mic_muted = mic.as_ref().and_then(|m| unsafe { m.GetMute().ok() }).is_some_and(|m| m.as_bool());
                s.caps = unsafe { GetKeyState(VK_CAPITAL.0 as i32) } & 1 != 0;
                if let Some(v) = volume {
                    // the first look only learns the level; the bar is for changes
                    if last.is_some_and(|l| (l.0 - v.0).abs() > 0.001 || l.1 != v.1) {
                        s.volume = Some((v.0, v.1, Instant::now()));
                    }
                    last = Some(v);
                }
            }
            thread::sleep(Duration::from_millis(100));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(st: Status, want: StatusPrefs, after: f32) -> (Layout, Vec<Rgb>) {
        let layout = crate::layout::load(crate::k617::LAYOUTS_JSON, "tr_iso").unwrap();
        let mut out = vec![[0.0, 0.0, 200.0]; layout.keys.len()];
        let now = st.volume.map_or(Instant::now(), |v| v.2) + Duration::from_secs_f32(after);
        overlay(&st, want, now, &layout, &mut out);
        (layout, out)
    }
    fn at(f: &(Layout, Vec<Rgb>), id: &str) -> Rgb {
        f.1[f.0.keys.iter().position(|k| k.ansi == id).unwrap()]
    }
    const ALL: StatusPrefs = StatusPrefs { volume: true, mic: true, caps: true };

    #[test]
    fn volume_bar_shows_and_goes() {
        let st = Status { volume: Some((0.5, false, Instant::now())), ..Default::default() };
        let f = frame(st, ALL, 0.1);
        assert_eq!(at(&f, "3"), [255.0; 3]);
        assert!(at(&f, "9")[0] < 20.0);
        assert_eq!(at(&f, "Q"), [0.0, 0.0, 200.0]);
        assert_eq!(at(&frame(st, ALL, 2.0), "3"), [0.0, 0.0, 200.0]);
        assert_eq!(at(&frame(st, StatusPrefs::default(), 0.1), "3"), [0.0, 0.0, 200.0]);
    }

    #[test]
    fn mic_and_caps_only_when_wanted() {
        let st = Status { mic_muted: true, caps: true, ..Default::default() };
        let f = frame(st, ALL, 0.0);
        assert_eq!((at(&f, "M"), at(&f, "CapsLock")), ([255.0, 0.0, 0.0], [255.0; 3]));
        let f = frame(st, StatusPrefs { caps: true, ..Default::default() }, 0.0);
        assert_eq!(at(&f, "M"), [0.0, 0.0, 200.0]);
    }

    /// `cargo test --lib status_of_this_pc -- --ignored --nocapture`
    #[test]
    #[ignore = "reads this PC's volume"]
    fn status_of_this_pc() {
        let (out, on) = (Arc::new(Mutex::new(Status::default())), Arc::new(AtomicBool::new(true)));
        spawn(out.clone(), on);
        thread::sleep(Duration::from_millis(700));
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        println!("{:?}, speaker {:?}, microphone found: {}", *out.lock(), endpoint(eRender).and_then(|v| unsafe { v.GetMasterVolumeLevelScalar().ok() }), endpoint(eCapture).is_some());
    }
}
