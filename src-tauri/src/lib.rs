mod colour;
mod engine;
mod files;
mod journal;
mod k617;
mod layout;
mod prefs;
mod resume;
mod scenes;
mod sys;
mod watch;

use engine::layers::Scene;
use scenes::SavedScene;
use engine::{Engine, Mode};
use hidapi::HidApi;
use k617::effects::{self, EffectInfo, HwEffect};
use k617::hid::{self, K617};
use parking_lot::Mutex;
use prefs::Prefs;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};
use watch::{Auto, AutoState};

struct Device {
    api: Option<HidApi>,
    dev: Option<K617>,
    /// Fn lock = firmware keymap profile 1
    lock: Option<bool>,
    /// whether the keyboard last opened can show live scenes (has Col08)
    perkey: Option<bool>,
    /// firmware effect to restore when software effects stop
    last_hw: Option<HwEffect>,
    /// what the keyboard stores for its effects, as last read; asking again takes long enough to
    /// be seen in a live scene
    settings: Option<k617::Settings>,
    /// the user left the live scene running: it comes back after a restart or a replug. Only Stop
    /// and applying a keyboard effect clear it (quitting Prizma does not).
    want_live: bool,
    /// the keyboard's own effect is covered (blacked out, or by a scene Prizma showed on its own)
    /// and has to come back; the watch thread sees to it
    covered: bool,
    /// Quit was chosen: nothing may start streaming again
    quitting: bool,
}

type Shared = Arc<Mutex<Device>>;

/// Flags the commands share with the keeper thread.
#[derive(Default)]
struct Keep {
    /// `live.json` is behind what is in memory
    dirty: AtomicBool,
    /// the event thread has the keyboard open
    connected: AtomicBool,
    path: Option<PathBuf>,
}

impl Keep {
    fn touch(&self) {
        self.dirty.store(true, Ordering::Relaxed);
    }
}

const THUMB_FPS: f32 = 20.0;
const DEFAULT_HW: HwEffect = HwEffect { id: 0x03, colour: None, speed: 3, brightness: 4, reverse: false };

#[derive(Serialize, Clone)]
struct Status {
    connected: bool,
    /// false: this keyboard has only its own effects
    perkey: bool,
    lock: Option<bool>,
    effect: Option<HwEffect>,
    /// settings the keyboard keeps for every effect (catalogue order)
    stored: Vec<HwEffect>,
    engine: Mode,
    error: Option<String>,
}

#[derive(Serialize, Clone)]
struct KbdEvent {
    kind: &'static str,
    raw: Vec<u8>,
}

fn ensure_open(d: &mut Device) -> Result<(), String> {
    if d.dev.is_some() {
        return Ok(());
    }
    if d.api.is_none() {
        d.api = Some(HidApi::new().map_err(|e| e.to_string())?);
    }
    let api = d.api.as_mut().unwrap();
    api.refresh_devices().map_err(|e| e.to_string())?;
    let dev = K617::open(api).map_err(|e| e.to_string())?;
    d.lock = k617::saved_profile(&dev).ok().map(|p| p == 1);
    d.perkey = Some(dev.has_perkey());
    d.settings = None; // may be another keyboard
    d.dev = Some(dev);
    Ok(())
}

fn with_dev<T>(state: &Shared, f: impl FnOnce(&K617) -> anyhow::Result<T>) -> Result<T, String> {
    let mut d = state.lock();
    ensure_open(&mut d)?;
    let res = f(d.dev.as_ref().unwrap());
    if res.is_err() {
        d.dev = None; // force a reopen next time (unplugged keyboard etc.)
    }
    res.map_err(|e| e.to_string())
}

/// Read the keyboard's own effect before live light covers it, so it can be given back. False
/// when this keyboard cannot show live light at all.
fn remember_hw(state: &Shared) -> Result<bool, String> {
    let Some(s) = with_dev(state, |dev| if dev.has_perkey() { k617::read_settings(dev).map(Some) } else { Ok(None) })? else {
        return Ok(false);
    };
    let mut d = state.lock();
    if s.current.id != effects::SELF_DEFINE {
        d.last_hw = Some(s.current);
    }
    d.settings = Some(s);
    Ok(true)
}

