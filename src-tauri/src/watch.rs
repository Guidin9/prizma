//! Watches the PC and changes the light by itself: dark when nobody is there or the user switched
//! the light off, and another scene while a chosen program is in front or at a chosen time.

use super::*;
use prefs::Prefs;

/// What the light does on its own right now, for the window.
#[derive(Serialize, Clone, Default, PartialEq)]
pub struct AutoState {
    /// "" (light on), "off" (the user), "screen" (switched off), "locked" or "idle"
    pub dark: &'static str,
    /// scene Prizma shows on its own; `None` = the user's light
    pub scene: Option<String>,
    /// because this program is in front, or until this minute of the day
    pub exe: Option<String>,
    pub until: Option<u16>,
}

#[derive(Default)]
pub struct Auto {
    pub prefs: Mutex<Prefs>,
    pub path: Option<PathBuf>,
    /// the user switched the light off (not kept across restarts)
    pub off: AtomicBool,
    /// saved scenes, as in `scenes.json`
    pub scenes: Mutex<Vec<SavedScene>>,
    /// reason (`Pick::key`) for the scene that is showing
    pub showing: Mutex<Option<String>>,
    /// reasons the user overrode by picking something else; until they no longer hold
    pub muted: Mutex<Vec<String>>,
    pub state: Mutex<AutoState>,
    /// the keyboard cannot show live scenes: the tray menu greys them out
    pub no_live: AtomicBool,
}

impl Auto {
    fn stop_showing(&self) -> Option<String> {
        let mut s = self.state.lock();
        (s.exe, s.until, s.scene) = (None, None, None);
        self.showing.lock().take()
    }

    /// The user chose a light by hand: that wins over "off", the program's scene and the clock.
    /// Call before changing the engine.
    pub fn user_took_over(&self, eng: &Engine) {
        self.off.store(false, Ordering::Relaxed);
        if let Some(why) = self.stop_showing() {
            self.muted.lock().push(why);
            eng.change(|s| {
                s.over = None;
                s.cuts += 1;
            });
        }
    }
}

/// Exists while a keyboard with its own effect is blacked out.
fn marker(auto: &Auto) -> Option<PathBuf> {
    auto.path.as_ref().map(|p| p.with_file_name("dark"))
}

fn mark(auto: &Auto, on: bool) {
    let Some(m) = marker(auto) else { return };
    let _ = if on { std::fs::write(m, "") } else { std::fs::remove_file(m) };
}

/// Quit gave the keyboard its effect back already.
pub fn clear_marker(auto: &Auto) {
    mark(auto, false);
}

fn dark_reason(p: &Prefs, off: bool, screen_off: bool, locked: bool, idle: u32) -> &'static str {
    if off {
        "off"
    } else if p.dark_with_screen && screen_off {
        "screen"
    } else if p.dark_on_lock && locked {
        "locked"
    } else if p.idle_min > 0 && idle >= p.idle_min * 60 {
        "idle"
    } else {
        ""
    }
}

/// Darken or relight a keyboard that runs its own effect. Black is sent as a per-key frame, which
/// the keyboard does not store; relighting applies the effect again. A keyboard without the per-key
/// channel gets its own "off" effect instead.
fn hw_dark(state: &Shared, eng: &Engine, keep: &Keep, auto: &Auto, dark: bool, reason: &str) {
    if dark {
        let now = with_dev(state, |dev| Ok((dev.has_perkey(), k617::current_effect(dev)?)));
        let Ok((perkey, e)) = now else { return };
        if e.id == effects::SELF_DEFINE || e.id == effects::OFF || (!perkey && reason != "off") {
            return;
        }
        {
            let mut d = state.lock();
            if d.quitting || eng.shared.lock().mode == Mode::Live {
                return;
            }
            d.last_hw = Some(e);
            d.hw_dark = true;
        }
        keep.touch(); // so the effect can be given back even after a crash
        mark(auto, true);
        let mut frame = [0u8; hid::PERKEY_LEN];
        frame[..4].copy_from_slice(&hid::PERKEY_HEADER);
        let sent = with_dev(state, |dev| if perkey { dev.send_perkey(&frame) } else { k617::apply_effect(dev, &HwEffect { id: effects::OFF, colour: None, ..e }) });
        if sent.is_err() {
            state.lock().hw_dark = false;
            mark(auto, false);
        }
    } else {
        mark(auto, false);
        let hw = {
            let mut d = state.lock();
            if !std::mem::take(&mut d.hw_dark) || d.quitting {
                return;
            }
            d.last_hw
        };
        let live = eng.shared.lock().mode == Mode::Live;
        if let (Some(hw), false) = (hw, live) {
            let _ = with_dev(state, |dev| k617::apply_effect(dev, &hw));
        }
    }
}

