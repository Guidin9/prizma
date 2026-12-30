<script lang="ts">
  import type { Blend, Layer } from '../api';
  import type { KeyGeo } from '../preview';
  import { BLENDS, KEY_GROUPS, SW } from '../swcatalog';
  import { pct, t, tx } from '../i18n.svelte';
  import { studio as s } from '../studio.svelte';
  import Slider from './Slider.svelte';
  import Thumb from './Thumb.svelte';

  let { geo }: { geo: { layout: string; keys: KeyGeo[]; bounds: [number, number, number, number] } } = $props();
  let layers = $derived(s.scene.layers);
  const OWN = '*'; // keys picked one by one

  const setAt = (i: number, patch: Partial<Layer>) => s.setScene({ layers: layers.map((l, j) => (j === i ? { ...l, ...patch } : l)) });
  function move(i: number, by: number) {
    const j = i + by;
    const next = [...layers];
    [next[i], next[j]] = [next[j], next[i]];
    s.setScene({ layers: next });
    if (s.sel === i) s.sel = j;
    else if (s.sel === j) s.sel = i;
  }
  function remove(i: number) {
    const left = layers.length - 1;
    s.setScene({ layers: layers.filter((_, j) => j !== i) });
    s.sel = Math.max(0, Math.min(s.sel > i ? s.sel - 1 : s.sel, left - 1));
  }
  const nameOf = (l: Layer) => tx(SW.find((x) => x.kind === l.effect.kind)?.name ?? { tr: l.effect.kind, en: l.effect.kind });
  const groupOf = (ids: string[]) => KEY_GROUPS.find((g) => g.keys.length === ids.length && g.keys.every((k) => ids.includes(k)));
  function where(l: Layer) {
    if (l.effect.kind === 'paint') return t('lp.nKeys', { n: Object.keys(l.effect.paint ?? {}).length });
    if (!l.keys.length) return t('lp.allKeys');
    const g = groupOf(l.keys);
    return g ? tx(g.name) : t('lp.nKeys', { n: l.keys.length });
  }
  let area = $derived(!s.layer.keys.length ? '' : (groupOf(s.layer.keys)?.id ?? OWN));
</script>

<section aria-label={t('c.layers')}>
  <ol>
    {#each layers.map((l, i) => ({ l, i })).reverse() as { l, i } (i)}
      <li class:on={i === s.sel} class:off={!l.visible}>
        <button class="pick" aria-current={i === s.sel} onclick={() => { s.sel = i; s.picking = false; }}>
          <span class="mini"><Thumb scene={{ layers: [{ ...l, blend: 'normal', opacity: 1, visible: true }] }} layout={geo.layout} keys={geo.keys} bounds={geo.bounds} /></span>
          <span class="txt"><b>{nameOf(l)}</b><span>{where(l)}</span></span>
        </button>
        <button class="ic" aria-label={l.visible ? t('lp.hide') : t('lp.show')} title={l.visible ? t('lp.hide') : t('lp.show')} onclick={() => setAt(i, { visible: !l.visible })}>
          <svg viewBox="0 0 16 16"><path d="M1.5 8s2.4-4.5 6.5-4.5S14.5 8 14.5 8 12.1 12.5 8 12.5 1.5 8 1.5 8Z" /><circle cx="8" cy="8" r="2" />{#if !l.visible}<path d="M2 2l12 12" />{/if}</svg>
        </button>
        <button class="ic" aria-label={t('lp.up')} title={t('lp.up')} disabled={i === layers.length - 1} onclick={() => move(i, 1)}><svg viewBox="0 0 16 16"><path d="M8 12.5v-9M4.5 7 8 3.5 11.5 7" /></svg></button>
        <button class="ic" aria-label={t('lp.down')} title={t('lp.down')} disabled={i === 0} onclick={() => move(i, -1)}><svg viewBox="0 0 16 16"><path d="M8 3.5v9M4.5 9 8 12.5 11.5 9" /></svg></button>
        <button class="ic" aria-label={t('lp.remove')} title={t('lp.remove')} disabled={layers.length < 2} onclick={() => remove(i)}><svg viewBox="0 0 16 16"><path d="M4 4l8 8M12 4l-8 8" /></svg></button>
      </li>
    {/each}
  </ol>
  <div class="opts">
    {#if s.layer.effect.kind !== 'paint'}
      <label><span>{t('lp.where')}</span>
        <select class="field" value={area} onchange={(e) => { s.picking = e.currentTarget.value === OWN; if (!s.picking) setAt(s.sel, { keys: [...(KEY_GROUPS.find((g) => g.id === e.currentTarget.value)?.keys ?? [])] }); }}>
          <option value="">{t('lp.allKeys')}</option>
          {#each KEY_GROUPS as g (g.id)}<option value={g.id}>{tx(g.name)}</option>{/each}
          <option value={OWN}>{area === OWN ? t('lp.nKeys', { n: s.layer.keys.length }) : t('lp.pick')}</option>
        </select>
      </label>
      <button class="text" aria-pressed={s.picking} onclick={() => (s.picking = !s.picking)}>{t('lp.pick')}</button>
    {/if}
    {#if s.sel > 0}
      <label><span>{t('lp.blend')}</span>
        <select class="field" value={s.layer.blend} title={tx(BLENDS.find((b) => b.id === s.layer.blend)!.hint)} onchange={(e) => setAt(s.sel, { blend: e.currentTarget.value as Blend })}>
          {#each BLENDS as b (b.id)}<option value={b.id}>{tx(b.name)}</option>{/each}
        </select>
      </label>
      <Slider label={t('lp.opacity')} value={s.layer.opacity} min={0} max={1} step={0.05} show={pct(s.layer.opacity)} onchange={(v) => setAt(s.sel, { opacity: v })} />
    {/if}
  </div>
  <button class="text add" disabled={layers.length >= 16} onclick={s.addLayer}>{t('lp.add')}</button>
</section>

<style>
  section { flex: none; display: grid; gap: 14px; padding: 6px 24px 18px; margin-bottom: 14px; border-bottom: 1px solid var(--line); }
  ol { max-height: 176px; overflow-y: auto; margin: 0; padding: 0; list-style: none; }
  li { display: flex; align-items: center; border-bottom: 1px solid var(--line); }
  .pick { flex: 1; min-width: 0; display: flex; align-items: center; gap: 12px; padding: 5px 0; }
  .mini { width: 66px; flex: none; }
  .txt { display: grid; min-width: 0; line-height: 1.25; }
  .txt b { font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .txt span { font-size: 14px; color: var(--ink-2); }
  .on .txt b { font-weight: 700; text-decoration: underline; text-decoration-thickness: 2px; text-underline-offset: 3px; }
  .off .pick { opacity: 0.45; }
  .ic { width: 25px; height: 32px; display: grid; place-items: center; border-radius: 4px; }
  .ic:hover:enabled { background: var(--desk-2); }
  .ic svg { width: 15px; fill: none; stroke: currentColor; stroke-width: 1.3; }
  .opts { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); align-items: end; gap: 12px 16px; }
  .opts label { display: grid; gap: 5px; font-size: 14px; color: var(--ink-2); }
  .opts select { width: 100%; height: 30px; padding: 0 28px 0 11px; font-weight: 600; color: var(--ink); text-overflow: ellipsis; }
  .opts button, .add { height: 30px; padding: 0 11px; font-size: 14px; }
  .add { justify-self: start; }
</style>