#[tauri::command]
async fn status(state: State<'_, Shared>, eng: State<'_, Arc<Engine>>) -> Result<Status, String> {
    let (state, eng) = (state.inner().clone(), eng.inner().clone());
    tauri::async_runtime::spawn_blocking(move || read_status(&state, &eng)).await.map_err(|e| e.to_string())
}

fn read_status(state: &Shared, eng: &Engine) -> Status {
    let engine = eng.shared.lock().mode;
    // while live, frames would have to wait for the reading
    let known = if engine == Mode::Live { state.lock().settings.clone() } else { None };
    match known.map_or_else(|| with_dev(state, k617::read_settings), Ok) {
        Ok(k617::Settings { current, stored }) => {
            let mut d = state.lock();
            d.settings = Some(k617::Settings { current, stored: stored.clone() });
            let perkey = d.perkey != Some(false);
            // switched off with its own "off" effect: the one that comes back is what counts
            let current = d.last_hw.filter(|_| d.covered && !perkey).unwrap_or(current);
            if current.id != effects::SELF_DEFINE {
                d.last_hw = Some(current);
            }
            Status { connected: true, perkey, lock: d.lock, effect: Some(current), stored, engine, error: None }
        }
        Err(e) => Status { connected: false, perkey: true, lock: None, effect: None, stored: Vec::new(), engine, error: Some(e) },
    }
}

#[tauri::command]
fn effect_catalog() -> Vec<EffectInfo> {
    effects::EFFECTS.to_vec()
}

#[tauri::command]
fn layouts() -> &'static str {
    k617::LAYOUTS_JSON
}

fn apply_hw(state: &Shared, eng: &Engine, effect: HwEffect) -> Result<HwEffect, String> {
    let was_live = eng.change(|s| {
        let live = s.mode == Mode::Live;
        if live {
            s.mode = Mode::Off; // a firmware effect takes the keyboard back
        }
        live
    });
    if was_live {
        // a frame already rendered would land after the effect and freeze the keyboard again
        thread::sleep(Duration::from_millis(80));
    }
    let res = with_dev(state, |dev| {
        k617::apply_effect(dev, &effect)?;
        k617::current_effect(dev)
    })?;
    let mut d = state.lock();
    d.last_hw = Some(res);
    d.settings = None;
    d.covered = false;
    drop(d);
    Ok(res)
}

