<script lang="ts">
  import type { HwEffect, Rgb, Scene } from '../api';
  import type { KeyGeo } from '../preview';
  import { GROUPS, PAINT_SAMPLE, SW, hwName, makeEffect, sceneOf } from '../swcatalog';
  import { i18n, t, tx } from '../i18n.svelte';
  import { HW_OFF, hwColours, studio as s } from '../studio.svelte';
  import Mini from './Mini.svelte';
  import Thumb from './Thumb.svelte';

  let { geo }: { geo: { layout: string; keys: KeyGeo[]; bounds: [number, number, number, number] } } = $props();

  /** `scene`: drawn by the engine. `paint`: a likeness of an effect the keyboard draws itself. */
  interface Item { id: string; name: string; group: string; scene?: Scene; paint?: (t: number) => Rgb[] }
  const LIVE = SW.map((info) => {
    const e = makeEffect(info);
    return { id: info.kind, name: info.name, group: info.group as string, scene: sceneOf(info.uses.paint ? { ...e, paint: PAINT_SAMPLE } : e) };
  });
  let own = $derived(
    s.catalog.filter((c) => c.id !== HW_OFF).map((c) => {
      const e: HwEffect = { id: c.id, colour: null, speed: 3, brightness: 4, reverse: false };
      // the still picture is the moment with the most light: some effects are dark in between
      let [still, best] = [0, -1];
      for (let at = 2; at < 6; at += 0.35) {
        const sum = hwColours(e, geo.keys, at).reduce((a, k) => a + k[0] + k[1] + k[2], 0);
        if (sum > best) [best, still] = [sum, at];
      }
      return { c, paint: (time: number) => hwColours(e, geo.keys, still + time) };
    }),
  );
  let items = $derived.by((): Item[] => [
    ...(s.perkey ? LIVE.map((l) => ({ ...l, name: tx(l.name) })) : []),
    ...own.map((o) => ({ id: `hw${o.c.id}`, name: hwName(o.c), group: 'hw', paint: o.paint })),
  ]);

  let filter: string = $state('all');
  let query = $state('');
  let hover: string | null = $state(null);
  let list: HTMLDivElement | undefined = $state();
  const fold = (x: string) => x.toLocaleLowerCase(i18n.lang).normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/ı/g, 'i');
  let words = $derived([
    ['all', t('fx.all')],
    ...(s.favs.length ? [['fav', t('fx.fav')]] : []),
    ...(s.perkey ? [...GROUPS.map((g) => [g.id, tx(g.name)]), ['hw', t('fx.hwShort')]] : []),
  ]);
  let chosen = $derived(words.some((w) => w[0] === filter) ? filter : 'all');
  /** "All" is shown under headings; a single group or a search is one plain grid. */
  let sections = $derived.by(() => {
    const q = fold(query.trim());
    if (q || chosen !== 'all') {
      const shown = items.filter((i) => (q ? fold(i.name).includes(q) : chosen === 'fav' ? s.favs.includes(i.id) : i.group === chosen));
      return shown.length ? [{ id: chosen, name: '', items: shown }] : [];
    }
    const heads = [...GROUPS.map((g) => ({ id: g.id as string, name: tx(g.name) })), { id: 'hw', name: t('fx.hw') }];
    return heads.map((h) => ({ ...h, items: items.filter((i) => i.group === h.id) })).filter((h) => h.items.length);
  });
  let current = $derived(s.source === 'hw' ? `hw${s.hw.id}` : s.layer?.effect.kind);
</script>

<div class="find">
  <input class="field" type="search" placeholder={t('fx.find')} aria-label={t('fx.find')} bind:value={query} />
  {#if words.length > 1}
    <div class="words">
      {#each words as [id, name] (id)}
        <button class:on={!query && chosen === id} aria-pressed={!query && chosen === id} onclick={() => { filter = id; query = ''; list?.scrollTo(0, 0); }}>{name}</button>
      {/each}
    </div>
  {/if}
</div>
<div class="library" bind:this={list}>
  {#if !s.perkey}<p class="muted">{t('fx.noLive')}</p>{/if}
  {#each sections as sec (sec.id)}
    {#if sec.name}<h3>{sec.name}</h3>{/if}
    <div class="grid">
      {#each sec.items as it (it.id)}
        {@const fav = s.favs.includes(it.id)}
        <div class="fx" role="presentation" onpointerenter={() => (hover = it.id)} onpointerleave={() => (hover = null)}>
          <button class="go" aria-pressed={current === it.id} onclick={() => s.pick(it.id)}>
            {#if it.scene}<Thumb scene={it.scene} layout={geo.layout} keys={geo.keys} bounds={geo.bounds} run={hover === it.id} />{:else}<Mini keys={geo.keys} bounds={geo.bounds} paint={it.paint!} run={hover === it.id} />{/if}
            <span class:on={current === it.id}>{it.name}</span>
          </button>
          <button class="star" class:on={fav} aria-pressed={fav} title={fav ? t('fx.removeFav') : t('fx.addFav')} aria-label={`${it.name}: ${fav ? t('fx.removeFav') : t('fx.addFav')}`} onclick={() => s.toggleFav(it.id)}>
            <svg viewBox="0 0 16 16"><path d="M8 1.8l1.9 4 4.3.5-3.2 3 .9 4.3L8 11.4l-3.9 2.2.9-4.3-3.2-3 4.3-.5z" /></svg>
          </button>
        </div>
      {/each}
    </div>
  {:else}
    <p class="muted">{t('fx.none')}</p>
  {/each}
</div>

<style>
  .find { display: grid; gap: 14px; padding: 6px 24px 16px; border-bottom: 1px solid var(--line); }
  .library { flex: 1; min-height: 0; overflow-y: scroll; padding: 0 12px 28px 24px; }
  h3 { position: sticky; top: 0; z-index: 1; padding: 16px 0 10px; background: var(--desk); }
  .muted, .grid:first-child { padding-top: 16px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(112px, 1fr)); gap: 16px; }
  .fx { position: relative; }
  .go { display: grid; gap: 3px; width: 100%; font-size: 14px; line-height: 1.2; }
  .go :global(canvas) { transition: transform 90ms; }
  .go:active :global(canvas) { transform: scale(0.97); }
  .go span { justify-self: start; }
  .go span.on { font-weight: 700; text-decoration: underline; text-decoration-thickness: 2px; text-underline-offset: 4px; }
  .star { position: absolute; right: 3px; top: 3px; width: 24px; height: 24px; display: grid; place-items: center; color: #fff; background: #101113; border-radius: 0 3px 0 4px; opacity: 0; }
  .fx:hover .star, .star:focus-visible, .star.on { opacity: 1; }
  .star svg { width: 15px; fill: none; stroke: currentColor; stroke-width: 1.2; }
  .star.on svg { fill: currentColor; }
</style>
