//! Live lighting engine: renders a layered scene of software effects and either only previews it
//! (frames go to the window) or streams it to the keyboard as volatile per-key frames.

pub mod audio;
pub mod effects;
pub mod input;
pub mod layers;
pub mod screen;
pub mod status;
pub mod thumbs;

use crate::colour;
use crate::k617::hid::{PERKEY_HEADER, PERKEY_LEN};
use crate::layout::Layout;
use crate::sys::Meters;
use effects::{AudioLevels, Inputs, Rgb, ScreenGrid};
use layers::{Scene, SceneState};
use parking_lot::{Condvar, Mutex};
use serde::Serialize;
use status::{Status, StatusPrefs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Off,
    Preview,
    Live,
}

/// A key that is down. `vk` 0 is Fn, which only the keyboard itself reports.
struct Held {
    key: usize,
    sc: u16,
    vk: u16,
    since: Instant,
}

pub struct Shared {
    pub scene: Option<Arc<Scene>>,
    /// shown instead of `scene` while Prizma follows a program or the clock
    pub over: Option<Arc<Scene>>,
    /// counts up when another scene takes the place of the current one: the light fades over
    pub cuts: u32,
    pub mode: Mode,
    pub layout: Arc<Layout>,
    pub lock: bool,
    pub visible: bool,
    /// overall brightness of what is sent to the keyboard, 0..1
    pub master: f32,
    /// fade the keyboard to black (nobody there, or switched off)
    pub dark: bool,
    pub status: StatusPrefs,
    /// steps between two LED levels by switching between them quickly
    pub fine: bool,
    /// keys pressed since the last frame
    presses: Vec<usize>,
    held: Vec<Held>,
}

/// What the patched firmware writes to the Fn LED while Fn lock (profile 1) is on.
const FN_LOCK_WHITE: [u8; 3] = [255, 255, 255];
/// How long one scene takes to turn into another, in seconds.
const FADE: f32 = 0.35;
/// Effects count time in f32, which gets coarse after a day or two: start over long before that.
const CLOCK_MAX: f32 = 2.0 * 3600.0;

pub type Frame = [u8; PERKEY_LEN];
pub type SendFrame = Box<dyn Fn(&Frame) -> anyhow::Result<()> + Send>;
pub type EmitFrame = Box<dyn Fn(&[[u8; 3]]) + Send>;
pub type EmitError = Box<dyn Fn(String) + Send>;

pub struct Engine {
    pub shared: Mutex<Shared>,
    /// something happened that a resting engine should not sleep through
    wake: Condvar,
    audio_on: Arc<AtomicBool>,
    screen_on: Arc<AtomicBool>,
    meters_on: Arc<AtomicBool>,
    status_on: Arc<AtomicBool>,
    keys_on: AtomicBool,
    audio: Arc<Mutex<AudioLevels>>,
    screen: Arc<Mutex<ScreenGrid>>,
    meters: Arc<Mutex<Meters>>,
    status: Arc<Mutex<Status>>,
}

impl Engine {
    pub fn new(layout: Layout) -> Arc<Self> {
        let e = Arc::new(Self {
            shared: Mutex::new(Shared {
                scene: None,
                over: None,
                cuts: 0,
                mode: Mode::Off,
                layout: Arc::new(layout),
                lock: false,
                visible: true,
                master: 1.0,
                dark: false,
                status: StatusPrefs::default(),
                fine: false,
                presses: Vec::new(),
                held: Vec::new(),
            }),
            wake: Condvar::new(),
            audio_on: Default::default(),
            screen_on: Default::default(),
            meters_on: Default::default(),
            status_on: Default::default(),
            keys_on: AtomicBool::new(false),
            audio: Default::default(),
            screen: Default::default(),
            meters: Default::default(),
            status: Default::default(),
        });
        audio::spawn(e.audio.clone(), e.audio_on.clone());
        screen::spawn(e.screen.clone(), e.screen_on.clone());
        status::spawn(e.status.clone(), e.status_on.clone());
        crate::sys::spawn_meters(e.meters.clone(), e.meters_on.clone());
        let me = Arc::downgrade(&e);
        input::listen(move |sc, vk, down| {
            if let Some(e) = me.upgrade() {
                e.key(sc, vk, down);
            }
        });
        e
    }

    /// Change what is shown, at once even if the engine is resting.
    pub fn change<T>(&self, f: impl FnOnce(&mut Shared) -> T) -> T {
        let r = f(&mut self.shared.lock());
        self.wake.notify_all();
        r
    }

