<script lang="ts">
  import type { Layer, Scene } from '../api';
  import type { KeyGeo } from '../preview';
  import { sceneShade } from '../look';
  import { BLENDS, KEY_GROUPS, SW } from '../swcatalog';
  import { t, tx } from '../i18n.svelte';
  import Mini from './Mini.svelte';
  import Slider from './Slider.svelte';

  interface Props {
    scene: Scene;
    selected: number;
    keys: KeyGeo[];
    bounds: [number, number, number, number];
    painting: boolean;
    onscene: (s: Scene) => void;
    onselect: (i: number) => void;
    onpainting: (on: boolean) => void;
    onadd: () => void;
  }
  let { scene, selected, keys, bounds, painting, onscene, onselect, onpainting, onadd }: Props = $props();
  let layer = $derived(scene.layers[selected] ?? scene.layers[0]);

  const setAt = (i: number, patch: Partial<Layer>) => onscene({ layers: scene.layers.map((l, j) => (j === i ? { ...l, ...patch } : l)) });
  function move(i: number, by: number) {
    const j = i + by;
    const layers = [...scene.layers];
    [layers[i], layers[j]] = [layers[j], layers[i]];
    onscene({ layers });
    if (selected === i) onselect(j);
    else if (selected === j) onselect(i);
  }
  function remove(i: number) {
    const left = scene.layers.length - 1;
    onscene({ layers: scene.layers.filter((_, j) => j !== i) });
    onselect(Math.max(0, Math.min(selected > i ? selected - 1 : selected, left - 1)));
  }
  const nameOf = (l: Layer) => tx(SW.find((s) => s.kind === l.effect.kind)?.name ?? { tr: l.effect.kind, en: l.effect.kind });
  const isGroup = (ids: string[], g: string[]) => g.length === ids.length && g.every((k) => ids.includes(k));
  function where(ids: string[]) {
    if (!ids.length) return t('lp.allKeys');
    const g = KEY_GROUPS.find((g) => isGroup(ids, g.keys));
    return g ? tx(g.name) : t('lp.nKeys', { n: ids.length });
  }
</script>

<section class="layers" aria-label={t('c.layers')}>
  <div class="list">
  <ol>
    {#each scene.layers.map((l, i) => ({ l, i })).reverse() as { l, i } (i)}
      <li class:on={i === selected} class:off={!l.visible}>
        <button class="pick" aria-current={i === selected} onclick={() => onselect(i)}>
          <span class="mini"><Mini {keys} {bounds} paint={(t) => sceneShade({ layers: [{ ...l, blend: 'normal', opacity: 1, visible: true }] }, keys, t)} /></span>
          <span class="txt"><b>{nameOf(l)}</b><span>{where(l.keys)}</span></span>
        </button>
        <button class="ic" aria-label={l.visible ? t('lp.hide') : t('lp.show')} title={l.visible ? t('lp.hide') : t('lp.show')} onclick={() => setAt(i, { visible: !l.visible })}>
          <svg viewBox="0 0 16 16"><path d="M1.5 8s2.4-4.5 6.5-4.5S14.5 8 14.5 8 12.1 12.5 8 12.5 1.5 8 1.5 8Z" /><circle cx="8" cy="8" r="2" />{#if !l.visible}<path d="M2 2l12 12" />{/if}</svg>
        </button>
        <button class="ic" aria-label={t('lp.up')} title={t('lp.up')} disabled={i === scene.layers.length - 1} onclick={() => move(i, 1)}><svg viewBox="0 0 16 16"><path d="M8 12.5v-9M4.5 7 8 3.5 11.5 7" /></svg></button>
        <button class="ic" aria-label={t('lp.down')} title={t('lp.down')} disabled={i === 0} onclick={() => move(i, -1)}><svg viewBox="0 0 16 16"><path d="M8 3.5v9M4.5 9 8 12.5 11.5 9" /></svg></button>
        <button class="ic" aria-label={t('lp.remove')} title={t('lp.remove')} disabled={scene.layers.length < 2} onclick={() => remove(i)}><svg viewBox="0 0 16 16"><path d="M4 4l8 8M12 4l-8 8" /></svg></button>
      </li>
    {/each}
  </ol>
  <button class="text" disabled={scene.layers.length >= 16} onclick={onadd}>{t('lp.add')}</button>
  </div>
  <div class="opts">

  <div class="opt">
    <h3>{t('lp.where')}</h3>
    <div class="words">
      <button class:on={!layer.keys.length && !painting} onclick={() => { onpainting(false); setAt(selected, { keys: [] }); }}>{t('lp.allKeys')}</button>
      {#each KEY_GROUPS as g (g.id)}
        <button class:on={isGroup(layer.keys, g.keys)} onclick={() => setAt(selected, { keys: [...g.keys] })}>{tx(g.name)}</button>
      {/each}
      <button class:on={painting} aria-pressed={painting} onclick={() => onpainting(!painting)}>{t('lp.pick')}</button>
    </div>
  </div>
  {#if selected > 0}
    <div class="mix">
    <div class="opt">
      <h3>{t('lp.blend')}</h3>
      <div class="words">
        {#each BLENDS as b (b.id)}
          <button class:on={layer.blend === b.id} title={tx(b.hint)} onclick={() => setAt(selected, { blend: b.id })}>{tx(b.name)}</button>
        {/each}
      </div>
    </div>
    <Slider label={t('lp.opacity')} value={layer.opacity} min={0} max={1} step={0.05} show={`%${Math.round(layer.opacity * 100)}`} onchange={(v) => setAt(selected, { opacity: v })} />
    </div>
  {/if}
  </div>
</section>

<style>
  .layers { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 32px; padding: 20px 32px 0; }
  .list { display: grid; align-content: start; justify-items: start; gap: 12px; }
  .opts { display: grid; align-content: start; gap: 16px; }
  .opt { display: grid; gap: 7px; }
  .mix { display: grid; grid-template-columns: auto minmax(80px, 1fr); gap: 20px; }
  @media (max-height: 780px) { .layers { padding-top: 14px; } .opts { gap: 12px; } }
  ol { width: 100%; max-height: 214px; overflow-y: auto; margin: 0; padding: 0; list-style: none; }
  li { display: flex; align-items: center; border-top: 1px solid var(--line); }
  li:last-child { border-bottom: 1px solid var(--line); }
  .pick { flex: 1; min-width: 0; display: flex; align-items: center; gap: 12px; padding: 6px 0; }
  .mini { width: 74px; flex: none; }
  .txt { display: grid; min-width: 0; line-height: 1.25; }
  .txt b { font-weight: 500; }
  .txt span { font-size: 14px; color: var(--ink-2); }
  .on .txt b { font-weight: 700; text-decoration: underline; text-decoration-thickness: 2px; text-underline-offset: 3px; }
  .off .pick { opacity: 0.45; }
  .ic { width: 26px; height: 32px; display: grid; place-items: center; border-radius: 4px; }
  .ic:hover:enabled { background: var(--desk-2); }
  .ic svg { width: 15px; fill: none; stroke: currentColor; stroke-width: 1.3; }
</style>