/// A scene Prizma wants to show on its own, and why.
#[derive(Clone, Debug, PartialEq)]
struct Pick {
    /// stays the same as long as the reason does
    key: String,
    scene: String,
    exe: Option<String>,
    until: Option<u16>,
}

/// Reasons that hold right now, the strongest first.
fn picks(p: &Prefs, front: Option<&str>, now: u16) -> Vec<Pick> {
    let program = front.and_then(|f| p.rule_for(f)).map(|r| Pick { key: format!("exe:{}", r.exe), scene: r.scene.clone(), exe: Some(r.exe.clone()), until: None });
    let time = p.times.iter().find(|t| t.covers(now)).map(|t| Pick { key: format!("time:{}-{}", t.from, t.to), scene: t.scene.clone(), exe: None, until: Some(t.to) });
    program.into_iter().chain(time).collect()
}

/// How long the scene of a program stays after leaving it, when the keyboard then gets its own
/// effect back. That is a write to the keyboard's memory, which switching windows back and forth
/// must not repeat all the time.
fn linger(since_last: Option<Duration>) -> Duration {
    Duration::from_secs(if since_last.is_some_and(|d| d < Duration::from_secs(60)) { 12 } else { 3 })
}

/// Follows the program in front and the clock.
#[derive(Default)]
struct Follow {
    /// program in front, and for how many looks already
    front: (Option<String>, u32),
    /// the last program that stayed in front
    settled: Option<String>,
    leaving: Option<Instant>,
    given_back: Option<Instant>,
}

impl Follow {
    fn look(&mut self, app: &AppHandle, state: &Shared, eng: &Engine, auto: &Auto, p: &Prefs) {
        // a program counts once it has been in front for a second, so alt-tab does not flicker
        let now = sys::foreground_exe();
        self.front = if now == self.front.0 { (now, self.front.1 + 1) } else { (now, 0) };
        if self.front.1 >= 2 && self.front.0.is_some() {
            self.settled.clone_from(&self.front.0);
        }
        let all = picks(p, self.settled.as_deref(), sys::minute_of_day());
        let want = {
            let mut m = auto.muted.lock();
            m.retain(|k| all.iter().any(|x| x.key == *k));
            let scenes = auto.scenes.lock();
            all.into_iter().filter(|x| !m.contains(&x.key)).find_map(|x| {
                let s = scenes.iter().find(|s| s.name == x.scene && !s.scene.layers.is_empty())?;
                Some((x, s.scene.clone()))
            })
        };
        let showing = auto.showing.lock().clone();
        match (want, showing) {
            (Some((x, scene)), shown) => {
                self.leaving = None;
                let same = shown.as_ref() == Some(&x.key) && eng.shared.lock().over.as_deref() == Some(&scene);
                if !same {
                    self.show(state, eng, auto, x, scene);
                } else if eng.shared.lock().mode != Mode::Live {
                    // a frame that failed to send dropped live mode; the scene should still run
                    eng.change(|s| s.mode = Mode::Live);
                }
            }
            (None, Some(_)) => {
                let own = !state.lock().want_live;
                let since = *self.leaving.get_or_insert_with(Instant::now);
                if !own || since.elapsed() >= linger(self.given_back.map(|t| t.elapsed())) {
                    self.leaving = None;
                    auto.stop_showing();
                    eng.change(|s| {
                        s.over = None;
                        s.cuts += 1;
                    });
                    if own {
                        self.given_back = Some(Instant::now());
                        let _ = stop_and_restore(state, eng);
                        let _ = app.emit("engine-mode", eng.shared.lock().mode);
                    }
                }
            }
            (None, None) => self.leaving = None,
        }
    }

    fn show(&self, state: &Shared, eng: &Engine, auto: &Auto, x: Pick, scene: Scene) {
        // the keyboard runs its own effect: remember it, it comes back afterwards
        if eng.shared.lock().mode != Mode::Live && !matches!(remember_hw(state), Ok(true)) {
            return;
        }
        let d = state.lock();
        if d.quitting {
            return;
        }
        let mut st = auto.state.lock();
        (st.exe, st.until, st.scene) = (x.exe, x.until, Some(x.scene));
        *auto.showing.lock() = Some(x.key);
        eng.change(|s| {
            s.over = Some(Arc::new(scene));
            s.cuts += 1;
            s.mode = Mode::Live;
        });
    }
}

