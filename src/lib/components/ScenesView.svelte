<script lang="ts">
  import type { SavedScene, Scene } from '../api';
  import type { KeyGeo } from '../preview';
  import { readSceneCode, sceneCode } from '../swcatalog';
  import { t } from '../i18n.svelte';
  import { studio as s } from '../studio.svelte';
  import Thumb from './Thumb.svelte';

  let { geo }: { geo: { layout: string; keys: KeyGeo[]; bounds: [number, number, number, number] } } = $props();
  let current = $derived(s.following ? s.auto.scene : s.source === 'live' ? s.sceneName : null);
  let name = $state('');
  let code = $state('');
  let hover: string | null = $state(null);
  /** scene waiting for a second click on "delete" */
  let asking: string | null = $state(null);
  /** the typed name is taken and the user was told so */
  let warned = $state('');
  let renaming: string | null = $state(null);
  let next = $state('');

  const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
  let taken = $derived(s.saved.some((x) => same(x.name, name)));

  async function save(ev: SubmitEvent) {
    ev.preventDefault();
    if (!name.trim()) return;
    if (taken && !same(warned, name)) {
      warned = name;
      return;
    }
    if (await s.saveScene(name.trim())) name = warned = '';
  }
  async function paste(ev: SubmitEvent) {
    ev.preventDefault();
    const got = readSceneCode(code);
    if (!got) return s.say(t('sc.badCode'), true);
    // never write over a scene the user already has
    let free = got.name;
    for (let n = 2; s.saved.some((x) => same(x.name, free)); n++) free = `${got.name.slice(0, 36)} ${n}`;
    if (await s.saveScene(free, got.scene)) code = '';
  }
  async function copy(x: SavedScene) {
    await navigator.clipboard.writeText(sceneCode(x.name, $state.snapshot(x.scene) as Scene));
    s.say(t('sc.copied', { name: x.name }));
  }
  function startRename(x: SavedScene) {
    asking = null;
    renaming = next = x.name;
  }
  async function rename(ev: SubmitEvent) {
    ev.preventDefault();
    if (renaming && next.trim() && (await s.renameScene(renaming, next))) renaming = null;
  }
  const focus = (el: HTMLInputElement) => {
    el.focus();
    el.select();
  };
</script>

<main class="page">
  <h2>{t('sc.title')}</h2>
  <div class="forms">
    <form onsubmit={save}>
      <label for="scene-name" class="muted">{t('sc.saveHint')}</label>
      <div>
        <input id="scene-name" class="field" maxlength="40" placeholder={t('sc.name')} bind:value={name} />
        <button class="solid" disabled={!name.trim()}>{warned && same(warned, name) ? t('sc.replace') : t('sc.save')}</button>
      </div>
      <p class="warn" role="status">{#if warned && same(warned, name)}{t('sc.taken')}{/if}</p>
    </form>
    <form onsubmit={paste}>
      <label for="scene-code" class="muted">{t('sc.paste')}</label>
      <div><input id="scene-code" class="field" placeholder="PRIZMA1:…" bind:value={code} /><button class="text" disabled={!code.trim()}>{t('sc.add')}</button></div>
    </form>
  </div>
  {#if !s.saved.length}<p class="muted">{t('sc.none')}</p>{/if}
  <ul>
    {#each s.saved as x (x.name)}
      <li>
        <button class="go" aria-pressed={current === x.name} onclick={() => s.playScene(x)} onpointerenter={() => (hover = x.name)} onpointerleave={() => (hover = null)}>
          <Thumb scene={x.scene} layout={geo.layout} keys={geo.keys} bounds={geo.bounds} run={hover === x.name} />
          {#if renaming !== x.name}<span class:on={current === x.name}>{s.changed && s.origin?.name === x.name ? t('sc.changed', { name: x.name }) : x.name}</span>{/if}
        </button>
        {#if renaming === x.name}
          <form class="rename" onsubmit={rename}>
            <input class="field" maxlength="40" aria-label={t('sc.name')} bind:value={next} use:focus onkeydown={(e) => e.key === 'Escape' && (renaming = null)} />
            <button class="solid" disabled={!next.trim()}>{t('sc.ok')}</button>
          </form>
        {:else}
          <div class="acts">
            {#if s.changed && s.origin?.name === x.name}<button class="solid" onclick={() => s.saveScene(x.name)}>{t('sc.update')}</button>{/if}
            <button class="text" onclick={() => startRename(x)}>{t('sc.rename')}</button>
            <button class="text" onclick={() => copy(x)}>{t('sc.copy')}</button>
            {#if asking === x.name}
              <button class="text bad" onclick={() => { s.deleteScene(x.name); asking = null; }}>{t('sc.confirm')}</button>
            {:else}
              <button class="text" onclick={() => (asking = x.name)}>{t('sc.delete')}</button>
            {/if}
          </div>
        {/if}
      </li>
    {/each}
  </ul>
</main>

<style>
  .forms { display: flex; flex-wrap: wrap; gap: 8px 56px; margin: 18px 0 18px; }
  .forms form { display: grid; align-content: start; gap: 7px; }
  form div { display: flex; align-items: center; gap: 14px; }
  .forms .field { width: 250px; }
  .warn { min-height: 21px; color: var(--bad); font-weight: 600; }
  ul { display: grid; grid-template-columns: repeat(auto-fill, minmax(300px, 1fr)); gap: 30px 28px; margin: 0; padding: 0; list-style: none; }
  .go { display: grid; gap: 9px; width: 100%; font-size: 19px; }
  .go span { justify-self: start; }
  .go .on { font-weight: 700; text-decoration: underline; text-decoration-thickness: 2px; text-underline-offset: 5px; }
  .acts { display: flex; flex-wrap: wrap; gap: 9px 7px; margin-top: 10px; }
  .acts button { height: 29px; padding: 0 10px; font-size: 14px; }
  .rename { display: flex; gap: 10px; margin-top: 9px; }
  .rename .field { flex: 1; min-width: 0; }
  .bad { color: var(--bad); font-weight: 700; }
</style>