    fn key(&self, sc: u16, vk: u16, down: bool) {
        self.change(|s| {
            if !down {
                s.held.retain(|h| h.sc != sc);
            } else if let Some(key) = s.layout.keys.iter().position(|k| crate::layout::scancodes(&k.ansi).contains(&sc)) {
                s.down(Held { key, sc, vk, since: Instant::now() });
            }
        });
    }

    /// Fn never reaches Windows; the keyboard reports it on its own channel.
    pub fn fn_key(&self, down: bool) {
        self.change(|s| {
            s.held.retain(|h| h.vk != 0);
            if let (true, Some(key)) = (down, s.layout.keys.iter().position(|k| k.ansi == "Fn")) {
                s.down(Held { key, sc: 0, vk: 0, since: Instant::now() });
            }
        });
    }

    /// Run only the inputs the visible layers need: each costs something, and the key listener
    /// has no business in the system otherwise.
    fn use_inputs(&self, scene: Option<&Scene>, status: bool) {
        let any = |list: &[&str]| scene.is_some_and(|s| s.kinds().any(|k| list.contains(&k)));
        self.audio_on.store(any(effects::AUDIO), Ordering::Relaxed);
        self.screen_on.store(any(effects::SCREEN), Ordering::Relaxed);
        self.meters_on.store(any(effects::METERS), Ordering::Relaxed);
        self.status_on.store(status, Ordering::Relaxed);
        let keys = any(effects::REACTIVE);
        if self.keys_on.swap(keys, Ordering::Relaxed) != keys {
            input::set(keys);
            if !keys {
                self.shared.lock().held.clear();
            }
        }
    }

    /// Keys that were let go where the listener could not see it (lock screen, admin prompt).
    fn drop_stuck_keys(&self) {
        self.shared.lock().held.retain(|h| {
            // Windows takes note of a key only after the listener has seen it
            let down = h.vk == 0 || h.since.elapsed() < Duration::from_millis(100) || input::still_down(h.vk);
            if !down {
                input::forget(h.sc);
            }
            down
        });
    }

    pub fn spawn(self: &Arc<Self>, send: SendFrame, emit: EmitFrame, on_error: EmitError) {
        let me = self.clone();
        thread::spawn(move || {
            let mut clock = Instant::now();
            let mut painter = Painter::default();
            painter.forget(me.shared.lock().master);
            let mut sent: Option<(Frame, Instant)> = None;
            let mut told: Option<(Vec<[u8; 3]>, Instant)> = None;
            let mut checked = Instant::now();
            loop {
                let start = Instant::now();
                let want = me.shared.lock().take_want();
                let live = want.mode == Mode::Live;
                let drawing = live || (want.mode == Mode::Preview && want.visible);
                let Some(scene) = want.scene.clone().filter(|_| drawing) else {
                    me.use_inputs(None, false);
                    timer::set(false);
                    painter.forget(want.level);
                    (sent, told) = (None, None);
                    let mut s = me.shared.lock();
                    if s.mode == Mode::Off || !s.visible {
                        me.wake.wait_for(&mut s, Duration::from_millis(250));
                    } else {
                        drop(s);
                        thread::sleep(Duration::from_millis(30));
                    }
                    continue;
                };
                me.use_inputs(Some(&scene), live && want.status.any());
                if checked.elapsed() > Duration::from_millis(300) {
                    checked = Instant::now();
                    me.drop_stuck_keys();
                }
                if clock.elapsed().as_secs_f32() > CLOCK_MAX {
                    clock = Instant::now();
                    painter.rewind();
                }
                let t = clock.elapsed().as_secs_f32();
                let light = {
                    let (audio, screen, meters, status) = (me.audio.lock().clone(), me.screen.lock().clone(), *me.meters.lock(), *me.status.lock());
                    painter.paint(&want, &scene, t, &audio, &screen, meters, &status)
                };

                if !live {
                    sent = None;
                } else if sent.as_ref().is_none_or(|(f, at)| *f != light.frame || at.elapsed() >= Duration::from_millis(250)) {
                    // the keyboard keeps the last frame, so the same one again is only sent now and
                    // then, to take the keys back after a shortcut on the keyboard
                    if let Err(e) = send(&light.frame) {
                        me.shared.lock().mode = Mode::Preview;
                        log::warn!("frame not sent: {e}");
                        on_error(format!("could not send a frame to the keyboard: {e}"));
                    }
                    sent = Some((light.frame, start));
                }
                if want.visible {
                    let due = match &told {
                        // half the keyboard's rate is plenty for the window
                        Some((k, at)) => at.elapsed() >= Duration::from_millis(if *k != light.keys { 30 } else { 400 }),
                        None => true,
                    };
                    if due {
                        emit(&light.keys);
                        told = Some((light.keys, start));
                    }
                } else {
                    told = None;
                }

                timer::set(live && !light.resting);
                let budget = match (light.resting, live) {
                    (true, _) => Duration::from_millis(if want.visible { 100 } else { 250 }),
                    (_, true) => Duration::from_micros(16_667),
                    _ => Duration::from_micros(33_333),
                };
                if let Some(rest) = budget.checked_sub(start.elapsed()) {
                    if light.resting {
                        let mut s = me.shared.lock();
                        if s.presses.is_empty() {
                            me.wake.wait_for(&mut s, rest);
                        }
                    } else {
                        thread::sleep(rest);
                    }
                }
            }
        });
    }
}

