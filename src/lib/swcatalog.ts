import type { Blend, Layer, Rgb, SavedScene, Scene, SwEffect } from './api';
import { tx, type L } from './i18n.svelte';

export type Group = 'anim' | 'react' | 'audio' | 'system';

export interface SwInfo {
  kind: string;
  name: L;
  group: Group;
  desc: L;
  /** controls this effect uses */
  uses: { colours?: boolean; direction?: string[]; scale?: boolean; paint?: boolean };
  defaults: Partial<SwEffect>;
}

export const GROUPS: { id: Group; name: L }[] = [
  { id: 'anim', name: { tr: 'Animasyonlar', en: 'Animations' } },
  { id: 'react', name: { tr: 'Tuşa basınca', en: 'On key press' } },
  { id: 'audio', name: { tr: 'Müzik', en: 'Music' } },
  { id: 'system', name: { tr: 'Bilgisayar', en: 'Your PC' } },
];

export const SW: SwInfo[] = [
  { kind: 'solid', name: { tr: 'Düz renk', en: 'Solid colour' }, group: 'anim', desc: { tr: 'Seçtiğin tuşlar tek renkte sabit yanar. WASD gibi vurgular için.', en: 'The keys you pick glow in one steady colour. Made for highlights like WASD.' }, uses: { colours: true }, defaults: { colours: [[255, 40, 60]] } },
  { kind: 'paint', name: { tr: 'Tuş tuş boya', en: 'Paint keys' }, group: 'anim', desc: { tr: 'Renk seç, sonra tuşlara tıkla ya da üzerlerinde sürükle.', en: 'Pick a colour, then click keys or drag across them.' }, uses: { paint: true }, defaults: {} },
  { kind: 'wave', name: { tr: 'Gökkuşağı dalgası', en: 'Rainbow wave' }, group: 'anim', desc: { tr: 'Renkler seçtiğin yönde akar.', en: 'Colours flow in the direction you pick.' }, uses: { colours: true, direction: ['right', 'left', 'up', 'down', 'diag', 'out', 'in'], scale: true }, defaults: { direction: 'right' } },
  { kind: 'spiral', name: { tr: 'Sarmal', en: 'Spiral' }, group: 'anim', desc: { tr: 'Renkler ortadan sarmal çizerek döner.', en: 'Colours spin out from the middle in a spiral.' }, uses: { colours: true, direction: ['right', 'left'], scale: true }, defaults: {} },
  { kind: 'aurora', name: { tr: 'Aurora', en: 'Aurora' }, group: 'anim', desc: { tr: 'Kuzey ışıkları gibi yumuşak renk perdeleri.', en: 'Soft curtains of colour, like the northern lights.' }, uses: { colours: true, scale: true }, defaults: { speed: 0.8 } },
  { kind: 'plasma', name: { tr: 'Plazma', en: 'Plasma' }, group: 'anim', desc: { tr: 'Kıvrılan, iç içe geçen renk dalgaları.', en: 'Swirling, interlocking waves of colour.' }, uses: { colours: true, scale: true }, defaults: {} },
  { kind: 'breathe', name: { tr: 'Nefes gradyanı', en: 'Breathing gradient' }, group: 'anim', desc: { tr: 'Renkler arasında nefes alır gibi geçiş yapar.', en: 'Breathes slowly from one colour to the next.' }, uses: { colours: true }, defaults: { colours: [[255, 61, 110], [61, 214, 255]] } },
  { kind: 'stars', name: { tr: 'Yıldız tozu', en: 'Stardust' }, group: 'anim', desc: { tr: 'Tuşlar rastgele yıldız gibi parlar.', en: 'Keys sparkle at random, like stars.' }, uses: { colours: true }, defaults: {} },
  { kind: 'matrix', name: { tr: 'Matrix yağmuru', en: 'Matrix rain' }, group: 'anim', desc: { tr: 'Yeşil karakter yağmuru gibi düşen ışık.', en: 'Light falling like green code rain.' }, uses: { colours: true }, defaults: {} },
  { kind: 'fire', name: { tr: 'Ateş', en: 'Fire' }, group: 'anim', desc: { tr: 'Alt sıradan yükselen alevler.', en: 'Flames rising from the bottom row.' }, uses: { colours: true, scale: true }, defaults: {} },
  { kind: 'ripple', name: { tr: 'Dalga', en: 'Ripple' }, group: 'react', desc: { tr: 'Bastığın tuştan halka yayılır.', en: 'A ring spreads out from every key you press.' }, uses: { colours: true, scale: true }, defaults: {} },
  { kind: 'trail', name: { tr: 'İz', en: 'Trail' }, group: 'react', desc: { tr: 'Bastığın tuş yanar, yavaşça söner.', en: 'Pressed keys light up and slowly fade.' }, uses: { colours: true }, defaults: {} },
  { kind: 'heatmap', name: { tr: 'Isı haritası', en: 'Heatmap' }, group: 'react', desc: { tr: 'En çok bastığın tuşlar kırmızıya döner.', en: 'The keys you use most turn red.' }, uses: {}, defaults: {} },
  { kind: 'spectrum', name: { tr: 'Spektrum', en: 'Spectrum' }, group: 'audio', desc: { tr: 'Her sütun bir frekansı, yükseklik sesi gösterir.', en: 'Each column is a frequency band; its height is the loudness.' }, uses: { colours: true }, defaults: {} },
  { kind: 'bass', name: { tr: 'Bas vuruşu', en: 'Bass pulse' }, group: 'audio', desc: { tr: 'Bas vurdukça klavye ortadan patlar.', en: 'The keyboard bursts from the middle on every bass hit.' }, uses: { colours: true }, defaults: {} },
  { kind: 'vu', name: { tr: 'Ses seviyesi', en: 'VU meter' }, group: 'audio', desc: { tr: 'Ses yükseldikçe ışık ortadan yanlara uzar.', en: 'Light grows from the middle outwards as the sound gets louder.' }, uses: { colours: true }, defaults: {} },
  { kind: 'ambient', name: { tr: 'Ekran rengi', en: 'Screen colour' }, group: 'system', desc: { tr: 'Ekranın her bölgesinin rengi altındaki tuşlara geçer.', en: 'Each part of the screen lends its colour to the keys below it.' }, uses: {}, defaults: { speed: 1 } },
  { kind: 'cpu', name: { tr: 'İşlemci', en: 'Processor' }, group: 'system', desc: { tr: 'İşlemci ne kadar doluysa o kadar tuş yanar. Bir satıra vermek için katman olarak ekle.', en: 'The busier the processor, the more keys light up. Add it as a layer to give it one row.' }, uses: { colours: true }, defaults: {} },
  { kind: 'gpu', name: { tr: 'Ekran kartı', en: 'Graphics card' }, group: 'system', desc: { tr: 'Ekran kartı ne kadar doluysa o kadar tuş yanar.', en: 'The busier the graphics card, the more keys light up.' }, uses: { colours: true }, defaults: {} },
  { kind: 'ram', name: { tr: 'Bellek', en: 'Memory' }, group: 'system', desc: { tr: 'Bellek ne kadar doluysa o kadar tuş yanar.', en: 'The fuller the memory, the more keys light up.' }, uses: { colours: true }, defaults: {} },
];

