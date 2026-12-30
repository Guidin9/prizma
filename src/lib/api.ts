import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export type Rgb = [number, number, number];

export interface EffectInfo {
  id: number;
  key: string;
  name: string;
  animated: boolean;
  colour: boolean;
}

export interface HwEffect {
  id: number;
  colour: Rgb | null;
  speed: number; // 1..5
  brightness: number; // 0..4
  reverse: boolean;
}

export interface Status {
  connected: boolean;
  /** false: this keyboard has no per-key channel, only its own effects work */
  perkey: boolean;
  lock: boolean | null;
  effect: HwEffect | null;
  /** settings the keyboard keeps for every effect; each effect remembers its own */
  stored: HwEffect[];
  engine: 'off' | 'preview' | 'live';
  error: string | null;
}

export interface SwEffect {
  kind: string;
  speed: number; // 0.25..3
  brightness: number; // 0..1
  colours: Rgb[]; // empty = full spectrum
  direction: string;
  scale: number;
  /** `paint` only: colour of each painted key, by key id; the others show the layers below */
  paint?: Record<string, Rgb>;
}

/** How a layer combines with the layers below it. */
export type Blend = 'normal' | 'add' | 'max';

export interface Layer {
  effect: SwEffect;
  opacity: number; // 0..1
  blend: Blend;
  /** key ids (LayoutKey.ansi) the layer covers; empty = whole keyboard */
  keys: string[];
  visible: boolean;
}

/** Layers bottom first. */
export interface Scene {
  layers: Layer[];
}

export interface SavedScene {
  name: string;
  scene: Scene;
}

export interface KbdEvent {
  kind: 'fn_down' | 'fn_up' | 'lock_toggle' | 'effect_key' | 'brightness_key' | 'speed_key' | 'other';
  raw: number[];
}

/** Show `scene` (its name) while the program `exe` is in front. */
export interface Rule {
  exe: string;
  scene: string;
}

/** Show `scene` between two times of day, in minutes since midnight. */
export interface TimeRule {
  from: number;
  to: number;
  scene: string;
}

/** Small lights on top of any live scene. */
export interface StatusPrefs {
  volume: boolean;
  mic: boolean;
  caps: boolean;
}

export interface Prefs {
  brightness: number; // 0.1..1, scales every live scene
  dark_with_screen: boolean; // go dark while the screen is switched off
  dark_on_lock: boolean;
  idle_min: number; // 0 = never
  rules: Rule[];
  times: TimeRule[];
  status: StatusPrefs;
  fine: boolean; // levels between the LED steps, for slow changes in dim light
}

/** What the light does on its own right now. */
export interface AutoState {
  dark: '' | 'off' | 'screen' | 'locked' | 'idle';
  /** scene Prizma shows on its own (null = the user's light), and why: a program or a time */
  scene: string | null;
  exe: string | null;
  until: number | null; // minute of the day
}

export const api = {
  prefs: () => invoke<Prefs>('prefs_get'),
  setPrefs: (prefs: Prefs) => invoke<Prefs>('prefs_set', { prefs }),
  autoState: () => invoke<AutoState>('auto_state'),
  lightOff: (off: boolean) => invoke<void>('light_off', { off }),
  openPrograms: () => invoke<string[]>('open_programs'),
  diagnostics: () => invoke<string>('diagnostics'),
  status: () => invoke<Status>('status'),
  catalog: () => invoke<EffectInfo[]>('effect_catalog'),
  layouts: async () => JSON.parse(await invoke<string>('layouts')) as { layouts: Layout[] },
  applyEffect: (effect: HwEffect) => invoke<HwEffect>('apply_effect', { effect }),
  layout: () => invoke<string>('get_layout'),
  /** pictures drawn by the engine: per scene a still and `frames` more, RGB bytes per key */
  thumbs: async (layout: string, scenes: Scene[], frames: number) => new Uint8Array(await invoke<ArrayBuffer>('thumbs', { layout, scenes, frames })),
  setLayout: (id: string) => invoke<void>('set_layout', { id }),
  setVisible: (visible: boolean) => invoke<void>('set_visible', { visible }),
  enginePreview: (scene: Scene | null) => invoke<void>('engine_preview', { scene }),
  engineStart: (scene: Scene) => invoke<void>('engine_start', { scene }),
  engineStop: () => invoke<HwEffect>('engine_stop'),
  scenes: () => invoke<SavedScene[]>('scenes_list'),
  setLanguage: (lang: 'tr' | 'en') => invoke<void>('set_language', { lang }),
  saveScene: (name: string, scene: Scene) => invoke<SavedScene[]>('scene_save', { name, scene }),
  renameScene: (from: string, to: string) => invoke<SavedScene[]>('scene_rename', { from, to }),
  deleteScene: (name: string) => invoke<SavedScene[]>('scene_delete', { name }),
  /** the scene left running (kept across restarts and replugs), null when live mode was stopped */
  liveScene: () => invoke<Scene | null>('live_scene'),
};

/** The core started the live scene again by itself (Prizma started, keyboard plugged back in). */
export function onEngineMode(cb: (mode: Status['engine']) => void): Promise<UnlistenFn> {
  return listen<Status['engine']>('engine-mode', (e) => cb(e.payload));
}

export const onAutoState = (cb: (s: AutoState) => void) => listen<AutoState>('auto-state', (e) => cb(e.payload));
export const onPrefs = (cb: (p: Prefs) => void) => listen<Prefs>('prefs', (e) => cb(e.payload));
/** A scene was picked from the tray menu. */
export const onSceneStarted = (cb: (s: SavedScene) => void) => listen<SavedScene>('scene-started', (e) => cb(e.payload));

export function onEngineFrame(cb: (keys: Rgb[]) => void): Promise<UnlistenFn> {
  return listen<Rgb[]>('engine-frame', (e) => cb(e.payload));
}

export function onEngineError(cb: (msg: string) => void): Promise<UnlistenFn> {
  return listen<string>('engine-error', (e) => cb(e.payload));
}

export function onLock(cb: (lock: boolean | null) => void): Promise<UnlistenFn> {
  return listen<boolean | null>('kbd-lock', (e) => cb(e.payload));
}

export function onConnection(cb: (connected: boolean) => void): Promise<UnlistenFn> {
  return listen<boolean>('kbd-connection', (e) => cb(e.payload));
}

export function onKbdEvent(cb: (ev: KbdEvent) => void): Promise<UnlistenFn> {
  return listen<KbdEvent>('kbd-event', (e) => cb(e.payload));
}

export interface LayoutKey {
  name: string;
  ansi: string;
  leds: number[];
  rects: [number, number, number, number][];
}

export interface Layout {
  id: string;
  name: string;
  keys: LayoutKey[];
}

export const sameEffect = (a: HwEffect | null, b: HwEffect | null) =>
  !!a &&
  !!b &&
  a.id === b.id &&
  a.speed === b.speed &&
  a.brightness === b.brightness &&
  a.reverse === b.reverse &&
  JSON.stringify(a.colour) === JSON.stringify(b.colour);