impl Shared {
    fn down(&mut self, h: Held) {
        if self.mode != Mode::Off && self.presses.len() < 64 {
            self.presses.push(h.key);
        }
        self.held.retain(|x| x.sc != h.sc);
        self.held.push(h);
    }

    fn take_want(&mut self) -> Want {
        Want {
            scene: self.over.as_ref().or(self.scene.as_ref()).cloned(),
            cuts: self.cuts,
            mode: self.mode,
            layout: self.layout.clone(),
            lock: self.lock,
            visible: self.visible,
            level: if self.dark { 0.0 } else { self.master },
            status: self.status,
            fine: self.fine,
            presses: std::mem::take(&mut self.presses),
            held: self.held.iter().map(|h| h.key).collect(),
        }
    }
}

/// Everything the light of one moment depends on, copied out of `Shared`.
struct Want {
    scene: Option<Arc<Scene>>,
    cuts: u32,
    mode: Mode,
    layout: Arc<Layout>,
    lock: bool,
    visible: bool,
    level: f32,
    status: StatusPrefs,
    fine: bool,
    presses: Vec<usize>,
    held: Vec<usize>,
}

struct Light {
    /// for the keyboard: LED values
    frame: Frame,
    /// for the window: screen colours
    keys: Vec<[u8; 3]>,
    /// nothing moves and nothing will until something happens
    resting: bool,
}

/// Turns scenes into frames and remembers what it takes to go from one to the next.
#[derive(Default)]
struct Painter {
    st: SceneState,
    out: Vec<Rgb>,
    scene: Option<Arc<Scene>>,
    cuts: u32,
    /// the light that is being faded away, and since when
    from: Option<(Vec<Rgb>, f32)>,
    /// what was shown last, before brightness and status lights
    shown: Vec<Rgb>,
    level: f32,
    leds: Vec<[f32; 3]>,
    moved: f32,
    fine: colour::Fine,
}

impl Painter {
    /// Nothing is being shown: the next scene starts by itself, without a fade.
    fn forget(&mut self, level: f32) {
        *self = Painter { level, ..Default::default() };
    }

