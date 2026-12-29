<script lang="ts">
  import type { SavedScene, Scene } from '../api';
  import type { KeyGeo } from '../preview';
  import { sceneShade } from '../look';
  import { readSceneCode, sceneCode } from '../swcatalog';
  import { t } from '../i18n.svelte';
  import Mini from './Mini.svelte';

  interface Props {
    saved: SavedScene[];
    current: string | null;
    keys: KeyGeo[];
    bounds: [number, number, number, number];
    say: (text: string, bad?: boolean) => void;
    onstart: (s: SavedScene) => void;
    onsave: (name: string, scene?: Scene) => Promise<boolean>;
    ondelete: (name: string) => void;
  }
  let { saved, current, keys, bounds, say, onstart, onsave, ondelete }: Props = $props();
  let name = $state('');
  let code = $state('');
  let asking: string | null = $state(null);
  let hover: string | null = $state(null);

  async function save(ev: SubmitEvent) {
    ev.preventDefault();
    if (name.trim() && (await onsave(name.trim()))) name = '';
  }
  async function paste(ev: SubmitEvent) {
    ev.preventDefault();
    const s = readSceneCode(code);
    if (!s) return say(t('sc.badCode'), true);
    // never write over a scene the user already has
    let free = s.name;
    for (let n = 2; saved.some((x) => x.name.toLowerCase() === free.toLowerCase()); n++) free = `${s.name.slice(0, 36)} ${n}`;
    if (await onsave(free, s.scene)) code = '';
  }
  async function copy(s: SavedScene) {
    await navigator.clipboard.writeText(sceneCode(s.name, $state.snapshot(s.scene) as Scene));
    say(t('sc.copied', { name: s.name }));
  }
</script>

<main class="page">
  <h2>{t('sc.title')}</h2>
  <div class="forms">
    <form onsubmit={save}>
      <label for="scene-name" class="muted">{t('sc.saveHint')}</label>
      <div><input id="scene-name" class="field" maxlength="40" placeholder={t('sc.name')} bind:value={name} /><button class="solid" disabled={!name.trim()}>{t('sc.save')}</button></div>
    </form>
    <form onsubmit={paste}>
      <label for="scene-code" class="muted">{t('sc.paste')}</label>
      <div><input id="scene-code" class="field" placeholder="PRIZMA1:…" bind:value={code} /><button class="text" disabled={!code.trim()}>{t('sc.add')}</button></div>
    </form>
  </div>
  {#if !saved.length}<p class="muted">{t('sc.none')}</p>{/if}
  <ul>
    {#each saved as s (s.name)}
      <li>
        <button class="go" aria-pressed={current === s.name} onclick={() => onstart(s)} onpointerenter={() => (hover = s.name)} onpointerleave={() => (hover = null)}>
          <Mini {keys} {bounds} run={hover === s.name} paint={(t) => sceneShade(s.scene, keys, t)} />
          <span class:on={current === s.name}>{s.name}</span>
        </button>
        <div class="acts">
          <button class="text" onclick={() => copy(s)}>{t('sc.copy')}</button>
          {#if asking === s.name}
            <button class="text bad" onclick={() => { ondelete(s.name); asking = null; }}>{t('sc.confirm')}</button>
          {:else}
            <button class="text" onclick={() => (asking = s.name)}>{t('sc.delete')}</button>
          {/if}
        </div>
      </li>
    {/each}
  </ul>
</main>

<style>
  .forms { display: flex; flex-wrap: wrap; gap: 20px 56px; margin: 18px 0 32px; }
  form { display: grid; gap: 7px; }
  form div { display: flex; align-items: center; gap: 14px; }
  .field { width: 250px; }
  ul { display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 30px 28px; margin: 0; padding: 0; list-style: none; }
  .go { display: grid; gap: 9px; width: 100%; font-size: 19px; }
  .go span { justify-self: start; }
  .go .on { font-weight: 700; text-decoration: underline; text-decoration-thickness: 2px; text-underline-offset: 5px; }
  .acts { display: flex; gap: 9px; margin-top: 10px; }
  .acts button { height: 29px; padding: 0 11px; font-size: 14px; }
  .bad { color: var(--bad); font-weight: 700; }
</style>
