// Everything the window knows and can do. The components only show it and pass on clicks.
import { enable as enableAutostart, disable as disableAutostart, isEnabled as autostartEnabled } from '@tauri-apps/plugin-autostart';
import {
  api, onAutoState, onConnection, onEngineError, onEngineFrame, onEngineMode, onKbdEvent, onLock, onPrefs, onSceneStarted,
  type AutoState, type EffectInfo, type HwEffect, type Layout, type Prefs, type Rgb, type SavedScene, type Scene, type SwEffect,
} from './api';
import { errText, i18n, t, tx } from './i18n.svelte';
import { DESCRIPTIONS, REACTIVE, geometry, shade, simPresses, type KeyGeo } from './preview';
import { KEY_GROUPS, SW, defaultBlend, hwName, makeEffect, makeLayer, sameScene, sceneOf } from './swcatalog';

export type View = 'light' | 'scenes' | 'auto' | 'settings';
export type Desk = 'auto' | 'light' | 'dark';
export const HW_OFF = 0x16;

const LABELS: Record<string, string> = {
  LShift: 'Shift', RShift: 'Shift', CapsLock: 'Caps', Backspace: '⌫', LCtrl: 'Ctrl', RCtrl: 'Ctrl',
  LWin: 'Win', LAlt: 'Alt', RAlt: 'AltGr', Space: '', Enter: 'Enter', Esc: 'Esc', Tab: 'Tab',
};

export const load = <T,>(key: string, fallback: T): T => {
  try {
    const v = localStorage.getItem(key);
    return v ? (JSON.parse(v) as T) : fallback;
  } catch {
    return fallback;
  }
};
export const store = (key: string, v: unknown) => localStorage.setItem(key, JSON.stringify(v));

/** How a keyboard effect looks; the keyboard draws it itself, so this is a likeness. */
export function hwColours(e: HwEffect, keys: KeyGeo[], time: number): Rgb[] {
  const presses = REACTIVE.has(e.id) ? simPresses(keys, time) : [];
  return keys.map((k) => shade(e, k, time, presses));
}

export const clock = (m: number) => `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`;

/** What undo goes back to. The name belongs to it: it decides which saved scene gets the changes. */
interface Step {
  scene: Scene;
  sel: number;
  name: string | null;
}

class Studio {
  ready = $state(false);
  view: View = $state('light');
  message = $state('');
  failed = $state(false);

  layouts: Layout[] = $state.raw([]);
  layoutId = $state('');
  desk: Desk = $state(load<Desk>('prizma.desk', 'auto'));
  catalog: EffectInfo[] = $state.raw([]);
  prefs: Prefs = $state({
    brightness: 1, dark_with_screen: true, dark_on_lock: false, idle_min: 0, rules: [], times: [],
    status: { volume: false, mic: false, caps: false }, fine: false,
  });
  autostart = $state(false);
  saved: SavedScene[] = $state([]);
  favs: string[] = $state(load<string[]>('prizma.favs', []));

  // ---- the keyboard
  connected = $state(false);
  openError: string | null = $state(null);
  /** false: the keyboard has no per-key channel, so only its own effects are offered */
  perkey = $state(true);
  lock: boolean | null = $state(null);
  /** what the keyboard has stored for each effect id (colour, speed, brightness, direction) */
  stored: Record<number, HwEffect> = $state({});
  hw: HwEffect = $state({ id: 0x03, colour: null, speed: 3, brightness: 4, reverse: false });

  // ---- the light
  /** which kind of light is being shown and edited: the keyboard's own effect or a live scene */
  source: 'hw' | 'live' = $state('live');
  engine: 'off' | 'preview' | 'live' = $state('off');
  scene: Scene = $state({ layers: [] });
  /** layer being edited */
  sel = $state(0);
  /** saved scene this light came from */
  sceneName: string | null = $state(load<string | null>('prizma.sceneName', null));
  auto: AutoState = $state({ dark: '', scene: null, exe: null, until: null });
  frame: Rgb[] | null = $state.raw(null);

  /** choosing the selected layer's keys on the big keyboard */
  picking = $state(false);
  layersOpen = $state(false);
  /** colour the next painted key gets; null = eraser */
  brush: Rgb | null = $state([255, 40, 40]);
  past: Step[] = $state.raw([]);