    /// The clock starts at zero again. The jump in the pattern is hidden by a fade.
    fn rewind(&mut self) {
        self.st.rewind();
        self.moved = 0.0;
        if !self.shown.is_empty() {
            self.from = Some((self.shown.clone(), 0.0));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint(&mut self, w: &Want, scene: &Arc<Scene>, t: f32, audio: &AudioLevels, screen: &ScreenGrid, meters: Meters, status: &Status) -> Light {
        let n = w.layout.keys.len();
        if let Some(old) = &self.scene {
            if !Arc::ptr_eq(old, scene) && (self.cuts != w.cuts || !old.same_stack(scene)) && self.shown.len() == n {
                self.from = Some((self.shown.clone(), t));
            }
        }
        (self.scene, self.cuts) = (Some(scene.clone()), w.cuts);

        let presses: Vec<(usize, f32)> = w.presses.iter().map(|i| (*i, t)).collect();
        let inp = Inputs { presses: &presses, held: &w.held, audio, screen, meters, span: (0.0, 1.0) };
        layers::render(scene, &w.layout, t, &inp, &mut self.st, &mut self.out);
        if let Some((from, since)) = &self.from {
            let u = ((t - since) / FADE).clamp(0.0, 1.0);
            if u >= 1.0 || from.len() != n {
                self.from = None;
            } else {
                let u = u * u * (3.0 - 2.0 * u);
                for (o, f) in self.out.iter_mut().zip(from) {
                    *o = [0, 1, 2].map(|c| f[c] + (o[c] - f[c]) * u);
                }
            }
        }
        self.shown.clone_from(&self.out);
        self.level += (w.level - self.level) * 0.1;
        if (w.level - self.level).abs() < 0.004 {
            self.level = w.level;
        }
        if w.mode == Mode::Live {
            status::overlay(status, w.status, Instant::now(), &w.layout, &mut self.out);
        }

        let fn_key = w.layout.keys.iter().position(|k| k.ansi == "Fn").filter(|_| w.lock);
        let mut keys: Vec<[u8; 3]> = self.out.iter().map(|c| c.map(|v| v.clamp(0.0, 255.0) as u8)).collect();
        if let Some(i) = fn_key {
            keys[i] = [255, 255, 255];
        }
        // the window shows screen colours; the LEDs need them corrected
        let leds: Vec<[f32; 3]> = self.out.iter().map(|c| colour::to_led_exact(c.map(|v| v * self.level))).collect();
        if leds.len() != self.leds.len() || leds.iter().zip(&self.leds).any(|(a, b)| (0..3).any(|c| (a[c] - b[c]).abs() > 0.002)) {
            self.moved = t;
        }
        self.leds = leds;
        let still = t - self.moved;
        let mut frame = [0u8; PERKEY_LEN];
        frame[..4].copy_from_slice(&PERKEY_HEADER);
        for (i, (k, led)) in w.layout.keys.iter().zip(&self.leds).enumerate() {
            // Exception: the Fn-lock white. The patched firmware paints the Fn LED FF FF FF itself
            // every ~30 ms while profile 1 is active, into the same buffer these frames fill;
            // sending a different (corrected) white made the key flicker between the two.
            let rgb = if fn_key == Some(i) && self.level > 0.0 {
                FN_LOCK_WHITE
            } else if w.fine && still < 0.3 {
                self.fine.step(i, *led)
            } else {
                led.map(|v| v.round() as u8)
            };
            for led in &k.leds {
                let o = 4 + led * 3;
                if o + 3 <= frame.len() {
                    frame[o..o + 3].copy_from_slice(&rgb);
                }
            }
        }
        let dark = self.level == 0.0 && w.level == 0.0;
        let quiet = scene.kinds().all(|k| effects::CALM.contains(&k));
        let resting = self.from.is_none() && self.level == w.level && (dark || (quiet && still > 0.5));
        Light { frame, keys, resting }
    }
}

/// 1 ms timer resolution while streaming so 60 fps pacing is smooth. It costs battery, so it is
/// given back as soon as the light stands still.
mod timer {
    use std::sync::atomic::{AtomicBool, Ordering};
    static ON: AtomicBool = AtomicBool::new(false);
    pub fn set(on: bool) {
        if ON.swap(on, Ordering::Relaxed) != on {
            unsafe {
                if on {
                    windows::Win32::Media::timeBeginPeriod(1);
                } else {
                    windows::Win32::Media::timeEndPeriod(1);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use effects::SwEffect;

    fn layout() -> Arc<Layout> {
        Arc::new(crate::layout::load(crate::k617::LAYOUTS_JSON, "tr_iso").unwrap())
    }
    fn solid(rgb: [u8; 3]) -> Arc<Scene> {
        Arc::new(Scene::single(SwEffect { colours: vec![rgb], ..Default::default() }))
    }
    fn want(layout: &Arc<Layout>, cuts: u32) -> Want {
        Want { scene: None, cuts, mode: Mode::Live, layout: layout.clone(), lock: false, visible: false, level: 1.0, status: StatusPrefs::default(), fine: false, presses: vec![], held: vec![] }
    }
    fn paint(p: &mut Painter, w: &Want, s: &Arc<Scene>, t: f32) -> Light {
        p.paint(w, s, t, &AudioLevels::default(), &ScreenGrid::default(), Meters::default(), &Status::default())
    }
    fn painter() -> Painter {
        Painter { level: 1.0, ..Default::default() }
    }

    #[test]
    fn another_scene_fades_in_and_edits_do_not() {
        let l = layout();
        let mut p = painter();
        let (red, blue) = (solid([255, 0, 0]), solid([0, 0, 255]));
        assert_eq!(paint(&mut p, &want(&l, 0), &red, 0.0).keys[0], [255, 0, 0]); // the first one at once
        assert_eq!(paint(&mut p, &want(&l, 0), &solid([250, 0, 0]), 0.1).keys[0], [250, 0, 0]); // an edit
        let start = paint(&mut p, &want(&l, 1), &blue, 0.2).keys[0];
        assert_eq!(start, [250, 0, 0]);
        let mid = paint(&mut p, &want(&l, 1), &blue, 0.2 + FADE / 2.0).keys[0];
        assert!(mid[0] > 90 && mid[2] > 90, "{mid:?}");
        assert_eq!(paint(&mut p, &want(&l, 1), &blue, 0.2 + FADE).keys[0], [0, 0, 255]);
        // another kind of effect fades by itself
        let wave = Arc::new(Scene::single(SwEffect { kind: "wave".into(), ..Default::default() }));
        assert_eq!(paint(&mut p, &want(&l, 1), &wave, 1.0).keys[0], [0, 0, 255]);
    }

    #[test]
    fn rests_only_when_nothing_moves() {
        let l = layout();
        let mut p = painter();
        let s = solid([255, 0, 0]);
        assert!(!paint(&mut p, &want(&l, 0), &s, 0.0).resting);
        let a = paint(&mut p, &want(&l, 0), &s, 0.7);
        assert!(a.resting);
        assert_eq!(a.frame, paint(&mut p, &want(&l, 0), &s, 0.8).frame);
        // an animation never rests, not even in a slow moment
        let wave = Arc::new(Scene::single(SwEffect { kind: "wave".into(), ..Default::default() }));
        for i in 0..200 {
            assert!(!paint(&mut p, &want(&l, 0), &wave, 1.0 + i as f32 / 60.0).resting);
        }
        // switched off, everything rests once it is black
        let off = Want { level: 0.0, ..want(&l, 0) };
        let mut last = paint(&mut p, &off, &wave, 5.0);
        for i in 0..200 {
            last = paint(&mut p, &off, &wave, 5.0 + i as f32 / 60.0);
        }
        assert!(last.resting && last.frame[4..].iter().all(|v| *v == 0));
    }

    #[test]
    fn a_held_key_stays_lit() {
        let l = layout();
        let mut p = painter();
        let trail = Arc::new(Scene::single(SwEffect { kind: "trail".into(), colours: vec![[255, 0, 0]], ..Default::default() }));
        let key = 20;
        paint(&mut p, &Want { presses: vec![key], held: vec![key], ..want(&l, 0) }, &trail, 0.0);
        let mut lit = 0;
        for i in 1..180 {
            lit = paint(&mut p, &Want { held: vec![key], ..want(&l, 0) }, &trail, i as f32 / 60.0).keys[key][0];
        }
        assert_eq!(lit, 255);
        for i in 180..300 {
            lit = paint(&mut p, &want(&l, 0), &trail, i as f32 / 60.0).keys[key][0];
        }
        assert_eq!(lit, 0);
    }

    /// The clock restarts every two hours; the light must not jump or go dark when it does.
    #[test]
    fn clock_restart_is_hidden() {
        let l = layout();
        let mut p = painter();
        let wave = Arc::new(Scene::single(SwEffect { kind: "wave".into(), ..Default::default() }));
        let before = paint(&mut p, &want(&l, 0), &wave, CLOCK_MAX).keys;
        p.rewind();
        assert_eq!(paint(&mut p, &want(&l, 0), &wave, 0.0).keys, before);
    }

    #[test]
    fn fn_lock_white_is_never_corrected() {
        let l = layout();
        let w = Want { lock: true, ..want(&l, 0) };
        let light = paint(&mut painter(), &w, &solid([0, 0, 0]), 0.0);
        let led = l.keys.iter().find(|k| k.ansi == "Fn").unwrap().leds[0];
        assert_eq!(light.frame[4 + led * 3..][..3], [255, 255, 255]);
    }

    /// What the thread sends: a still scene now and then, a key press at once.
    #[test]
    fn still_light_is_rarely_sent() {
        let e = Engine::new((*layout()).clone());
        let sent = Arc::new(Mutex::new(0));
        let count = sent.clone();
        e.change(|s| {
            s.visible = false;
            s.scene = Some(solid([255, 0, 0]));
            s.mode = Mode::Live;
        });
        e.spawn(Box::new(move |_| { *count.lock() += 1; Ok(()) }), Box::new(|_| {}), Box::new(|_| {}));
        thread::sleep(Duration::from_millis(1100));
        let first = std::mem::take(&mut *sent.lock());
        assert!((2..=9).contains(&first), "{first} frames in 1.1 s");
        e.change(|s| s.scene = Some(solid([0, 255, 0])));
        thread::sleep(Duration::from_millis(60));
        assert!(*sent.lock() >= 1, "a change must not wait");
    }
}