export const PALETTES: { name: L; colours: Rgb[] }[] = [
  { name: { tr: 'Spektrum', en: 'Spectrum' }, colours: [] },
  { name: { tr: 'Neon', en: 'Neon' }, colours: [[255, 61, 200], [61, 214, 255]] },
  { name: { tr: 'Okyanus', en: 'Ocean' }, colours: [[20, 60, 255], [0, 220, 220], [120, 255, 220]] },
  { name: { tr: 'Gün batımı', en: 'Sunset' }, colours: [[255, 120, 40], [255, 50, 110], [140, 40, 255]] },
  { name: { tr: 'Orman', en: 'Forest' }, colours: [[30, 255, 90], [160, 255, 40], [0, 140, 60]] },
  { name: { tr: 'Ateş', en: 'Fire' }, colours: [[255, 30, 0], [255, 140, 0], [255, 230, 80]] },
  { name: { tr: 'Buz', en: 'Ice' }, colours: [[255, 255, 255], [120, 230, 255], [40, 100, 255]] },
];

export const DIRECTIONS: Record<string, L> = {
  right: { tr: 'Sağa', en: 'Right' },
  left: { tr: 'Sola', en: 'Left' },
  up: { tr: 'Yukarı', en: 'Up' },
  down: { tr: 'Aşağı', en: 'Down' },
  diag: { tr: 'Çapraz', en: 'Diagonal' },
  out: { tr: 'Dışa', en: 'Outwards' },
  in: { tr: 'İçe', en: 'Inwards' },
};

export function makeEffect(info: SwInfo, prev?: SwEffect): SwEffect {
  // a palette the user chose carries over; one plain colour or another effect's default does not
  const old = prev && SW.find((s) => s.kind === prev.kind)?.defaults.colours;
  const carried = prev && prev.colours.length > 1 && JSON.stringify(prev.colours) !== JSON.stringify(old) ? prev.colours : [];
  return {
    kind: info.kind,
    speed: info.defaults.speed ?? prev?.speed ?? 1,
    brightness: prev?.brightness ?? 1,
    colours: info.defaults.colours ?? (info.uses.colours ? carried : []),
    direction: info.defaults.direction ?? (info.uses.direction?.includes(prev?.direction ?? '') ? prev!.direction : info.uses.direction?.[0] ?? 'right'),
    scale: prev?.scale ?? 1,
  };
}