  geo = $derived.by(() => {
    const l = this.layouts.find((x) => x.id === this.layoutId) ?? this.layouts[0];
    if (!l) return null;
    const g = geometry(l);
    const app = i18n.lang === 'tr' ? 'Menü' : 'Menu';
    return { ...g, layout: l.id, keys: g.keys.map((k) => ({ ...k, name: k.name === 'App' ? app : (LABELS[k.name] ?? k.name) })) };
  });
  layer = $derived(this.scene.layers[this.sel] ?? this.scene.layers[0]);
  sw = $derived(SW.find((s) => s.kind === this.layer?.effect.kind) ?? SW[0]);
  hwInfo = $derived(this.catalog.find((e) => e.id === this.hw.id));
  /** the saved scene being shown, if it still exists */
  origin = $derived(this.source === 'live' ? (this.saved.find((s) => s.name === this.sceneName) ?? null) : null);
  changed = $derived(!!this.origin && !sameScene(this.origin.scene, this.scene));
  painting = $derived(this.source === 'live' && !!this.sw.uses.paint && !this.picking);
  /** Prizma shows a scene on its own right now */
  following = $derived(!!this.auto.scene);

  title = $derived.by(() => {
    if (this.source === 'hw') return this.hwInfo ? hwName(this.hwInfo) : '';
    if (this.origin) return this.changed ? t('sc.changed', { name: this.origin.name }) : this.origin.name;
    const names = this.scene.layers.map((l) => tx(SW.find((s) => s.kind === l.effect.kind)?.name ?? { tr: '', en: '' }));
    return names.length > 2 ? t('st.nLayers', { n: names.length }) : names.reverse().join(' + ');
  });
  status = $derived.by(() => {
    if (this.message) return this.message;
    if (!this.connected) return this.openError && errText(this.openError) !== t('err.notFound') ? t('st.cannotOpen', { e: errText(this.openError) }) : t('st.plugIn');
    if (this.auto.dark === 'off') return t('st.off');
    if (this.auto.dark === 'idle') return t('st.idle');
    if (this.auto.exe) return t('st.program', { exe: this.auto.exe, scene: this.auto.scene ?? '' });
    if (this.auto.until !== null) return t('st.time', { t: clock(this.auto.until), scene: this.auto.scene ?? '' });
    if (this.picking) return t('st.paint');
    if (this.source === 'hw') return tx(DESCRIPTIONS[this.hw.id] ?? { tr: '', en: '' });
    const desc = this.sw.group === 'audio' ? t('st.audio') : tx(this.sw.desc);
    return this.scene.layers.length > 1 || this.origin ? t('st.layer', { name: tx(this.sw.name), desc }) : desc;
  });

  say = (text: string, bad = false) => {
    this.message = text;
    this.failed = bad;
  };
  /** Run something that can fail; the error goes to the status line. */
  private async attempt<T>(f: () => Promise<T>): Promise<T | undefined> {
    try {
      return await f();
    } catch (e) {
      this.say(errText(e), true);
    }
  }

  goto = (next: View) => {
    this.say('');
    this.view = next;
    this.picking = false;
  };

  /** What the big keyboard shows. */
  paint = (time: number): Rgb[] => {
    const keys = this.geo!.keys;
    if (this.auto.dark) return keys.map(() => [0, 0, 0]);
    if (this.source === 'hw' && !this.following) return hwColours(this.hw, keys, time);
    return this.frame?.length === keys.length ? this.frame.slice() : keys.map(() => [0, 0, 0]);
  };