pub fn spawn(app: AppHandle, state: Shared, eng: Arc<Engine>, keep: Arc<Keep>, auto: Arc<Auto>) {
    thread::spawn(move || {
        let mut was_dark = false;
        let mut told = AutoState::default();
        let mut follow = Follow::default();
        let mut recovered = false;
        loop {
            thread::sleep(Duration::from_millis(500));
            if state.lock().quitting {
                return;
            }
            let p = auto.prefs.lock().clone();
            let connected = keep.connected.load(Ordering::Relaxed);

            // Prizma went down while the keyboard was dark: give its effect back once. The keyboard
            // cannot tell (it keeps reporting its own effect), so a marker file does.
            if connected && !recovered {
                recovered = true;
                let (want, last) = {
                    let d = state.lock();
                    (d.want_live, d.last_hw)
                };
                if marker(&auto).is_some_and(|m| m.exists()) {
                    if let (false, Some(hw)) = (want, last) {
                        let _ = with_dev(&state, |dev| k617::apply_effect(dev, &hw));
                    }
                    mark(&auto, false);
                }
            }

            let mut reason = dark_reason(&p, auto.off.load(Ordering::Relaxed), sys::screen_off(), sys::locked(), sys::idle_secs());
            // without the per-key channel going dark is a write to the keyboard's memory: only when asked
            let no_live = state.lock().perkey == Some(false);
            if no_live && reason != "off" {
                reason = "";
            }
            if auto.no_live.swap(no_live, Ordering::Relaxed) != no_live {
                refresh_tray(&app);
            }
            let dark = !reason.is_empty();
            if eng.shared.lock().dark != dark {
                eng.change(|s| s.dark = dark);
            }
            if dark != was_dark {
                was_dark = dark;
                if eng.shared.lock().mode != Mode::Live || !dark {
                    hw_dark(&state, &eng, &keep, &auto, dark, reason);
                }
            }
            auto.state.lock().dark = reason;

            let busy = !p.rules.is_empty() || !p.times.is_empty() || auto.showing.lock().is_some();
            if !dark && connected && busy {
                follow.look(&app, &state, &eng, &auto, &p);
            }

            let cur = auto.state.lock().clone();
            if cur != told {
                let _ = app.emit("auto-state", cur.clone());
                refresh_tray(&app);
                told = cur;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_goes_before_the_clock() {
        use prefs::{Rule, TimeRule};
        let p = Prefs {
            rules: vec![Rule { exe: "game.exe".into(), scene: "Oyun".into() }],
            times: vec![TimeRule { from: 1320, to: 420, scene: "Gece".into() }],
            ..Default::default()
        };
        let names = |front, now| picks(&p, front, now).into_iter().map(|x| x.scene).collect::<Vec<_>>();
        assert_eq!(names(Some("game.exe"), 1400), ["Oyun", "Gece"]);
        assert_eq!(names(Some("other.exe"), 60), ["Gece"]);
        assert_eq!(names(Some("game.exe"), 700), ["Oyun"]);
        assert!(names(None, 700).is_empty());
        // the same evening keeps its key past midnight, so choosing by hand lasts until morning
        assert_eq!(picks(&p, None, 1430)[0].key, picks(&p, None, 10)[0].key);
    }

    #[test]
    fn quick_window_switching_waits_longer() {
        assert_eq!(linger(None), Duration::from_secs(3));
        assert_eq!(linger(Some(Duration::from_secs(20))), Duration::from_secs(12));
        assert_eq!(linger(Some(Duration::from_secs(90))), Duration::from_secs(3));
    }

    #[test]
    fn reasons_for_going_dark() {
        let p = Prefs { idle_min: 5, dark_on_lock: true, ..Default::default() };
        assert_eq!(dark_reason(&p, false, false, false, 299), "");
        assert_eq!(dark_reason(&p, false, false, false, 300), "idle");
        assert_eq!(dark_reason(&p, false, false, true, 0), "locked");
        assert_eq!(dark_reason(&p, true, true, true, 999), "off");
    }

    /// Unless the user asks for more, the keyboard only follows the screen.
    #[test]
    fn default_follows_the_screen_only() {
        let p = Prefs::default();
        assert_eq!(dark_reason(&p, false, false, true, 99999), "");
        assert_eq!(dark_reason(&p, false, true, false, 0), "screen");
        let never = Prefs { dark_with_screen: false, ..Default::default() };
        assert_eq!(dark_reason(&never, false, true, true, 99999), "");
    }
}