/** Reactive and music layers usually sit on top and only add light. */
export function defaultBlend(kind: string): Blend {
  const g = SW.find((s) => s.kind === kind)?.group;
  return g === 'react' || g === 'audio' ? 'add' : 'normal';
}

export const BLENDS: { id: Blend; name: L; hint: L }[] = [
  { id: 'normal', name: { tr: 'Örter', en: 'Covers' }, hint: { tr: 'Alttaki katmanları örter.', en: 'Covers the layers below.' } },
  { id: 'add', name: { tr: 'Işık ekler', en: 'Adds light' }, hint: { tr: 'Işığını alttakinin üstüne ekler; karanlık yerleri alttakini göstermeye devam eder.', en: 'Adds its light on top; where it is dark, the layer below still shows.' } },
  { id: 'max', name: { tr: 'Parlak olan kalır', en: 'Brighter wins' }, hint: { tr: 'Her tuşta hangisi daha parlaksa o görünür.', en: 'On each key, whichever is brighter wins.' } },
];

export function makeLayer(info: SwInfo, prev?: SwEffect): Layer {
  return { effect: makeEffect(info, prev), opacity: 1, blend: defaultBlend(info.kind), keys: [], visible: true };
}

/** Quick key groups, by layout key id (LayoutKey.ansi; Turkish letters sit on the same ids). */
export const KEY_GROUPS: { id: string; name: L; keys: string[] }[] = [
  { id: 'wasd', name: { tr: 'WASD', en: 'WASD' }, keys: ['W', 'A', 'S', 'D'] },
  { id: 'num', name: { tr: 'Rakamlar', en: 'Numbers' }, keys: ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0', '-', '='] },
  {
    id: 'letters',
    name: { tr: 'Harfler', en: 'Letters' },
    keys: ['Q', 'W', 'E', 'R', 'T', 'Y', 'U', 'I', 'O', 'P', '[', ']', 'A', 'S', 'D', 'F', 'G', 'H', 'J', 'K', 'L', ';', "'", 'ISO#', 'ISO\\', 'Z', 'X', 'C', 'V', 'B', 'N', 'M', ',', '.', '/', '\\'],
  },
  { id: 'mods', name: { tr: 'Kenar tuşları', en: 'Modifiers' }, keys: ['Esc', 'Backspace', 'Tab', 'CapsLock', 'Enter', 'LShift', 'RShift', 'LCtrl', 'LWin', 'LAlt', 'RAlt', 'Fn', 'App', 'RCtrl'] },
  { id: 'space', name: { tr: 'Boşluk', en: 'Space bar' }, keys: ['Space'] },
];

/** What the library shows for painting: there is nothing painted yet. */
export const PAINT_SAMPLE: Record<string, Rgb> = Object.fromEntries([
  ...KEY_GROUPS[2].keys.map((k) => [k, [40, 90, 255]]),
  ...KEY_GROUPS[1].keys.map((k) => [k, [40, 210, 120]]),
  ...KEY_GROUPS[0].keys.map((k) => [k, [255, 50, 50]]),
  ...KEY_GROUPS[3].keys.map((k) => [k, [130, 60, 255]]),
  ['Space', [255, 190, 40]],
]);

/** The same light, whatever the order of the fields or the last digits of a number. */
export function sameScene(a: Scene, b: Scene): boolean {
  const plain = (s: Scene) =>
    JSON.stringify(s, (key, v) => {
      if (typeof v === 'number') return Math.round(v * 1000) / 1000;
      if (key === 'paint' && v && !Object.keys(v).length) return undefined;
      return v && typeof v === 'object' && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort(([x], [y]) => (x < y ? -1 : 1))) : v;
    });
  return plain(a) === plain(b);
}

/** One layer holding a single effect: what the Live view used before layers existed. */
export function sceneOf(effect: SwEffect): { layers: Layer[] } {
  return { layers: [{ effect, opacity: 1, blend: 'normal', keys: [], visible: true }] };
}