  // ---- the keyboard's own effects: every write wears its flash a little, so quick changes in a
  // row become one write, and writes never overlap ----
  private hwTimer: ReturnType<typeof setTimeout> | undefined;
  private hwWriting = false;
  changeHw = (patch: Partial<HwEffect>, wait = 600) => {
    this.hw = { ...this.hw, ...patch };
    this.source = 'hw';
    clearTimeout(this.hwTimer);
    if (this.connected) this.hwTimer = setTimeout(this.writeHw, wait);
  };
  private writeHw = async () => {
    this.hwTimer = undefined;
    if (this.hwWriting) {
      this.hwTimer = setTimeout(this.writeHw, 150);
      return;
    }
    this.hwWriting = true;
    try {
      const done = await api.applyEffect($state.snapshot(this.hw) as HwEffect);
      this.stored[done.id] = { ...done };
      this.engine = 'off';
      if (this.failed) this.say('');
    } catch (e) {
      this.say(t('fx.failed', { e: errText(e) }), true);
    } finally {
      this.hwWriting = false;
    }
  };
  /** The window is going away: do not lose changes that are still waiting. */
  private flush = () => {
    if (this.prefsTimer !== undefined) this.writePrefs();
    if (this.hwTimer === undefined) return;
    clearTimeout(this.hwTimer);
    this.writeHw();
  };

  // ---- live scenes ----
  private starting = false;
  private startLive = async () => {
    clearTimeout(this.hwTimer);
    this.hwTimer = undefined;
    this.source = 'live';
    if (!this.connected || this.starting) return;
    this.starting = true;
    try {
      await api.engineStart($state.snapshot(this.scene) as Scene);
      this.engine = 'live';
      if (this.failed) this.say('');
    } catch (e) {
      this.say(errText(e), true);
    } finally {
      this.starting = false;
    }
  };
  /** Running already? Then the change itself is sent (see `sync`); otherwise start. */
  private ensureLive() {
    if (this.engine !== 'live' || this.source !== 'live' || this.following || this.auto.dark) this.startLive();
  }

  private lastEdit = 0;
  /** Change the scene; edits in quick succession (dragging a slider) are one undo step. `step`: this
   *  one is a step of its own. */
  setScene = (next: Scene, step = false) => {
    const now = Date.now();
    if (step || now - this.lastEdit > 600 || !this.past.length) this.past = [...this.past.slice(-49), this.here()];
    this.lastEdit = step ? 0 : now;
    this.future = [];
    this.scene = next;
  };
  private here = (): Step => ({ scene: $state.snapshot(this.scene) as Scene, sel: this.sel, name: this.sceneName });
  private future: Step[] = [];
  travel = (back: boolean) => {
    const from = back ? this.past : this.future;
    const to = from.at(-1);
    if (!to) return;
    const here = this.here();
    if (back) {
      this.past = this.past.slice(0, -1);
      this.future = [...this.future, here];
    } else {
      this.future = this.future.slice(0, -1);
      this.past = [...this.past, here];
    }
    this.lastEdit = 0;
    this.scene = to.scene;
    this.sel = Math.min(to.sel, to.scene.layers.length - 1);
    this.sceneName = to.name;
  };
  /** Change the selected layer. */
  private setLayer(patch: Partial<Scene['layers'][number]>, step = false) {
    this.setScene({ layers: this.scene.layers.map((l, i) => (i === this.sel ? { ...l, ...patch } : l)) }, step);
  }
  editEffect = (patch: Partial<SwEffect>, step = false) => this.setLayer({ effect: { ...this.layer.effect, ...patch } }, step);

  /** Pick an effect from the library: a live one for the selected layer, or one of the keyboard's. */
  pick = (id: string) => {
    this.say('');
    this.picking = false;
    if (id.startsWith('hw')) {
      const n = +id.slice(2);
      if (this.source === 'hw' && this.hw.id === n && !this.auto.dark && !this.following) return;
      this.changeHw(this.stored[n] ? { ...this.stored[n] } : { id: n }, 250);
      return;
    }
    const info = SW.find((s) => s.kind === id)!;
    const old = this.layer;
    if (old.effect.kind !== id) {
      // keep a blend the user chose; follow the effect's natural blend otherwise
      const blend = old.blend === defaultBlend(old.effect.kind) ? defaultBlend(id) : old.blend;
      // painted keys are the layer's keys; another choice of keys would only hide some of them
      const keys = info.uses.paint ? [] : old.keys;
      this.setLayer({ effect: makeEffect(info, $state.snapshot(old.effect) as SwEffect), blend, keys }, true);
      // a light picked from the list is a new one, not a change to the scene that was showing
      if (this.scene.layers.length === 1) this.sceneName = null;
    }
    this.ensureLive();
  };

