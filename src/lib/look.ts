// How software effects and scenes look in thumbnails. The real frames come from the Rust engine;
// these are small stand-ins with the same character.
import type { Rgb, Scene, SwEffect } from './api';
import { hsv, simPresses, type KeyGeo } from './preview';

const clamp = (v: number) => Math.max(0, Math.min(1, v));
const mix = (a: Rgb, b: Rgb, t: number): Rgb => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
const dim = (c: Rgb, k: number): Rgb => [c[0] * k, c[1] * k, c[2] * k];
function ramp(stops: Rgb[], t: number): Rgb {
  if (stops.length === 1) return stops[0];
  const u = clamp(t) * (stops.length - 1);
  const i = Math.min(stops.length - 2, Math.floor(u));
  return mix(stops[i], stops[i + 1], u - i);
}
/** Cyclic palette lookup; no colours = full spectrum. */
const pal = (cols: Rgb[], u: number): Rgb => {
  if (!cols.length) return hsv(u);
  const f = ((u % 1) + 1) % 1;
  return ramp([...cols, cols[0]], f);
};
const HEAT: Rgb[] = [[40, 2, 0], [190, 20, 0], [255, 70, 0], [255, 150, 20], [255, 215, 90]];

export function swShade(e: SwEffect, k: KeyGeo, t: number, keys: KeyGeo[], span: [number, number] = [0, 1]): Rgb {
  const { cx: x, cy: y, seed: s } = k;
  const tt = t * e.speed;
  const c = e.colours;
  const out = (): Rgb => {
    switch (e.kind) {
      case 'solid': return c[0] ?? [255, 255, 255];
      case 'wave': {
        const a = { left: 1 - x, up: 1 - y, down: y, diag: (x + y * 0.4) / 1.4 }[e.direction] ?? x;
        return pal(c, a * 0.9 - tt * 0.25);
      }
      case 'spiral': return pal(c, Math.atan2(y - 0.5, (x - 0.5) * 2.4) / 6.283 + Math.hypot((x - 0.5) * 2.4, y - 0.5) * 0.4 - tt * 0.2);
      case 'aurora': return ramp(c.length ? c : [[0, 190, 120], [20, 240, 170], [40, 110, 255], [120, 50, 230]], 0.5 + 0.5 * Math.sin(x * 5 + y * 2 + tt * 0.8));
      case 'plasma': return ramp(c.length ? c : [[255, 40, 140], [120, 40, 255], [30, 190, 255]], 0.5 + 0.5 * Math.sin(x * 7 + Math.cos(y * 4 + tt) * 2));
      case 'breathe': return dim(c[0] ?? [255, 90, 130], 0.6 + 0.4 * Math.cos(tt * 1.6));
      case 'stars': {
        const f = (s * 3.7 + tt * 0.3) % 1;
        return dim(c.length ? pal(c, s) : [235, 240, 255], f > 0.65 ? (f - 0.6) * 2.4 : 0.05);
      }
      case 'matrix': {
        const d = (((y - ((Math.floor(x * 14) * 0.37) % 1) - tt * 0.5) % 1) + 1) % 1;
        return dim(c[0] ?? [20, 255, 70], 0.05 + d * d * 0.95);
      }
      case 'fire': return ramp(c.length ? c : HEAT, y * 0.95 + (s - 0.5) * 0.38 + Math.sin(x * 9 + tt * 5 + s * 6) * 0.1);
      case 'ripple': {
        const d = Math.hypot((x - 0.42) * 2.6, y - 0.5);
        const r = t ? (tt * 0.7) % 1.8 : 0.62;
        return dim(c.length ? pal(c, d * 0.4) : [60, 200, 255], 0.04 + Math.exp(-((d - r) ** 2) * 26));
      }
      case 'trail': {
        let v = 0.05;
        for (const p of simPresses(keys, t + 9, 0.3)) if (Math.hypot(p.x - x, p.y - y) < 0.02) v = Math.max(v, 1 - (t + 9 - p.t) / 2);
        return dim(c.length ? pal(c, s) : [255, 120, 60], v);
      }
      case 'heatmap': return ramp([[0, 20, 90], [0, 150, 220], [70, 230, 90], [255, 210, 40], [255, 40, 20]], 1 - Math.hypot((x - 0.38) * 2.2, (y - 0.45) * 1.3) + (s - 0.5) * 0.3);
      case 'spectrum': return 1 - y < 0.35 + 0.45 * Math.abs(Math.sin(x * 8 + 1 + tt * 2) * Math.cos(x * 3 + tt)) ? pal(c, x * 0.8) : [8, 8, 12];
      case 'bass': return dim(pal(c.length ? c : [[255, 40, 170]], 0), 0.05 + clamp(1 - Math.hypot((x - 0.5) * 2, y - 0.5) * 1.1) * (0.8 + 0.2 * Math.cos(tt * 7)));
      case 'vu': {
        const d = Math.abs(x - 0.5) * 2;
        return d < 0.6 + 0.2 * Math.sin(tt * 5) ? (c.length ? pal(c, d) : hsv(0.33 - d * 0.33)) : [8, 8, 10];
      }
      case 'ambient': return ramp([[250, 150, 70], [230, 80, 90], [60, 80, 170], [30, 120, 190]], x * 0.7 + y * 0.3 + Math.sin(tt * 0.5) * 0.1);
      case 'cpu': case 'gpu': case 'ram': {
        const p = clamp((x - span[0]) / Math.max(0.01, span[1] - span[0]));
        const v = { cpu: 0.45, gpu: 0.72, ram: 0.6 }[e.kind] + (t ? 0.12 * Math.sin(tt * 1.5) : 0);
        return dim(c.length ? pal(c, p * 0.8) : hsv(0.36 - p * 0.36), p <= v ? 1 : 0.05);
      }
      default: return [0, 0, 0];
    }
  };
  return dim(out(), e.brightness);
}

/** Colours of a whole scene, layers blended the way the engine does it. */
export function sceneShade(scene: Scene, keys: KeyGeo[], t: number): Rgb[] {
  const out: Rgb[] = keys.map(() => [0, 0, 0]);
  for (const l of scene.layers) {
    if (!l.visible) continue;
    const mine = keys.filter((k) => !l.keys.length || l.keys.includes(k.id));
    if (!mine.length) continue;
    const span: [number, number] = [Math.min(...mine.map((k) => k.cx)), Math.max(...mine.map((k) => k.cx))];
    for (const k of mine) {
      const c = swShade(l.effect, k, t, keys, span);
      const b = out[k.index];
      out[k.index] = l.blend === 'normal' ? mix(b, c, l.opacity) : (b.map((v, i) => (l.blend === 'add' ? Math.min(255, v + c[i] * l.opacity) : Math.max(v, c[i] * l.opacity))) as Rgb);
    }
  }
  return out;
}