/** Names of the keyboard's own (firmware) effects, by catalogue key. */
export const HW_NAMES: Record<string, L> = {
  fixed: { tr: 'Sabit', en: 'Static' },
  respire: { tr: 'Nefes', en: 'Breathing' },
  rainbow: { tr: 'Gökkuşağı', en: 'Rainbow' },
  flash_away: { tr: 'Uçup giden', en: 'Flash away' },
  raindrops: { tr: 'Yağmur damlaları', en: 'Raindrops' },
  rainbow_wheel: { tr: 'Gökkuşağı çarkı', en: 'Rainbow wheel' },
  ripples: { tr: 'Parlayan halkalar', en: 'Shining ripples' },
  stars: { tr: 'Yıldız pırıltısı', en: 'Twinkling stars' },
  shadow: { tr: 'Kaybolan gölge', en: 'Fading shadow' },
  snake: { tr: 'Retro yılan', en: 'Retro snake' },
  neon: { tr: 'Neon akış', en: 'Neon stream' },
  reaction: { tr: 'Tepki', en: 'Reaction' },
  sine: { tr: 'Sinüs dalgası', en: 'Sine wave' },
  scan: { tr: 'Tarama', en: 'Scanning' },
  windmill: { tr: 'Yel değirmeni', en: 'Windmill' },
  waterfall: { tr: 'Renkli şelale', en: 'Colour waterfall' },
  blossom: { tr: 'Çiçek açma', en: 'Blossom' },
  storm: { tr: 'Dönen fırtına', en: 'Rotating storm' },
  collision: { tr: 'Çarpışma', en: 'Collision' },
  perfect: { tr: 'Mükemmel', en: 'Perfect' },
  off: { tr: 'Kapalı', en: 'Off' },
};

/** Display name of a firmware effect (the core's catalogue names are Turkish). */
export const hwName = (e: { key: string; name: string }) => (HW_NAMES[e.key] ? tx(HW_NAMES[e.key]) : e.name);

/** Layout names, by layout id. */
export const LAYOUT_NAMES: Record<string, L> = {
  tr_iso: { tr: 'Türkçe Q (ISO)', en: 'Turkish Q (ISO)' },
  ansi: { tr: 'ABD (ANSI)', en: 'US (ANSI)' },
};

const CODE = 'PRIZMA1:';

/** A scene as text that can be pasted to someone else. */
export function sceneCode(name: string, scene: Scene): string {
  const bytes = new TextEncoder().encode(JSON.stringify({ name, scene }));
  return CODE + btoa(String.fromCharCode(...bytes));
}

/** Read a pasted code; null when it is not one. Only known fields and sane values get through. */
export function readSceneCode(text: string): SavedScene | null {
  try {
    const raw = text.trim();
    if (!raw.startsWith(CODE) || raw.length > 20000) return null;
    const bytes = Uint8Array.from(atob(raw.slice(CODE.length)), (c) => c.charCodeAt(0));
    const d = JSON.parse(new TextDecoder().decode(bytes));
    const num = (v: unknown, min: number, max: number, or: number) => (typeof v === 'number' && isFinite(v) ? Math.max(min, Math.min(max, v)) : or);
    const list = (v: unknown): unknown[] => (Array.isArray(v) ? v : []);
    const rgb = (c: unknown) => [0, 1, 2].map((i) => Math.round(num(list(c)[i], 0, 255, 0))) as Rgb;
    const layers: Layer[] = list(d.scene?.layers).slice(0, 16).flatMap((x) => {
      const l = x as Partial<Layer>;
      const info = SW.find((s) => s.kind === l.effect?.kind);
      if (!info || !l.effect) return [];
      const colours = list(l.effect.colours).slice(0, 5).map(rgb);
      const painted = Object.entries((info.uses.paint && l.effect.paint) || {}).slice(0, 80).filter(([k]) => k.length < 12).map(([k, c]) => [k, rgb(c)]);
      const direction = info.uses.direction?.includes(l.effect.direction) ? l.effect.direction : (info.uses.direction?.[0] ?? 'right');
      return [{
        effect: { kind: info.kind, speed: num(l.effect.speed, 0.2, 3, 1), brightness: num(l.effect.brightness, 0.05, 1, 1), colours, direction, scale: num(l.effect.scale, 0.4, 3, 1), ...(painted.length ? { paint: Object.fromEntries(painted) } : {}) },
        opacity: num(l.opacity, 0, 1, 1),
        blend: BLENDS.some((b) => b.id === l.blend) ? l.blend! : 'normal',
        keys: list(l.keys).filter((k): k is string => typeof k === 'string' && k.length < 12).slice(0, 80),
        visible: l.visible !== false,
      }];
    });
    const name = typeof d.name === 'string' ? d.name.trim().slice(0, 40) : '';
    return layers.length && name ? { name, scene: { layers } } : null;
  } catch {
    return null;
  }
}