/// The user picked a keyboard effect: the live scene is over and must not come back.
#[tauri::command]
async fn apply_effect(state: State<'_, Shared>, eng: State<'_, Arc<Engine>>, keep: State<'_, Arc<Keep>>, auto: State<'_, Arc<Auto>>, effect: HwEffect) -> Result<HwEffect, String> {
    let auto = auto.inner().clone();
    let (state, eng, keep) = (state.inner().clone(), eng.inner().clone(), keep.inner().clone());
    tauri::async_runtime::spawn_blocking(move || {
        state.lock().want_live = false; // before the mode changes, so the keeper cannot restart it
        auto.user_took_over(&eng);
        let res = apply_hw(&state, &eng, effect);
        keep.touch();
        res
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The layout the user chose, else the one that fits how they type.
#[tauri::command]
fn get_layout(app: AppHandle) -> String {
    let chosen = read_settings(&app).get("layout").and_then(|l| l.as_str()).map(str::to_string);
    chosen.filter(|id| layout::load(k617::LAYOUTS_JSON, id).is_some()).unwrap_or_else(|| if sys::types_turkish() { "tr_iso" } else { "ansi" }.to_string())
}

#[tauri::command]
fn set_layout(app: AppHandle, eng: State<'_, Arc<Engine>>, id: String) -> Result<(), String> {
    let l = layout::load(k617::LAYOUTS_JSON, &id).ok_or("unknown layout")?;
    eng.change(|s| s.layout = Arc::new(l));
    // kept here too: at sign-in the light starts without a window that could tell
    if read_settings(&app).get("layout").and_then(|l| l.as_str()) != Some(&id) {
        write_setting(&app, "layout", id.into());
    }
    Ok(())
}

/// Pictures of scenes, drawn by the engine: for each scene a still and then `frames` more, one
/// RGB byte triple per key.
#[tauri::command]
async fn thumbs(layout: String, scenes: Vec<Scene>, frames: usize) -> Result<tauri::ipc::Response, String> {
    let l = layout::load(k617::LAYOUTS_JSON, &layout).ok_or("unknown layout")?;
    let draw = move || scenes.iter().take(64).flat_map(|s| engine::thumbs::draw(s, &l, frames.min(200), THUMB_FPS)).collect::<Vec<u8>>();
    tauri::async_runtime::spawn_blocking(draw).await.map(tauri::ipc::Response::new).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_visible(eng: State<'_, Arc<Engine>>, visible: bool) {
    eng.change(|s| s.visible = visible);
}

/// Show `scene` on the stage only (nothing is sent to the keyboard). While live, the new scene
/// goes straight to the keyboard.
#[tauri::command]
fn engine_preview(state: State<'_, Shared>, eng: State<'_, Arc<Engine>>, keep: State<'_, Arc<Keep>>, scene: Option<Scene>) {
    let some = scene.is_some();
    let resumable = some && state.lock().want_live;
    eng.change(|s| {
        if let Some(sc) = scene {
            s.scene = Some(Arc::new(sc));
        }
        if s.mode != Mode::Live {
            s.mode = if some { Mode::Preview } else { Mode::Off };
        }
    });
    if resumable {
        keep.touch(); // after the write, so the keeper never saves the scene this replaces
    }
}

/// Start streaming `scene` to the keyboard.
#[tauri::command]
async fn engine_start(state: State<'_, Shared>, eng: State<'_, Arc<Engine>>, keep: State<'_, Arc<Keep>>, auto: State<'_, Arc<Auto>>, scene: Scene) -> Result<(), String> {
    let (state, eng, keep, auto) = (state.inner().clone(), eng.inner().clone(), keep.inner().clone(), auto.inner().clone());
    tauri::async_runtime::spawn_blocking(move || start_live(&state, &eng, &keep, &auto, scene))
        .await
        .map_err(|e| e.to_string())?
}

fn start_live(state: &Shared, eng: &Engine, keep: &Keep, auto: &Auto, scene: Scene) -> Result<(), String> {
    // unplugged (an error) is fine, the scene starts later; a keyboard without Col08 is not
    if eng.shared.lock().mode != Mode::Live && remember_hw(state) == Ok(false) {
        return Err(hid::NO_PERKEY.to_string());
    }
    auto.user_took_over(eng);
    let mut d = state.lock();
    if d.quitting {
        return Err("Prizma is quitting".to_string()); // Quit decides under this lock too
    }
    d.want_live = true;
    d.covered = false; // from here on `stop_and_restore` is what gives the effect back
    eng.change(|s| {
        s.scene = Some(Arc::new(scene));
        s.cuts += 1;
        s.mode = Mode::Live;
    });
    keep.touch();
    Ok(())
}

/// Stop streaming and give the keyboard back its own effect.
#[tauri::command]
async fn engine_stop(state: State<'_, Shared>, eng: State<'_, Arc<Engine>>, keep: State<'_, Arc<Keep>>, auto: State<'_, Arc<Auto>>) -> Result<HwEffect, String> {
    let auto = auto.inner().clone();
    let (state, eng, keep) = (state.inner().clone(), eng.inner().clone(), keep.inner().clone());
    tauri::async_runtime::spawn_blocking(move || {
        state.lock().want_live = false; // before the mode changes, so the keeper cannot restart it
        auto.user_took_over(&eng);
        let res = stop_and_restore(&state, &eng);
        keep.touch();
        res
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The scene that is (or, once the keyboard is back, will be) live, for the window to show.
#[tauri::command]
fn live_scene(state: State<'_, Shared>, eng: State<'_, Arc<Engine>>) -> Option<Scene> {
    if !state.lock().want_live {
        return None;
    }
    eng.shared.lock().scene.as_deref().cloned()
}

fn save_live(state: &Shared, eng: &Engine, keep: &Keep) {
    let Some(path) = &keep.path else { return };
    let (on, restore) = {
        let d = state.lock();
        (d.want_live, d.last_hw)
    };
    let scene = if on { eng.shared.lock().scene.as_deref().cloned() } else { None };
    if let Err(e) = files::save(path, &resume::LiveState { on, scene, restore }, false) {
        log::warn!("live.json not saved: {e}");
    }
}

/// Put the remembered scene back on the keyboard (after a start or a replug). False when the
/// keyboard cannot be reached yet or the user stopped live mode meanwhile.
fn resume_live(state: &Shared, eng: &Engine) -> bool {
    if eng.shared.lock().scene.is_none() {
        return false;
    }
    // unplugged, the keyboard forgot host mode and runs its own effect again: remember that one
    // so Stop hands the keyboard back to it
    if remember_hw(state) != Ok(true) {
        return false;
    }
    // decided under the device lock: Stop, a keyboard effect and Quit all take it first
    let mut d = state.lock();
    if !d.want_live || d.quitting {
        return false;
    }
    d.covered = false;
    eng.change(|s| s.mode = Mode::Live);
    true
}

/// Saves `live.json` when something changed and restarts the live scene whenever it should run
/// but does not (Prizma just started, the keyboard was replugged, a frame failed to send).
fn spawn_keeper(app: AppHandle, state: Shared, eng: Arc<Engine>, keep: Arc<Keep>) {
    thread::spawn(move || {
        let mut next_try = Instant::now();
        loop {
            thread::sleep(Duration::from_millis(500));
            if state.lock().quitting {
                return;
            }
            if keep.dirty.swap(false, Ordering::Relaxed) {
                save_live(&state, &eng, &keep);
            }
            let want = state.lock().want_live;
            let live = eng.shared.lock().mode == Mode::Live;
            if want && !live && keep.connected.load(Ordering::Relaxed) && Instant::now() >= next_try {
                next_try = Instant::now() + Duration::from_secs(3);
                if resume_live(&state, &eng) {
                    keep.touch();
                    let _ = app.emit("engine-mode", Mode::Live);
                }
            }
        }
    });
}

fn stop_and_restore(state: &Shared, eng: &Engine) -> Result<HwEffect, String> {
    eng.change(|s| s.mode = if s.scene.is_some() { Mode::Preview } else { Mode::Off });
    thread::sleep(Duration::from_millis(80)); // let the engine finish its last frame
    let hw = state.lock().last_hw.unwrap_or(DEFAULT_HW);
    apply_hw(state, eng, hw)
}

/// The tray menu, made anew whenever something it shows changes.
fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let tr = startup_lang(app) == "tr";
    let t = |a: &'static str, b: &'static str| if tr { a } else { b };
    let auto = app.state::<Arc<Auto>>();
    let level = auto.prefs.lock().brightness;
    let off = auto.off.load(Ordering::Relaxed);
    let showing = auto.state.lock().scene.clone();

    let list = auto.scenes.lock().clone();
    let live = !auto.no_live.load(Ordering::Relaxed);
    let menu_scenes = Submenu::with_id(app, "scenes", t("Sahneler", "Scenes"), live && !list.is_empty())?;
    for s in &list {
        // "&" marks a shortcut letter in Windows menus
        let name = s.name.replace('&', "&&");
        let on = showing.as_deref() == Some(s.name.as_str());
        menu_scenes.append(&CheckMenuItem::with_id(app, format!("scene:{}", s.name), name, true, on, None::<&str>)?)?;
    }
    let menu_level = Submenu::with_id(app, "level", t("Canlı ışık parlaklığı", "Live light brightness"), live)?;
    for pct in [100, 75, 50, 25] {
        let on = (level * 100.0).round() as i32 == pct;
        menu_level.append(&CheckMenuItem::with_id(app, format!("level:{pct}"), if tr { format!("%{pct}") } else { format!("{pct}%") }, true, on, None::<&str>)?)?;
    }
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "show", t("Prizma'yı aç", "Open Prizma"), true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &menu_scenes,
            &menu_level,
            &CheckMenuItem::with_id(app, "off", t("Işığı kapat", "Turn the light off"), true, off, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", t("Çıkış", "Quit"), true, None::<&str>)?,
        ],
    )
}

fn refresh_tray(app: &AppHandle) {
    let app = app.clone();
    // menus belong to the main thread
    let _ = app.clone().run_on_main_thread(move || {
        if let (Some(tray), Ok(menu)) = (app.tray_by_id("tray"), tray_menu(&app)) {
            let _ = tray.set_menu(Some(menu));
        }
    });
}

/// Scenes, brightness and "off" from the tray menu.
fn tray_action(app: &AppHandle, id: &str) {
    let auto = app.state::<Arc<Auto>>().inner().clone();
    if let Some(name) = id.strip_prefix("scene:") {
        let Some(s) = auto.scenes.lock().iter().find(|s| s.name == name).cloned() else { return };
        let (state, eng, keep) = (app.state::<Shared>().inner().clone(), app.state::<Arc<Engine>>().inner().clone(), app.state::<Arc<Keep>>().inner().clone());
        let app = app.clone();
        thread::spawn(move || {
            match start_live(&state, &eng, &keep, &auto, s.scene.clone()) {
                Ok(()) => {
                    let _ = app.emit("scene-started", s);
                }
                Err(e) => {
                    let _ = app.emit("engine-error", e);
                }
            }
            refresh_tray(&app);
        });
    } else if let Some(pct) = id.strip_prefix("level:").and_then(|p| p.parse::<f32>().ok()) {
        let p = Prefs { brightness: pct / 100.0, ..auto.prefs.lock().clone() };
        let _ = set_prefs(app, &auto, p);
        let _ = app.emit("prefs", auto.prefs.lock().clone());
    } else if id == "off" {
        auto.off.fetch_xor(true, Ordering::Relaxed);
        refresh_tray(app);
    }
}

fn set_prefs(app: &AppHandle, auto: &Auto, p: Prefs) -> Result<Prefs, String> {
    let p = p.tidy();
    *auto.prefs.lock() = p.clone();
    use_prefs(&app.state::<Arc<Engine>>(), &p);
    refresh_tray(app);
    if let Some(path) = &auto.path {
        files::save(path, &p, true).map_err(|e| e.to_string())?;
    }
    Ok(p)
}

/// Hand the engine what it needs of the settings.
fn use_prefs(eng: &Engine, p: &Prefs) {
    eng.change(|s| (s.master, s.status, s.fine) = (p.brightness, p.status, p.fine));
}

#[tauri::command]
fn prefs_get(auto: State<'_, Arc<Auto>>) -> Prefs {
    auto.prefs.lock().clone()
}

#[tauri::command]
fn prefs_set(app: AppHandle, auto: State<'_, Arc<Auto>>, prefs: Prefs) -> Result<Prefs, String> {
    set_prefs(&app, &auto, prefs)
}

#[tauri::command]
fn auto_state(auto: State<'_, Arc<Auto>>) -> AutoState {
    auto.state.lock().clone()
}

/// Switch the light off or on again without forgetting what was showing.
#[tauri::command]
fn light_off(app: AppHandle, auto: State<'_, Arc<Auto>>, off: bool) {
    auto.off.store(off, Ordering::Relaxed);
    refresh_tray(&app);
}

/// Program names for the "scene per program" list: windows the user could mean.
#[tauri::command]
async fn open_programs() -> Vec<String> {
    sys::window_programs()
}

/// Text for bug reports. No device paths, names or anything typed.
#[tauri::command]
async fn diagnostics(app: AppHandle, state: State<'_, Shared>) -> Result<String, String> {
    let mut out = format!("Prizma {}\nWindows {}\n", app.package_info().version, sys::windows_version());
    let api = HidApi::new().map_err(|e| e.to_string())?;
    out += "HID collections of 258A:0049:\n";
    out += &hid::describe(&api);
    match with_dev(&state, |dev| Ok(format!("Opened: yes, per-key channel: {}\nSettings blocks (read only):\n{}", dev.has_perkey(), dev.describe_blocks()))) {
        Ok(s) => out += &s,
        Err(e) => out += &format!("Opened: no ({e})\n"),
    }
    match with_dev(&state, k617::current_effect) {
        Ok(e) => out += &format!("Effect: {} speed {} brightness {}\n", e.id, e.speed, e.brightness),
        Err(e) => out += &format!("Effect: not readable ({e})\n"),
    }
    out += &journal::report();
    Ok(out)
}

fn settings_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("settings.json"))
}

/// settings.json as an object (empty when missing or unreadable).
fn read_settings(app: &AppHandle) -> serde_json::Map<String, serde_json::Value> {
    settings_path(app).map(|p| files::load(&p)).unwrap_or_default()
}

/// Change one entry of settings.json, keeping the others.
fn write_setting(app: &AppHandle, key: &str, value: serde_json::Value) {
    let Some(p) = settings_path(app) else { return };
    let mut s = read_settings(app);
    s.insert(key.to_string(), value);
    if let Err(e) = files::save(&p, &s, true) {
        log::warn!("settings.json not saved: {e}");
    }
}

/// Start with Windows unless the user turned it off: switched on once, the first time Prizma runs;
/// after that only the Settings switch decides. Release builds only, so a dev build never
/// registers its own path.
fn default_autostart(app: &AppHandle) {
    use tauri_plugin_autostart::ManagerExt;
    if cfg!(debug_assertions) || read_settings(app).contains_key("autostartDefaulted") {
        return;
    }
    if app.autolaunch().enable().is_ok() {
        write_setting(app, "autostartDefaulted", true.into());
    }
}

/// Language for the tray before the window has ever opened: the one the user chose, else
/// Windows' display language.
fn startup_lang(app: &AppHandle) -> String {
    let chosen = read_settings(app).get("lang").and_then(|l| l.as_str()).map(str::to_string);
    chosen.unwrap_or_else(|| {
        // primary language id 0x1F = Turkish
        let id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
        if id & 0x3FF == 0x1F { "tr" } else { "en" }.to_string()
    })
}

#[tauri::command]
fn set_language(app: AppHandle, lang: String) {
    let lang = if lang == "tr" { "tr" } else { "en" };
    if startup_lang(&app) != lang || !read_settings(&app).contains_key("lang") {
        write_setting(&app, "lang", lang.into());
        refresh_tray(&app);
    }
}

/// The ready-made scenes, once: a scene the user deleted stays deleted.
fn default_scenes(app: &AppHandle) {
    if read_settings(app).contains_key("presetsAdded") {
        return;
    }
    let Ok(path) = scenes_path(app) else { return };
    let mut list = scenes::load(&path);
    for p in scenes::presets(startup_lang(app) == "tr") {
        if !list.iter().any(|s| s.name.to_lowercase() == p.name.to_lowercase()) {
            let _ = scenes::upsert(&mut list, &p.name, p.scene);
        }
    }
    if files::save(&path, &list, true).is_ok() {
        write_setting(app, "presetsAdded", true.into());
    }
}

fn scenes_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path().app_config_dir().map(|d| d.join("scenes.json")).map_err(|e| e.to_string())
}

#[tauri::command]
fn scenes_list(auto: State<'_, Arc<Auto>>) -> Vec<SavedScene> {
    auto.scenes.lock().clone()
}

/// Change the list of scenes, on disk first.
fn change_scenes<T>(app: &AppHandle, auto: &Auto, f: impl FnOnce(&mut Vec<SavedScene>) -> anyhow::Result<T>) -> Result<(Vec<SavedScene>, T), String> {
    let mut held = auto.scenes.lock();
    let mut list = held.clone();
    let res = f(&mut list).map_err(|e| e.to_string())?;
    files::save(&scenes_path(app)?, &list, true).map_err(|e| e.to_string())?;
    *held = list.clone();
    drop(held);
    refresh_tray(app);
    Ok((list, res))
}

#[tauri::command]
fn scene_save(app: AppHandle, auto: State<'_, Arc<Auto>>, name: String, scene: Scene) -> Result<Vec<SavedScene>, String> {
    change_scenes(&app, &auto, |l| scenes::upsert(l, &name, scene)).map(|r| r.0)
}

/// Rename a scene, also where programs and times refer to it.
#[tauri::command]
fn scene_rename(app: AppHandle, auto: State<'_, Arc<Auto>>, from: String, to: String) -> Result<Vec<SavedScene>, String> {
    let (list, to) = change_scenes(&app, &auto, |l| scenes::rename(l, &from, &to))?;
    let old = auto.prefs.lock().clone();
    let mut p = old.clone();
    p.rename_scene(&from, &to);
    if p != old {
        let p = set_prefs(&app, &auto, p)?;
        let _ = app.emit("prefs", p);
    }
    Ok(list)
}

#[tauri::command]
fn scene_delete(app: AppHandle, auto: State<'_, Arc<Auto>>, name: String) -> Result<Vec<SavedScene>, String> {
    change_scenes(&app, &auto, |l| {
        scenes::remove(l, &name);
        Ok(())
    })
    .map(|r| r.0)
}

fn event_kind(raw: &[u8]) -> &'static str {
    match raw {
        [0x03, 0x20, _, 0x01, ..] => "fn_down",
        [0x03, 0x20, _, 0x00, ..] => "fn_up",
        [0x03, 0x01, 0x03, _, ..] => "lock_toggle",
        [0x03, 0x0B, ..] => "effect_key",
        [0x03, 0x0C, ..] => "brightness_key",
        [0x03, 0x0D, ..] => "speed_key",
        _ => "other",
    }
}

/// Listens on Col03 for keyboard events; reconnects when the keyboard is unplugged.
fn spawn_event_thread(app: AppHandle, state: Shared, eng: Arc<Engine>, keep: Arc<Keep>) {
    thread::spawn(move || loop {
        let dev = {
            let mut d = state.lock();
            if d.api.is_none() {
                d.api = HidApi::new().ok();
            }
            d.api.as_mut().and_then(|api| {
                let _ = api.refresh_devices();
                hid::open_events(api).ok()
            })
        };
        let Some(dev) = dev else {
            keep.connected.store(false, Ordering::Relaxed);
            let _ = app.emit("kbd-connection", false);
            thread::sleep(Duration::from_secs(2));
            continue;
        };
        keep.connected.store(true, Ordering::Relaxed);
        let _ = app.emit("kbd-connection", true);
        let mut buf = [0u8; 16];
        loop {
            match dev.read_timeout(&mut buf, 250) {
                Ok(0) => continue,
                Ok(n) => {
                    let raw = buf[..n].to_vec();
                    let kind = event_kind(&raw);
                    match kind {
                        "lock_toggle" => {
                            let mut d = state.lock();
                            d.lock = d.lock.map(|v| !v).or(Some(true));
                            eng.change(|s| s.lock = d.lock.unwrap_or(false));
                            let _ = app.emit("kbd-lock", d.lock);
                        }
                        "fn_down" | "fn_up" => eng.fn_key(kind == "fn_down"),
                        // the keyboard changed its own settings
                        "effect_key" | "brightness_key" | "speed_key" => state.lock().settings = None,
                        _ => {}
                    }
                    let _ = app.emit("kbd-event", KbdEvent { kind, raw });
                }
                Err(e) => {
                    log::warn!("keyboard gone: {e}");
                    eng.fn_key(false);
                    keep.connected.store(false, Ordering::Relaxed);
                    state.lock().dev = None;
                    break;
                }
            }
        }
    });
}

/// Show the window, creating it first: it is destroyed while Prizma sits in the tray, which frees
/// the web view (about 500 MB and a steady few % CPU when kept alive but hidden).
fn show_main(app: &AppHandle) {
    let w = match app.get_webview_window("main") {
        Some(w) => w,
        None => {
            let Some(cfg) = app.config().app.windows.iter().find(|w| w.label == "main").cloned() else { return };
            match tauri::WebviewWindowBuilder::from_config(app, &cfg).and_then(|b| b.build()) {
                Ok(w) => w,
                Err(_) => return,
            }
        }
    };
    let _ = w.show();
    let _ = w.unminimize();
    let _ = w.set_focus();
    app.state::<Arc<Engine>>().change(|s| s.visible = true);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let shared: Shared =
        Arc::new(Mutex::new(Device { api: None, dev: None, lock: None, perkey: None, last_hw: None, settings: None, want_live: false, covered: false, quitting: false }));
    let eng = Engine::new(layout::load(k617::LAYOUTS_JSON, "tr_iso").expect("layout"));
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| show_main(app)))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .plugin(tauri_plugin_opener::init())
        .manage(shared.clone())
        .manage(eng.clone())
        .invoke_handler(tauri::generate_handler![
            status,
            effect_catalog,
            layouts,
            apply_effect,
            get_layout,
            set_layout,
            thumbs,
            set_visible,
            engine_preview,
            engine_start,
            engine_stop,
            scenes_list,
            scene_save,
            scene_rename,
            scene_delete,
            set_language,
            live_scene,
            prefs_get,
            prefs_set,
            auto_state,
            light_off,
            open_programs,
            diagnostics
        ])
        .setup(move |app| {
            journal::start(app.path().app_config_dir().ok());
            default_autostart(app.handle());
            if let Some(l) = layout::load(k617::LAYOUTS_JSON, &get_layout(app.handle().clone())) {
                eng.change(|s| s.layout = Arc::new(l));
            }
            // what was live when Prizma last ran comes back once the keyboard answers
            let path = app.path().app_config_dir().ok().map(|d| d.join("live.json"));
            let keep = Arc::new(Keep { path, ..Default::default() });
            if let Some(p) = &keep.path {
                let saved: resume::LiveState = files::load(p);
                let mut d = shared.lock();
                d.last_hw = saved.restore;
                if saved.resumable() {
                    d.want_live = true;
                    eng.change(|s| s.scene = saved.scene.map(Arc::new));
                }
            }
            app.manage(keep.clone());
            default_scenes(app.handle());
            let path = app.path().app_config_dir().ok().map(|d| d.join("prefs.json"));
            let loaded = path.as_deref().map(files::load::<Prefs>).unwrap_or_default().tidy();
            use_prefs(&eng, &loaded);
            let list = scenes_path(app.handle()).map(|p| scenes::load(&p)).unwrap_or_default();
            let auto = Arc::new(Auto { prefs: Mutex::new(loaded), scenes: Mutex::new(list), path, ..Default::default() });
            app.manage(auto.clone());
            let menu = tray_menu(app.handle())?;
            let (q_state, q_eng, q_keep, q_auto) = (shared.clone(), eng.clone(), keep.clone(), auto.clone());
            TrayIconBuilder::with_id("tray")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Prizma")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, ev| match ev.id.as_ref() {
                    "show" => show_main(app),
                    "quit" => {
                        // live.json keeps `on`: the scene comes back when Prizma starts again
                        // decided under the device lock, which engine_start and the keeper take
                        // before going live: after this nothing can start streaming
                        let streaming = {
                            let mut d = q_state.lock();
                            d.quitting = true;
                            // a live scene that dropped out for a moment may still hold the keys
                            d.want_live || d.covered || q_eng.shared.lock().mode == Mode::Live
                        };
                        save_live(&q_state, &q_eng, &q_keep);
                        if streaming {
                            let _ = stop_and_restore(&q_state, &q_eng); // never leave the keyboard frozen
                        }
                        watch::clear_marker(&q_auto);
                        app.exit(0)
                    }
                    id => tray_action(app, id),
                })
                .on_tray_icon_event(|tray, ev| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;
            if !std::env::args().any(|a| a == "--hidden") {
                show_main(app.handle());
            }
            let (h1, h2, h3) = (app.handle().clone(), app.handle().clone(), app.handle().clone());
            let send_state = shared.clone();
            eng.spawn(
                Box::new(move |frame| with_dev(&send_state, |dev| dev.send_perkey(frame)).map_err(anyhow::Error::msg)),
                Box::new(move |keys| {
                    let _ = h1.emit("engine-frame", keys);
                }),
                Box::new(move |msg| {
                    let _ = h2.emit("engine-error", msg);
                }),
            );
            spawn_event_thread(h3.clone(), shared.clone(), eng.clone(), keep.clone());
            spawn_keeper(h3.clone(), shared.clone(), eng.clone(), keep.clone());
            watch::spawn(h3, shared.clone(), eng.clone(), keep, auto);
            Ok(())
        })
        .on_window_event(|window, event| match event {
            // closing the window only sends Prizma to the tray: the window (and its web view) is
            // destroyed, the engine keeps running; `show_main` builds a new window
            WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed => {
                window.state::<Arc<Engine>>().change(|s| {
                    s.visible = false;
                    if s.mode == Mode::Preview {
                        s.mode = Mode::Off;
                    }
                });
            }
            WindowEvent::Focused(_) => {
                let visible = window.is_visible().unwrap_or(true);
                window.state::<Arc<Engine>>().change(|s| s.visible = visible);
            }
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect("error while building Prizma")
        .run(|_app, event| {
            // no window is not a reason to quit; only the tray's Quit (an explicit exit code) is
            if let RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_none() {
                    api.prevent_exit();
                }
            }
        });
}
