<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '$lib/api';
  import { i18n } from '$lib/i18n.svelte';
  import { store, studio } from '$lib/studio.svelte';
  import Titlebar from '$lib/components/Titlebar.svelte';
  import LightView from '$lib/components/LightView.svelte';
  import ScenesView from '$lib/components/ScenesView.svelte';
  import AutoView from '$lib/components/AutoView.svelte';
  import SettingsView from '$lib/components/SettingsView.svelte';

  onMount(() => studio.start());

  function onkey(ev: KeyboardEvent) {
    if (ev.key === 'Escape') studio.picking = false;
    if (!ev.ctrlKey || ev.altKey || studio.source !== 'live' || studio.view !== 'light') return;
    if (ev.target instanceof HTMLInputElement && ev.target.type !== 'range') return;
    const k = ev.key.toLowerCase();
    if (k === 'z' || k === 'y') {
      ev.preventDefault();
      studio.travel(k === 'z' && !ev.shiftKey);
    }
  }

  $effect(() => {
    if (!studio.message || studio.failed) return;
    const id = setTimeout(() => studio.say(''), 5000);
    return () => clearTimeout(id);
  });
  $effect(() => store('prizma.sceneName', studio.sceneName));
  $effect(() => store('prizma.favs', studio.favs));
  $effect(() => {
    document.documentElement.lang = i18n.lang; // the tray menu follows the interface language
    api.setLanguage(i18n.lang).catch(() => {});
  });
  $effect(() => {
    if (!studio.layoutId) return;
    store('prizma.layout', studio.layoutId);
    api.setLayout(studio.layoutId).catch(() => {});
  });
  $effect(() => {
    store('prizma.desk', studio.desk);
    const q = matchMedia('(prefers-color-scheme: dark)');
    const set = () => (document.documentElement.dataset.desk = studio.desk === 'auto' ? (q.matches ? 'dark' : 'light') : studio.desk);
    set();
    q.addEventListener('change', set);
    return () => q.removeEventListener('change', set);
  });
  $effect(() => studio.sync());
</script>

<svelte:window onkeydown={onkey} />

<div class="app">
  <Titlebar />
  {#if studio.geo}
    {#if studio.view === 'light'}
      <LightView geo={studio.geo} />
    {:else if studio.view === 'scenes'}
      <ScenesView geo={studio.geo} />
    {:else if studio.view === 'auto'}
      <AutoView />
    {:else}
      <SettingsView />
    {/if}
  {/if}
  {#if studio.message && studio.view !== 'light'}<p class="note" class:bad={studio.failed} role="status">{studio.message}</p>{/if}
</div>

<style>
  .app { height: 100vh; display: grid; grid-template-rows: 56px minmax(0, 1fr); }
  .note { position: fixed; left: 32px; bottom: 20px; padding: 10px 16px; border-radius: 5px; background: var(--ink); color: var(--on-ink); }
  .note.bad { background: var(--bad); }
</style>
