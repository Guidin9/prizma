// Pictures of effects and scenes, drawn by the engine that also lights the keyboard, so what the
// list promises is what the keyboard shows.
import { api, type Rgb, type Scene } from './api';

export const FPS = 20;
const MOVIE = 6 * FPS;
const cache = new Map<string, Promise<Uint8Array>>();

function get(layout: string, scene: string, frames: number): Promise<Uint8Array> {
  const key = `${layout} ${frames} ${scene}`;
  let hit = cache.get(key);
  if (!hit) {
    hit = api.thumbs(layout, [JSON.parse(scene) as Scene], frames);
    hit.catch(() => cache.delete(key));
    cache.set(key, hit);
    if (cache.size > 160) cache.delete(cache.keys().next().value!);
  }
  return hit;
}

/** One picture; `scene` is its JSON. */
export const still = (layout: string, scene: string) => get(layout, scene, 0);
/** The same picture and the seconds after it. */
export const movie = (layout: string, scene: string) => get(layout, scene, MOVIE);

/** Colours of all `n` keys in frame `f` (wraps around). */
export function colours(px: Uint8Array | null, n: number, f = 0): Rgb[] {
  const frames = px ? Math.floor(px.length / (n * 3)) : 0;
  const o = frames ? (Math.floor(f) % frames) * n * 3 : 0;
  return Array.from({ length: n }, (_, i) => (frames ? [px![o + i * 3], px![o + i * 3 + 1], px![o + i * 3 + 2]] : [0, 0, 0]) as Rgb);
}
