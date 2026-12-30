<script lang="ts">
  import type { Rgb } from '../api';
  import { PALETTES } from '../swcatalog';
  import { t, tx } from '../i18n.svelte';

  interface Props {
    /** multi: many colours or a palette. single: exactly one. hw: multicolour or one colour.
     *  brush: one colour or, when empty, the eraser */
    kind: 'multi' | 'single' | 'hw' | 'brush';
    colours: Rgb[];
    onchange: (c: Rgb[]) => void;
  }
  let { kind, colours, onchange }: Props = $props();
  const SWATCHES: Rgb[] = [[255, 40, 40], [255, 130, 20], [255, 215, 60], [60, 230, 90], [40, 200, 255], [60, 90, 255], [200, 60, 255], [255, 255, 255]];
  const RAINBOW = 'linear-gradient(90deg,#ff3030,#ffd23c,#3ce65a,#28c8ff,#4a5cff,#d03cff)';

  const hex = (c: Rgb) => '#' + c.map((v) => Math.round(v).toString(16).padStart(2, '0')).join('');
  const fromHex = (h: string): Rgb => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)) as Rgb;
  const same = (a: Rgb[], b: Rgb[]) => JSON.stringify(a) === JSON.stringify(b);
  const bar = (c: Rgb[]) => (c.length ? `linear-gradient(90deg,${c.map(hex).join(',')}${c.length === 1 ? ',' + hex(c[0]) : ''})` : RAINBOW);
  let known = $derived(PALETTES.some((p) => same(p.colours, colours)));
  const setAt = (i: number, h: string) => onchange(colours.map((c, j) => (j === i ? fromHex(h) : c)));
</script>

<div class="box" role="group" aria-label={t('c.colour')}>
  <span class="lbl">{t(kind === 'brush' ? 'c.brush' : 'c.colour')}</span>
  <div class="row">
    {#if kind === 'multi'}
      {#each PALETTES as p}
        <button class="chip wide" class:on={same(p.colours, colours)} aria-pressed={same(p.colours, colours)} title={tx(p.name)} aria-label={tx(p.name)} style:background={bar(p.colours)} onclick={() => onchange(p.colours)}></button>
      {/each}
      {#if !known}<span class="chip wide on" style:background={bar(colours)}></span>{/if}
      <details>
        <summary title={t('c.edit')} aria-label={t('c.edit')}>
          <svg viewBox="0 0 16 16"><path d="M10.5 2.5l3 3-7.5 7.5H3v-3z" /></svg>
        </summary>
        <div class="pop">
          {#each colours as c, i}
            <label class="chip" style:background={hex(c)}><input type="color" value={hex(c)} aria-label={t('c.own')} oninput={(e) => setAt(i, e.currentTarget.value)} /></label>
          {/each}
          {#if colours.length < 5}<button class="step" aria-label={t('c.add')} title={t('c.add')} onclick={() => onchange([...colours, [255, 255, 255]])}>+</button>{/if}
          {#if colours.length > 1}<button class="step" aria-label={t('c.remove')} title={t('c.remove')} onclick={() => onchange(colours.slice(0, -1))}>−</button>{/if}
        </div>
      </details>
    {:else}
      {#if kind === 'hw'}
        <button class="chip wide" class:on={!colours.length} aria-pressed={!colours.length} title={t('c.multi')} aria-label={t('c.multi')} style:background={RAINBOW} onclick={() => onchange([])}></button>
      {/if}
      {#each SWATCHES as c}
        <button class="chip" class:on={same([c], colours)} aria-pressed={same([c], colours)} aria-label={hex(c)} style:background={hex(c)} onclick={() => onchange([c])}></button>
      {/each}
      <label class="chip own" class:on={colours.length > 0 && !SWATCHES.some((c) => same([c], colours))} title={t('c.own')} style:background={colours.length && !SWATCHES.some((c) => same([c], colours)) ? hex(colours[0]) : 'transparent'}>
        <svg viewBox="0 0 16 16"><path d="M10.5 2.5l3 3-7.5 7.5H3v-3z" /></svg>
        <input type="color" value={colours.length ? hex(colours[0]) : '#ffffff'} aria-label={t('c.own')} oninput={(e) => onchange([fromHex(e.currentTarget.value)])} />
      </label>
      {#if kind === 'brush'}
        <button class="chip own" class:on={!colours.length} aria-pressed={!colours.length} title={t('c.eraser')} aria-label={t('c.eraser')} onclick={() => onchange([])}>
          <svg viewBox="0 0 16 16"><path d="M6 13h8M2.5 9.5 9 3l4 4-6 6H5.500z" /></svg>
        </button>
      {/if}
    {/if}
  </div>
</div>

<style>
  .box { display: grid; gap: 5px; }
  .lbl { font-size: 14px; color: var(--ink-2); }
  .row { display: flex; gap: 6px; align-items: center; }
  .chip { position: relative; display: grid; place-items: center; width: 26px; height: 28px; border-radius: 6px; box-shadow: inset 0 0 0 1px #0002, inset 0 -3px 0 #0004, inset 0 1px 0 #fff6; cursor: pointer; }
  .wide { width: 34px; }
  .chip.on { outline: 2px solid var(--ink); outline-offset: 2px; }
  .own { box-shadow: inset 0 0 0 1.5px var(--line); }
  input { position: absolute; inset: 0; width: 100%; height: 100%; opacity: 0; cursor: pointer; }
  svg { width: 14px; fill: none; stroke: currentColor; stroke-width: 1.3; }
  details { position: relative; }
  summary { display: grid; place-items: center; width: 28px; height: 28px; border-radius: 6px; list-style: none; cursor: pointer; }
  .pop { position: absolute; z-index: 5; bottom: 34px; left: 0; display: flex; gap: 6px; padding: 10px; border-radius: 6px; background: var(--desk); border: 1px solid var(--line); }
  .step { width: 26px; height: 28px; text-align: center; font-size: 18px; line-height: 1; }
</style>
