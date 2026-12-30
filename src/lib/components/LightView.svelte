<script lang="ts">
  import type { KeyGeo } from '../preview';
  import { t } from '../i18n.svelte';
  import { studio as s } from '../studio.svelte';
  import Board from './Board.svelte';
  import Controls from './Controls.svelte';
  import LayersPanel from './LayersPanel.svelte';
  import Library from './Library.svelte';

  let { geo }: { geo: { layout: string; keys: KeyGeo[]; bounds: [number, number, number, number] } } = $props();
  let live = $derived(s.source === 'live');
  let mask = $derived(live && (s.layersOpen || s.picking) && s.layer.keys.length ? s.layer.keys : null);
</script>

<div class="light">
  <main>
    <div class="stage">
      <Board keys={geo.keys} bounds={geo.bounds} paint={s.paint} lock={!!s.lock} {mask} onstroke={s.stroke} onpaint={s.picking || s.painting ? s.touch : null} />
    </div>

    <div class="now">
      <h1 title={s.title}>{s.title}</h1>
      {#if s.picking}<button class="solid" onclick={() => (s.picking = false)}>{t('st.done')}</button>{/if}
      {#if live}
        {#if s.past.length}<button class="text" title={`${t('c.undo')} (Ctrl+Z)`} aria-label={t('c.undo')} onclick={() => s.travel(true)}><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 6.5h6.5a3.5 3.5 0 0 1 0 7H6M3 6.5 6 3.5M3 6.5l3 3" /></svg></button>{/if}
        <button class="text" onclick={() => (s.changed && s.origin ? s.saveScene(s.origin.name) : s.goto('scenes'))}><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 2.5h8v11l-4-3-4 3z" /></svg>{s.changed ? t('sc.update') : t('sc.save')}</button>
        <button class="text" aria-expanded={s.layersOpen} onclick={() => { s.layersOpen = !s.layersOpen; s.picking = false; }}><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2 14 5.2 8 8.4 2 5.2zM2.5 8.4 8 11.3l5.5-2.9M2.5 11.2 8 14l5.5-2.8" /></svg>{t('c.layers')}{#if s.scene.layers.length > 1}&nbsp;({s.scene.layers.length}){/if}</button>
      {/if}
      <button class="solid" disabled={!s.connected} onclick={s.toggleOff}><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2v6M4.6 4.2a5 5 0 1 0 6.8 0" /></svg>{s.auto.dark === 'off' ? t('c.on') : t('c.off')}</button>
    </div>
    <p class="status" class:bad={s.failed} role="status" title={s.status}>{s.status}</p>
    <Controls />
  </main>

  <aside>
    {#if live && s.layersOpen}<LayersPanel {geo} />{/if}
    <Library {geo} />
  </aside>
</div>

<style>
  .light { display: grid; grid-template-columns: minmax(0, 1fr) clamp(330px, 32vw, 520px); min-height: 0; }
  /* Only the stage gives way when the window is small. Everything below it keeps its height, so the
     keyboard stands still while effects, layers and messages change. */
  main { display: flex; flex-direction: column; min-height: 0; min-width: 0; padding-bottom: 18px; }
  .stage { position: relative; z-index: 0; flex: 1 1 0; min-height: 200px; }
  .now { position: relative; z-index: 1; flex: none; display: flex; align-items: center; gap: 12px; height: 44px; padding: 0 32px; }
  h1 { flex: 1; min-width: 0; font-size: 36px; line-height: 1.15; font-weight: 600; letter-spacing: -0.025em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .status { position: relative; z-index: 1; flex: none; height: 21px; margin: 4px 32px 0; color: var(--ink-2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .status.bad { color: var(--bad); font-weight: 600; }
  aside { display: flex; flex-direction: column; min-height: 0; border-left: 1px solid var(--line); }
  @media (max-width: 1240px) {
    h1 { font-size: 26px; }
    .now { gap: 9px; }
    .now button { padding: 0 10px; font-size: 14px; }
  }
</style>