  /** New layer above the selected one: WASD in one colour, ready for picking other keys. */
  addLayer = () => {
    const wasd = KEY_GROUPS.find((g) => g.id === 'wasd')!.keys;
    const layers = [...this.scene.layers];
    layers.splice(this.sel + 1, 0, { ...makeLayer(SW.find((s) => s.kind === 'solid')!), keys: [...wasd] });
    this.setScene({ layers }, true);
    this.sel += 1;
    this.picking = true;
  };

  // ---- clicking keys on the big keyboard ----
  /** A stroke begins on this key: does it add keys or take them away? Each stroke can be undone. */
  stroke = (id: string): boolean => {
    this.lastEdit = 0;
    if (this.picking) return !this.layer.keys.includes(id);
    return !!this.brush && this.layer.effect.paint?.[id]?.join() !== this.brush.join();
  };
  touch = (id: string, add: boolean) => {
    if (this.picking) {
      const keys = this.layer.keys.filter((k) => k !== id);
      this.setLayer({ keys: add ? [...keys, id] : keys });
      return;
    }
    const paint = { ...this.layer.effect.paint };
    if (add && this.brush) paint[id] = [...this.brush];
    else delete paint[id];
    this.editEffect({ paint });
    this.ensureLive();
  };
  paintAll = () => {
    const c = [...this.brush!] as Rgb;
    this.editEffect({ paint: Object.fromEntries(this.geo!.keys.map((k) => [k.id, c])) }, true);
    this.ensureLive();
  };

  // ---- saved scenes ----
  private showScene(s: SavedScene) {
    if (!s.scene.layers.length) return;
    this.setScene(structuredClone($state.snapshot(s.scene)) as Scene, true);
    this.sel = s.scene.layers.length - 1;
    this.sceneName = s.name;
    this.picking = false;
    this.source = 'live';
  }
  playScene = (s: SavedScene) => {
    this.showScene(s);
    this.startLive();
  };
  saveScene = async (name: string, what?: Scene): Promise<boolean> => {
    const list = await this.attempt(() => api.saveScene(name, $state.snapshot(what ?? this.scene) as Scene));
    if (!list) return false;
    this.saved = list;
    if (!what) this.sceneName = list.find((s) => s.name.toLowerCase() === name.trim().toLowerCase())?.name ?? name;
    this.say(t('sc.saved', { name }));
    return true;
  };
  renameScene = async (from: string, to: string): Promise<boolean> => {
    if (from === to.trim()) return true;
    const list = await this.attempt(() => api.renameScene(from, to));
    if (!list) return false;
    this.saved = list;
    if (this.sceneName === from) this.sceneName = to.trim();
    this.say(t('sc.renamed', { name: to.trim() }));
    return true;
  };
  deleteScene = async (name: string) => {
    const list = await this.attempt(() => api.deleteScene(name));
    if (!list) return;
    this.saved = list;
    if (this.sceneName === name) this.sceneName = null;
    this.say(t('sc.deleted', { name }));
  };

  // ---- settings ----
  private prefsTimer: ReturnType<typeof setTimeout> | undefined;
  changePrefs = (patch: Partial<Prefs>, wait = 200) => {
    this.prefs = { ...this.prefs, ...patch };
    clearTimeout(this.prefsTimer);
    this.prefsTimer = setTimeout(this.writePrefs, wait);
  };
  private writePrefs = async () => {
    clearTimeout(this.prefsTimer);
    this.prefsTimer = undefined;
    const done = await this.attempt(() => api.setPrefs($state.snapshot(this.prefs) as Prefs));
    if (done && this.prefsTimer === undefined) this.prefs = done;
  };
  toggleOff = async () => {
    const off = this.auto.dark !== 'off';
    await this.attempt(async () => {
      await api.lightOff(off);
      this.auto = { ...this.auto, dark: off ? 'off' : '' };
    });
  };
  toggleAutostart = async () => {
    await this.attempt(() => (this.autostart ? disableAutostart() : enableAutostart()));
    this.autostart = await autostartEnabled().catch(() => this.autostart);
  };
  toggleFav = (id: string) => (this.favs = this.favs.includes(id) ? this.favs.filter((f) => f !== id) : [...this.favs, id]);

