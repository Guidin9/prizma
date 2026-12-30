<script lang="ts">
  import { DIRECTIONS } from '../swcatalog';
  import { i18n, pct, t, tx } from '../i18n.svelte';
  import { studio as s } from '../studio.svelte';
  import Colours from './Colours.svelte';
  import Slider from './Slider.svelte';

  const STILL = ['solid', 'paint', 'cpu', 'gpu', 'ram']; // nothing here has a speed
  const times = (v: number) => `${v.toLocaleString(i18n.lang, { maximumFractionDigits: 1 })}x`;
</script>

<div class="controls">
  {#if s.source === 'hw'}
    {#if s.hwInfo?.colour}<Colours kind="hw" colours={s.hw.colour ? [s.hw.colour] : []} onchange={(c) => s.changeHw({ colour: c[0] ?? null })} />{/if}
    {#if s.hwInfo?.animated}
      <label class="dir"><span>{t('c.direction')}</span>
        <select class="field" value={s.hw.reverse ? '1' : ''} onchange={(e) => s.changeHw({ reverse: !!e.currentTarget.value })}><option value="">{t('c.normal')}</option><option value="1">{t('c.reverse')}</option></select>
      </label>
      <div class="sl"><Slider label={t('c.speed')} value={s.hw.speed} min={1} max={5} step={1} show={`${s.hw.speed} / 5`} onchange={(v) => s.changeHw({ speed: v })} /></div>
    {/if}
    <div class="sl"><Slider label={t('c.brightness')} value={s.hw.brightness} min={0} max={4} step={1} show={`${s.hw.brightness + 1} / 5`} onchange={(v) => s.changeHw({ brightness: v })} /></div>
  {:else if s.layer}
    {@const e = s.layer.effect}
    {#if s.sw.uses.paint}
      <Colours kind="brush" colours={s.brush ? [s.brush] : []} onchange={(c) => (s.brush = c[0] ?? null)} />
      <div class="acts"><button class="text" onclick={s.paintAll} disabled={!s.brush}>{t('c.paintAll')}</button><button class="text" onclick={() => s.editEffect({ paint: {} }, true)} disabled={!Object.keys(e.paint ?? {}).length}>{t('c.clear')}</button></div>
    {/if}
    {#if s.sw.uses.colours}<Colours kind={s.sw.kind === 'solid' ? 'single' : 'multi'} colours={e.colours} onchange={(c) => s.editEffect({ colours: c })} />{/if}
    {#if s.sw.uses.direction}
      <label class="dir"><span>{t('c.direction')}</span>
        <select class="field" value={e.direction} onchange={(ev) => s.editEffect({ direction: ev.currentTarget.value })}>{#each s.sw.uses.direction as d (d)}<option value={d}>{tx(DIRECTIONS[d])}</option>{/each}</select>
      </label>
    {/if}
    {#if !STILL.includes(s.sw.kind)}<div class="sl"><Slider label={t('c.speed')} value={e.speed} min={0.2} max={3} step={0.1} show={times(e.speed)} onchange={(v) => s.editEffect({ speed: v })} /></div>{/if}
    {#if s.sw.uses.scale}<div class="sl"><Slider label={t('c.size')} value={e.scale} min={0.4} max={3} step={0.1} show={times(e.scale)} onchange={(v) => s.editEffect({ scale: v })} /></div>{/if}
    <div class="sl"><Slider label={t('c.brightness')} value={e.brightness} min={0.05} max={1} step={0.05} show={pct(e.brightness)} onchange={(v) => s.editEffect({ brightness: v })} /></div>
  {/if}
</div>

<style>
  /* room for the fullest effect, always: one row on a wide window, two on a narrow one */
  .controls { position: relative; z-index: 2; flex: none; display: flex; flex-wrap: wrap; align-content: flex-start; align-items: flex-start; gap: 12px 24px; height: 74px; padding: 16px 32px 0; }
  .sl { flex: 1 1 90px; max-width: 220px; }
  .dir { display: grid; gap: 5px; font-size: 14px; color: var(--ink-2); }
  .dir select { height: 29px; padding: 0 30px 0 11px; font-weight: 600; color: var(--ink); }
  .acts { display: flex; gap: 8px; padding-top: 24px; }
  .acts button { height: 28px; padding: 0 11px; font-size: 14px; }
  @media (max-width: 1300px) { .controls { height: 142px; } }
</style>
