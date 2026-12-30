<script lang="ts">
  import { onMount } from 'svelte';
  import type { Rgb } from '../api';
  import { ROWS, cellsOf, type Cell, type KeyGeo } from '../preview';

  interface Props {
    keys: KeyGeo[];
    bounds: [number, number, number, number];
    /** colours of all keys right now (t in seconds) */
    paint: (t: number) => Rgb[];
    lock: boolean;
    /** key ids to outline (the selected layer's keys); null = none */
    mask?: string[] | null;
    /** when set, clicking and dragging over keys changes them: (key id, add or take away) */
    onpaint?: ((id: string, add: boolean) => void) | null;
    /** a stroke begins on this key: true = it adds keys */
    onstroke?: (id: string) => boolean;
  }
  let { keys, bounds, paint, lock, mask = null, onpaint = null, onstroke = () => true }: Props = $props();

  let host: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  // the light may reach past the stage: under the title bar and behind the effect name
  const TOP = 56;
  const BOTTOM = 120;
  const LOW = 0.25; // light is drawn at a quarter of the size: blurring it there is cheap
  const GAP = 0.95; // half the gap between two caps
  const RIM = 5; // case around the caps
  let view = { s: 1, ox: 0, oy: 0 };

  // Drawn after the real K617 (black, Turkish): two-tone caps that nearly touch, light coming up
  // through the narrow gaps, shine-through legends near the top, printed second legends below.
  const BLACK = new Set(['Esc', '5', '6', '7', '8', 'Backspace', 'Tab', 'CapsLock', 'Enter', 'LShift', 'ISO\\', 'RShift', 'LCtrl', 'LWin', 'LAlt', 'RAlt', 'Fn', 'App', 'RCtrl']);
  const SECOND_TR: Record<string, string> = { '1': '!', '2': "' £", '3': '^ #', '4': '+ $', '5': '% ½', '6': '&', '7': '/ {', '8': '( [', '9': ') ]', '0': '= }', '-': '? \\', '=': '_ |', Q: '@', E: '€', '[': '¨', ']': '~', 'ISO\\': '> |', '/': ':', 'ISO#': '; `' };
  const SECOND_US: Record<string, string> = { '1': '!', '2': '@', '3': '#', '4': '$', '5': '%', '6': '^', '7': '&', '8': '*', '9': '(', '0': ')', '-': '_', '=': '+', '[': '{', ']': '}', '\\': '|', ';': ':', "'": '"', ',': '<', '.': '>', '/': '?' };
  let cells = $derived(cellsOf(keys));

  /** Outline of a key pulled in from its cell; two cells make the L of the ISO Enter. */
  function outline(at: Cell[], l: number, t: number, r: number, b: number): [number, number][] {
    const u = at[0];
    if (at.length === 1) return [[u[0] + l, u[1] + t], [u[2] - r, u[1] + t], [u[2] - r, u[3] - b], [u[0] + l, u[3] - b]];
    const w = at[1];
    return [[u[0] + l, u[1] + t], [u[2] - r, u[1] + t], [u[2] - r, w[3] - b], [w[0] + l, w[3] - b], [w[0] + l, u[3] - b], [u[0] + l, u[3] - b]];
  }
  const X = (v: number) => view.ox + v * view.s;
  const Y = (v: number) => view.oy + v * view.s;
  function trace(c: CanvasRenderingContext2D, pts: [number, number][], radius: number) {
    c.beginPath();
    pts.forEach((p, i) => {
      const q = pts[(i + 1) % pts.length];
      const prev = pts[(i + pts.length - 1) % pts.length];
      if (!i) c.moveTo((X(prev[0]) + X(p[0])) / 2, (Y(prev[1]) + Y(p[1])) / 2);
      c.arcTo(X(p[0]), Y(p[1]), X(q[0]), Y(q[1]), radius * view.s);
    });
    c.closePath();
  }

  function keyAt(ev: PointerEvent): KeyGeo | null {
    const b = canvas.getBoundingClientRect();
    const x = (ev.clientX - b.left - view.ox) / view.s;
    const y = (ev.clientY - b.top - view.oy) / view.s;
    const i = cells.findIndex((at) => at.some((c) => x >= c[0] && x < c[2] && y >= c[1] && y < c[3]));
    return keys[i] ?? null;
  }
  // one stroke adds or removes, decided by the first key it touches
  let stroke: { add: boolean; done: Set<string> } | null = null;
  function down(ev: PointerEvent) {
    const k = onpaint && keyAt(ev);
    if (!k || !onpaint) return;
    canvas.setPointerCapture(ev.pointerId);
    stroke = { add: onstroke(k.id), done: new Set([k.id]) };
    onpaint(k.id, stroke.add);
  }
  function move(ev: PointerEvent) {
    if (!onpaint || !stroke) return;
    const k = keyAt(ev);
    if (k && !stroke.done.has(k.id)) {
      stroke.done.add(k.id);
      onpaint(k.id, stroke.add);
    }
  }
  const up = () => (stroke = null);

  onMount(() => {
    const ctx = canvas.getContext('2d')!;
    const mk = () => document.createElement('canvas');
    const [caps, body, light, under, spill, marks, glow, tint] = [mk(), mk(), mk(), mk(), mk(), mk(), mk(), mk()];
    let W = 0;
    let H = 0;
    let dpr = 1;
    let drawn: KeyGeo[] | null = null;
    let desk = '';
    let raf = 0;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let shown = ''; // what the canvas shows now; the same again is not drawn again

    const box = (c: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) => {
      c.beginPath();
      c.roundRect(x, y, w, h, r);
    };

    /** Symbols the real caps carry instead of words; false = the legend is text. */
    function symbol(c: CanvasRenderingContext2D, id: string, x: number, y: number): boolean {
      const { s } = view;
      const line = (...p: number[]) => {
        c.beginPath();
        for (let i = 0; i < p.length; i += 2) c.lineTo(x + p[i] * s, y + p[i + 1] * s);
        c.stroke();
      };
      c.lineWidth = 1.5 * s;
      c.lineJoin = c.lineCap = 'round';
      if (id === 'Backspace') {
        line(6, 0, -6, 0);
        line(-3, -3, -6, 0, -3, 3);
      } else if (id === 'Enter') {
        line(6, -3.5, 6, 1, -6, 1);
        line(-3, -2, -6, 1, -3, 4);
      } else if (id === 'Tab') {
        line(-6, -2, 5, -2);
        line(3, -4, 5, -2, 3, 0);
        line(6, 3, -5, 3);
        line(-3, 1, -5, 3, -3, 5);
      } else if (id === 'LShift' || id === 'RShift') {
        line(0, -4.5, 5, 0.5, 2, 0.5, 2, 4, -2, 4, -2, 0.5, -5, 0.5, 0, -4.5);
      } else if (id === 'LWin') {
        for (const [a, b] of [[-4.2, -4.2], [0.4, -4.2], [-4.2, 0.4], [0.4, 0.4]]) c.fillRect(x + a * s, y + b * s, 3.8 * s, 3.8 * s);
      } else if (id === 'App') {
        c.lineWidth = 1.1 * s;
        c.strokeRect(x - 4 * s, y - 4.5 * s, 8 * s, 9 * s);
        for (const d of [-2, 0, 2]) line(-1.8, d, 1.8, d);
      } else if (id === 'Space') {
        box(c, x - 17 * s, y - 1.2 * s, 34 * s, 2.4 * s, 1.2 * s);
        c.fill();
      } else return false;
      return true;
    }

    /** The parts that never change: the caps and the legends printed on them. */
    function drawCaps() {
      const { s } = view;
      const c = caps.getContext('2d')!;
      c.setTransform(dpr, 0, 0, dpr, 0, 0);
      c.clearRect(0, 0, W, H);
      const second = keys.some((k) => k.id === 'ISO#') ? SECOND_TR : SECOND_US;
      keys.forEach((k, i) => {
        const at = cells[i];
        const dark = BLACK.has(k.id);
        const y0 = at[0][1];
        const y1 = at[at.length - 1][3];
        const x0 = Math.min(...at.map((r) => r[0]));
        const x1 = Math.max(...at.map((r) => r[2]));
        const down = (stops: [number, string][]) => {
          const g = c.createLinearGradient(0, Y(y0), 0, Y(y1));
          for (const [p, col] of stops) g.addColorStop(p, col);
          return g;
        };
        // the four slopes of the cap; the one facing the user catches the least light
        const low = 1 - 8 / (y1 - y0);
        trace(c, outline(at, GAP, GAP, GAP, GAP), 3);
        c.fillStyle = down(dark ? [[0, '#26272a'], [low, '#1a1b1d'], [low + 0.02, '#141517'], [1, '#0a0b0c']] : [[0, '#4b4d51'], [low, '#393b3f'], [low + 0.02, '#2f3134'], [1, '#1e1f22']]);
        c.fill();
        // the face, a shallow dish: darker at the sides, light along its upper edge
        const face = outline(at, 4.6, 2.4, 4.6, 7.6);
        trace(c, face, 3.2);
        c.fillStyle = down(dark ? [[0, '#232427'], [low, '#2c2d31']] : [[0, '#4a4c51'], [low, '#585a60']]);
        c.fill();
        const dish = c.createLinearGradient(X(x0 + 4.6), 0, X(x1 - 4.6), 0);
        const rim = Math.min(0.45, 9 / (x1 - x0));
        dish.addColorStop(0, 'rgba(0,0,0,.26)');
        dish.addColorStop(rim, 'rgba(0,0,0,0)');
        dish.addColorStop(1 - rim, 'rgba(0,0,0,0)');
        dish.addColorStop(1, 'rgba(0,0,0,.2)');
        c.fillStyle = dish;
        c.fill();
        c.strokeStyle = down([[0, dark ? 'rgba(255,255,255,.13)' : 'rgba(255,255,255,.2)'], [0.4, 'rgba(255,255,255,.03)'], [low, 'rgba(255,255,255,.1)'], [1, 'rgba(255,255,255,.1)']]);
        c.lineWidth = Math.max(0.7, 0.45 * s);
        c.stroke();
        if (second[k.id]) {
          c.fillStyle = 'rgba(255,255,255,.4)';
          c.textAlign = 'center';
          c.textBaseline = 'middle';
          c.font = `600 ${6.4 * s}px 'Familjen Grotesk Variable', sans-serif`;
          c.fillText(second[k.id], X((at[0][0] + at[0][2]) / 2), Y(y0 + 22.5));
        }
      });
    }

    /** All legends in white. Each frame colours them in one go instead of writing 60 texts. */
    function drawMarks() {
      const { s } = view;
      const c = marks.getContext('2d')!;
      c.setTransform(dpr, 0, 0, dpr, 0, 0);
      c.clearRect(0, 0, W, H);
      c.fillStyle = c.strokeStyle = '#fff';
      c.textAlign = 'center';
      c.textBaseline = 'middle';
      keys.forEach((k, i) => {
        const u = cells[i][0];
        const x = X((u[0] + u[2]) / 2);
        const y = Y(u[1] + 10.6);
        if (symbol(c, k.id, x, y)) return;
        c.font = `700 ${(k.name.length > 1 ? 8 : 11.5) * s}px 'Familjen Grotesk Variable', sans-serif`;
        c.fillText(k.name, x, y);
      });
    }

    function drawBody() {
      const { s } = view;
      const c = body.getContext('2d')!;
      c.setTransform(dpr, 0, 0, dpr, 0, 0);
      c.clearRect(0, 0, W, H);
      const [x, y, w, h] = caseBox();
      c.save();
      c.shadowColor = getComputedStyle(document.documentElement).getPropertyValue('--shadow');
      c.shadowBlur = 30 * dpr;
      c.shadowOffsetY = 14 * dpr;
      const g = c.createLinearGradient(0, y, 0, y + h);
      g.addColorStop(0, '#3a3b3f');
      g.addColorStop(0.03, '#232427');
      g.addColorStop(0.96, '#1a1b1d');
      g.addColorStop(1, '#0d0e0f');
      c.fillStyle = g;
      box(c, x, y, w, h, 5 * s);
      c.fill();
      c.restore();
    }
    const caseBox = (): Cell => {
      const [l, t, r, b] = [bounds[0] - 5 - RIM, ROWS[0] - 4.6 - RIM, bounds[2] + 5 + RIM, ROWS[4] + 31.9 + RIM];
      return [X(l), Y(t), (r - l) * view.s, (b - t) * view.s];
    };

    function layout() {
      dpr = window.devicePixelRatio || 1;
      W = host.clientWidth;
      H = host.clientHeight;
      if (!W || !H) return;
      for (const c of [canvas, caps, body, marks, glow]) {
        c.width = Math.round(W * dpr);
        c.height = Math.round(H * dpr);
      }
      for (const c of [light, under, spill, tint]) {
        c.width = Math.max(1, Math.round(W * LOW));
        c.height = Math.max(1, Math.round(H * LOW));
      }
      const bw = bounds[2] - bounds[0] + 10 + 2 * RIM;
      const bh = ROWS[4] - ROWS[0] + 36.5 + 2 * RIM;
      const s = Math.min((W - 64) / bw, (H - TOP - BOTTOM - 36) / bh, 3);
      view = { s, ox: (W - bw * s) / 2 - (bounds[0] - 5 - RIM) * s, oy: TOP + (H - TOP - BOTTOM - bh * s) / 2 - (ROWS[0] - 4.6 - RIM) * s };
      drawn = keys;
      drawCaps();
      drawMarks();
      desk = ''; // the body is drawn again on the next frame
      shown = '';
    }

    const ro = new ResizeObserver(layout);
    ro.observe(host);

    const frame = (now: number) => {
      timer = setTimeout(() => (raf = requestAnimationFrame(frame)), 30);
      if (document.hidden || !W) return;
      if (drawn !== keys) layout();
      const { s } = view;
      const colours = paint(now / 1000);
      if (lock) {
        const i = keys.findIndex((k) => k.id === 'Fn');
        if (i >= 0) colours[i] = [255, 255, 255];
      }

      const theme = document.documentElement.dataset.desk ?? 'light';
      const next = theme + mask?.join() + colours.map((c) => ((c[0] << 16) | (c[1] << 8) | c[2]).toString(36)).join();
      if (next === shown) return;
      shown = next;

      // the light, small: once tight (on the plate, under the caps) and once wide (on the desk)
      const l = light.getContext('2d')!;
      l.setTransform(LOW, 0, 0, LOW, 0, 0);
      l.clearRect(0, 0, W, H);
      keys.forEach((_, i) => {
        const [r, g, b] = colours[i];
        l.fillStyle = `rgb(${r | 0},${g | 0},${b | 0})`;
        for (const [a, c, d, e] of cells[i]) l.fillRect(X(a), Y(c), (d - a) * s, (e - c) * s);
      });
      const blur = (to: HTMLCanvasElement, px: number) => {
        const c = to.getContext('2d')!;
        c.clearRect(0, 0, to.width, to.height);
        c.filter = `blur(${px * LOW}px)`;
        c.drawImage(light, 0, 0);
        c.filter = 'none';
      };
      blur(under, 3.5 * s);
      blur(spill, 46);

      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, W, H);
      ctx.globalAlpha = 0.8;
      ctx.drawImage(spill, 0, 6, W, H);
      ctx.globalAlpha = 1;
      if (desk !== theme) {
        desk = theme;
        drawBody();
      }
      ctx.drawImage(body, 0, 0, W, H);
      const [bx, by, bw, bh] = caseBox();
      const e = (RIM - 1) * s;
      ctx.save();
      box(ctx, bx + e, by + e, bw - 2 * e, bh - 2 * e, 3.5 * s);
      ctx.clip();
      ctx.fillStyle = '#131416';
      ctx.fillRect(bx, by, bw, bh);
      ctx.globalCompositeOperation = 'lighter'; // the plate is white: the gaps look brighter than the LED
      ctx.drawImage(under, 0, 0, W, H);
      ctx.globalAlpha = 0.55;
      ctx.drawImage(under, 0, 0, W, H);
      ctx.restore();
      ctx.drawImage(caps, 0, 0, W, H);
      // a little of the light catches the slopes of the caps
      ctx.save();
      box(ctx, bx, by, bw, bh, 5 * s);
      ctx.clip();
      ctx.globalCompositeOperation = 'lighter';
      ctx.globalAlpha = 0.045;
      ctx.drawImage(under, 0, 0, W, H);
      ctx.restore();

      // legends let the light through; an unlit one is still faintly readable
      const tc = tint.getContext('2d')!;
      tc.setTransform(LOW, 0, 0, LOW, 0, 0);
      keys.forEach((_, i) => {
        const [r, g, b] = colours[i];
        const m = Math.max(r, g, b) / 255;
        const f = (v: number) => (118 * (1 - m) + (v * 0.6 + 102) * m) | 0;
        tc.fillStyle = `rgb(${f(r)},${f(g)},${f(b)})`;
        for (const [a, c, d, e] of cells[i]) tc.fillRect(X(a), Y(c), (d - a) * s, (e - c) * s);
      });
      const gc = glow.getContext('2d')!;
      gc.setTransform(dpr, 0, 0, dpr, 0, 0);
      gc.globalCompositeOperation = 'copy';
      gc.drawImage(marks, 0, 0, W, H);
      gc.globalCompositeOperation = 'source-in';
      gc.drawImage(tint, 0, 0, W, H);
      ctx.drawImage(glow, 0, 0, W, H);

      if (!mask) return;
      ctx.strokeStyle = '#fff';
      ctx.lineWidth = 2.5;
      keys.forEach((k, i) => {
        if (!mask.includes(k.id)) return;
        trace(ctx, outline(cells[i], 1.2, 1.2, 1.2, 1.2), 3);
        ctx.stroke();
      });
    };
    raf = requestAnimationFrame(frame);
    document.fonts?.ready.then(layout);
    return () => {
      cancelAnimationFrame(raf);
      clearTimeout(timer);
      ro.disconnect();
    };
  });
</script>

<div class="host" bind:this={host}>
  <canvas bind:this={canvas} class:picking={!!onpaint} aria-hidden="true" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}></canvas>
</div>

<style>
  .host { position: absolute; inset: -56px 0 -120px; }
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; }
  .picking { cursor: crosshair; touch-action: none; }
</style>