  // ---- keeping up with the core ----
  private async refresh(adopt: boolean) {
    const s = await api.status();
    this.connected = s.connected;
    this.openError = s.error;
    this.lock = s.lock;
    this.engine = s.engine;
    this.perkey = s.perkey;
    if (!s.perkey) {
      this.source = 'hw';
      this.picking = false;
      if (this.view === 'scenes' || this.view === 'auto') this.view = 'light';
      adopt = true;
    }
    if (s.stored.length) this.stored = Object.fromEntries(s.stored.map((e) => [e.id, e]));
    // not over an effect the user picked while this was being read
    const busy = this.hwTimer !== undefined || this.hwWriting;
    if (adopt && !busy && s.effect && this.catalog.some((e) => e.id === s.effect!.id)) this.hw = { ...s.effect };
  }

  /** Tell the core what the window shows. Call from an effect: it follows every change. */
  sync() {
    if (!this.ready) return;
    const snap = $state.snapshot(this.scene) as Scene;
    store('prizma.scene', snap);
    const wanted = this.source === 'live' && (this.engine === 'live' || this.view === 'light');
    api.enginePreview(wanted ? snap : null).catch(() => {});
    if (!wanted && !this.following) this.frame = null;
  }

  /** Listen to the core and load everything; returns what undoes it. */
  start(): () => void {
    const un = [
      onLock((v) => (this.lock = v)),
      onConnection((c) => {
        this.connected = c;
        this.refresh(this.source === 'hw').catch(() => {});
      }),
      onKbdEvent((ev) => {
        // Fn shortcuts on the keyboard change its own effect
        if (['effect_key', 'brightness_key', 'speed_key'].includes(ev.kind)) setTimeout(() => this.hwTimer === undefined && this.refresh(true), 1500);
      }),
      onEngineFrame((keys) => (this.frame = keys)),
      onEngineMode((mode) => {
        this.engine = mode;
        if (mode === 'live' && this.failed) this.say('');
      }),
      onEngineError((msg) => {
        this.engine = 'preview';
        this.say(errText(msg), true);
      }),
      onAutoState((s) => (this.auto = s)),
      onPrefs((p) => (this.prefs = p)),
      onSceneStarted((s) => {
        this.showScene(s);
        this.engine = 'live';
      }),
    ];
    this.open().catch((e) => this.say(errText(e), true));
    const vis = () => {
      if (document.hidden) this.flush();
      api.setVisible(!document.hidden);
    };
    document.addEventListener('visibilitychange', vis);
    window.addEventListener('pagehide', this.flush);
    return () => {
      un.forEach((p) => p.then((f) => f()));
      document.removeEventListener('visibilitychange', vis);
      window.removeEventListener('pagehide', this.flush);
    };
  }

  private async open() {
    this.layouts = (await api.layouts()).layouts;
    this.catalog = await api.catalog();
    this.layoutId = load<string | null>('prizma.layout', null) ?? (await api.layout().catch(() => 'tr_iso'));
    // the scene on the keyboard (or the one that comes back when it is plugged in) wins over the
    // one this window remembers
    const live = await api.liveScene().catch(() => null);
    const kept = load<Scene | null>('prizma.scene', null);
    const wave = makeEffect(SW.find((s) => s.kind === 'wave')!);
    this.scene = live?.layers?.length ? live : kept?.layers?.length ? kept : sceneOf(wave);
    this.sel = this.scene.layers.length - 1;
    this.saved = await api.scenes().catch(() => []);
    // started from the tray meanwhile: the name this window remembers belongs to another scene
    if (live?.layers?.length && !(kept && sameScene(live, kept))) this.sceneName = this.saved.find((s) => sameScene(s.scene, live))?.name ?? null;
    await this.refresh(true);
    this.source = this.perkey && (live?.layers?.length || !this.connected) ? 'live' : 'hw';
    [this.prefs, this.auto, this.autostart] = await Promise.all([
      api.prefs().catch(() => this.prefs),
      api.autoState().catch(() => this.auto),
      autostartEnabled().catch(() => false),
    ]);
    this.ready = true;
  }
}

export const studio = new Studio();
