<script lang="ts">
  import { untrack } from 'svelte';
  import type { Rgb, Scene } from '../api';
  import type { KeyGeo } from '../preview';
  import { FPS, colours, movie, still } from '../thumbs';
  import Mini from './Mini.svelte';

  interface Props {
    scene: Scene;
    layout: string;
    keys: KeyGeo[];
    bounds: [number, number, number, number];
    /** move (pointer over it) */
    run?: boolean;
  }
  let { scene, layout, keys, bounds, run = false }: Props = $props();
  let json = $derived(JSON.stringify(scene));
  let px: Uint8Array | null = $state.raw(null);
  let film: Uint8Array | null = $state.raw(null);

  $effect(() => {
    const [l, s] = [layout, json];
    film = null;
    // while a slider is being dragged the old picture stays; the first one comes at once
    const id = setTimeout(async () => {
      const got = await still(l, s).catch(() => null);
      if (got && l === layout && s === json) px = got;
    }, untrack(() => px) ? 160 : 0);
    return () => clearTimeout(id);
  });
  $effect(() => {
    if (!run || film) return;
    const [l, s] = [layout, json];
    movie(l, s).then((got) => { if (l === layout && s === json) film = got; }).catch(() => {});
  });
  const paint = (t: number): Rgb[] => (t && film ? colours(film, keys.length, t * FPS) : colours(px, keys.length));
</script>

<Mini {keys} {bounds} {paint} run={run && !!film} />
