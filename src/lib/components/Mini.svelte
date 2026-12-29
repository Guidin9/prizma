<script lang="ts">
  import { onMount } from 'svelte';
  import type { Rgb } from '../api';
  import { ROWS, cellsOf, type KeyGeo } from '../preview';

  interface Props {
    keys: KeyGeo[];
    bounds: [number, number, number, number];
    /** colours of all keys at time t; t = 0 is the still picture */
    paint: (t: number) => Rgb[];
    /** animate (pointer over the button) */
    run?: boolean;
  }
  let { keys, bounds, paint, run = false }: Props = $props();
  let canvas: HTMLCanvasElement;
  let light: HTMLCanvasElement | undefined;
  let size = $state({ w: 0, h: 0 });

  let cells = $derived(cellsOf(keys));

  /** The big keyboard in small: light between and through dark caps, a lit legend on each. */
  function draw(t: number) {
    if (!size.w) return;
    const ctx = canvas.getContext('2d')!;
    const dpr = window.devicePixelRatio || 1;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const RIM = 6;
    const pad = (size.w * 0.05) / 1.1; // room for the light around the case
    const [x0, y0] = [bounds[0] - 5 - RIM, ROWS[0] - 4.6 - RIM];
    const s = (size.w - 2 * pad) / (bounds[2] + 5 + RIM - x0);
    const h = (ROWS[4] + 31.9 + RIM - y0) * s;
    const X = (v: number) => pad + (v - x0) * s;
    const Y = (v: number) => pad + (v - y0) * s;
    const colours = paint(t);
    const rgb = (i: number, k = 1) => `rgb(${colours[i].map((v) => Math.min(255, v * k) | 0).join()})`;
    const lights = (c2: CanvasRenderingContext2D, grow: number) => keys.forEach((_, i) => {
      if (Math.max(...colours[i]) < 30) return;
      c2.fillStyle = rgb(i);
      for (const [a, c, d, e] of cells[i]) c2.fillRect(X(a) - grow, Y(c) - grow, (d - a) * s + 2 * grow, (e - c) * s + 2 * grow);
    });
    // a canvas filter runs once per drawing call, so the lights are blurred as one small picture
    const Q = 0.5;
    light ??= document.createElement('canvas');
    light.width = Math.ceil(size.w * Q);
    light.height = Math.ceil(size.h * Q);
    const lc = light.getContext('2d')!;
    lc.setTransform(Q, 0, 0, Q, 0, 0);
    lights(lc, pad * 0.35);
    ctx.clearRect(0, 0, size.w, size.h);
    ctx.filter = `blur(${Math.min(5, pad * 0.45) * dpr}px)`; // light on the desk
    ctx.globalAlpha = 0.75;
    ctx.drawImage(light, 0, 0, light.width / Q, light.height / Q);
    ctx.globalAlpha = 1;
    ctx.filter = 'none';
    ctx.fillStyle = '#17181a';
    ctx.beginPath();
    ctx.roundRect(pad, pad, size.w - 2 * pad, h, Math.max(3.5, 6 * s));
    ctx.fill();
    ctx.save();
    ctx.beginPath();
    ctx.roundRect(X(bounds[0] - 6), Y(ROWS[0] - 5.6), (bounds[2] - bounds[0] + 12) * s, (ROWS[4] - ROWS[0] + 38.5) * s, Math.max(2, 4 * s));
    ctx.clip();
    lights(ctx, 0.3);
    ctx.restore();
    // each cap: lit face, bright edge where the light comes out, dark line to the next one
    const gap = Math.max(1.1, 0.35 / s);
    const edge = Math.max(2.4, 0.75 / s);
    const big = s > 0.42;
    keys.forEach((k, i) => {
      const [r, g, b] = colours[i];
      const m = Math.max(r, g, b) / 255;
      const at = cells[i];
      const shape = (inset: number, foot: number) => {
        ctx.beginPath();
        const [u, l] = at;
        const rad = 3.6 * s;
        if (l) {
          ctx.roundRect(X(u[0] + inset), Y(u[1] + inset), (u[2] - u[0] - 2 * inset) * s, (u[3] - u[1] - 2 * inset) * s, [rad, rad, 0, rad]);
          ctx.roundRect(X(l[0] + inset), Y(u[3] - inset) - 0.5, (l[2] - l[0] - 2 * inset) * s, (l[3] - u[3] - foot) * s + 0.5, [0, 0, rad, rad]);
        } else ctx.roundRect(X(u[0] + inset), Y(u[1] + inset), (u[2] - u[0] - 2 * inset) * s, (u[3] - u[1] - 2 * inset - foot) * s, rad);
        ctx.fill();
      };
      const mix = (k: number, lift: number) => `rgb(${[r, g, b].map((v) => Math.min(255, v * k + lift) | 0).join()})`;
      ctx.fillStyle = mix(1, 26 + 40 * m); // slopes, full of light
      shape(gap, 0);
      ctx.fillStyle = mix(big ? 0.42 : 0.66, 20); // face
      shape(gap + edge, big ? 3 : 1.5);
      if (big) {
        ctx.fillStyle = `rgb(${[r, g, b].map((v) => (96 * (1 - m) + (v * 0.5 + 127) * m) | 0).join()})`;
        const [a, c, d] = at[0];
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.font = `700 ${(k.name.length > 1 ? 7 : 12) * s}px 'Familjen Grotesk Variable', sans-serif`;
        if (k.id === 'Space') ctx.fillRect(X((a + d) / 2 - 17), Y(c + 10), 34 * s, 2.5 * s);
        else ctx.fillText(k.name, X((a + d) / 2), Y(c + 13));
      }
    });
  }

  onMount(() => {
    const ro = new ResizeObserver(() => {
      const dpr = window.devicePixelRatio || 1;
      const w = canvas.clientWidth;
      const h = canvas.clientHeight;
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
      size = { w, h };
    });
    ro.observe(canvas);
    return () => ro.disconnect();
  });

  $effect(() => {
    if (!run) {
      draw(0);
      return;
    }
    let raf = 0;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const t0 = performance.now();
    const frame = (now: number) => {
      timer = setTimeout(() => (raf = requestAnimationFrame(frame)), 45);
      draw(0.001 + (now - t0) / 1000);
    };
    raf = requestAnimationFrame(frame);
    return () => {
      cancelAnimationFrame(raf);
      clearTimeout(timer);
    };
  });
</script>

<canvas bind:this={canvas} aria-hidden="true"></canvas>

<style>
  canvas { display: block; aspect-ratio: 2.44; margin: 0 -5%; width: 110%; }
</style>
