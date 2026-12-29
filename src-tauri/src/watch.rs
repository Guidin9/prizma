//! Watches the PC and changes the light by itself: dark when nobody is there or the user switched
//! the light off, and another scene while a chosen program is in front.

use super::*;
use prefs::Prefs;

/// What the light does on its own right now, for the window.
#[derive(Serialize, Clone, Default, PartialEq)]
pub struct AutoState {
    /// "" (light on), "off" (the user), "screen" (switched off), "locked" or "idle"
    pub dark: &'static str,
    /// program whose scene is showing, and that scene's name
    pub exe: Option<String>,
    pub scene: Option<String>,
}

#[derive(Default)]
pub struct Auto {
    pub prefs: Mutex<Prefs>,
    pub path: Option<PathBuf>,
    /// the user switched the light off (not kept across restarts)
    pub off: AtomicBool,
    /// program whose rule the user overrode by picking something else; until another one is in front
    pub muted: Mutex<Option<String>>,
    pub state: Mutex<AutoState>,
    /// the keyboard cannot show live scenes: the tray menu greys them out
    pub no_live: AtomicBool,
}

impl Auto {
    /// The user chose a light by hand: that wins over "off" and over the current program's scene.
    /// Call before changing the engine.
    pub fn user_took_over(&self, eng: &Engine) {
        self.off.store(false, Ordering::Relaxed);
        let mut s = self.state.lock();
        if let Some(exe) = s.exe.take() {
            *self.muted.lock() = Some(exe);
            s.scene = None;
        }
        eng.shared.lock().over = None;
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

/// Start or stop showing the scene that belongs to the program in front.
fn follow_program(app: &AppHandle, state: &Shared, eng: &Engine, auto: &Auto, front: Option<String>) {
    let Some(front) = front else { return };
    {
        let mut m = auto.muted.lock();
        if m.as_ref().is_some_and(|x| *x != front) {
            *m = None;
        }
        if m.is_some() {
            return;
        }
    }
    let name = auto.prefs.lock().rule_for(&front).map(|r| r.scene.clone());
    let saved = name.and_then(|n| scenes_path(app).ok().and_then(|p| scenes::load(&p).into_iter().find(|s| s.name == n)));
    if let Some(s) = saved.filter(|s| !s.scene.layers.is_empty()) {
        let running = eng.shared.lock().mode == Mode::Live;
        if !running {
            // the keyboard runs its own effect: remember it, it comes back afterwards
            match with_dev(state, |dev| if dev.has_perkey() { k617::current_effect(dev).map(Some) } else { Ok(None) }) {
                Ok(Some(e)) => {
                    if e.id != effects::SELF_DEFINE {
                        state.lock().last_hw = Some(e);
                    }
                }
                _ => return,
            }
        }
        let d = state.lock();
        if d.quitting {
            return;
        }
        let mut st = auto.state.lock();
        let mut sh = eng.shared.lock();
        sh.over = Some(s.scene);
        sh.mode = Mode::Live;
        st.exe = Some(front);
        st.scene = Some(s.name);
    } else if auto.state.lock().exe.is_some() {
        {
            let mut st = auto.state.lock();
            st.exe = None;
            st.scene = None;
        }
        eng.shared.lock().over = None;
        if !state.lock().want_live {
            let _ = stop_and_restore(state, eng);
            let _ = app.emit("engine-mode", eng.shared.lock().mode);
        }
    }
}

pub fn spawn(app: AppHandle, state: Shared, eng: Arc<Engine>, keep: Arc<Keep>, auto: Arc<Auto>) {
    thread::spawn(move || {
        let mut was_dark = false;
        let mut told = AutoState::default();
        let mut front = (None::<String>, 0u32);
        let mut rules = Vec::new();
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
            {
                let mut sh = eng.shared.lock();
                sh.dark = dark;
                sh.master = p.brightness;
            }
            if dark != was_dark {
                was_dark = dark;
                if eng.shared.lock().mode != Mode::Live || !dark {
                    hw_dark(&state, &eng, &keep, &auto, dark, reason);
                }
            }
            auto.state.lock().dark = reason;

            // changed rules count at once, also for the program that is already in front
            if p.rules != rules {
                rules = p.rules.clone();
                front.1 = 0;
            }
            // a program counts once it has been in front for a second, so alt-tab does not flicker
            if !dark && connected && (!p.rules.is_empty() || auto.state.lock().exe.is_some()) {
                let now = sys::foreground_exe();
                front = if now == front.0 { (now, front.1 + 1) } else { (now, 0) };
                if front.1 == 2 {
                    follow_program(&app, &state, &eng, &auto, front.0.clone());
                } else if front.1 > 2 && auto.state.lock().exe.is_some() {
                    // a frame that failed to send dropped live mode; the scene should still run
                    let mut sh = eng.shared.lock();
                    if sh.over.is_some() {
                        sh.mode = Mode::Live;
                    }
                }
            } else {
                front.1 = 0;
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
