<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type Prefs, type SavedScene } from '../api';
  import { t } from '../i18n.svelte';

  interface Props {
    prefs: Prefs;
    saved: SavedScene[];
    onprefs: (p: Prefs) => void;
  }
  let { prefs, saved, onprefs }: Props = $props();
  let programs: string[] = $state([]);
  let program = $state('');
  let typed = $state('');
  let scene = $state('');
  const OTHER = '*';
  let exe = $derived(program === OTHER ? typed.trim() : program);
  let free = $derived(programs.filter((p) => !prefs.rules.some((r) => r.exe === p)));

  onMount(async () => {
    programs = await api.openPrograms().catch(() => []);
  });
  function add(ev: SubmitEvent) {
    ev.preventDefault();
    if (!exe || !scene) return;
    onprefs({ ...prefs, rules: [...prefs.rules, { exe, scene }] });
    program = typed = '';
  }
  const setScene = (i: number, name: string) => onprefs({ ...prefs, rules: prefs.rules.map((r, j) => (j === i ? { ...r, scene: name } : r)) });
</script>

<main class="page">
  <section>
    <h2>{t('au.programs')}</h2>
    <p class="muted">{t('au.programsHint')}</p>
    {#if prefs.rules.length}
      <ul>
        {#each prefs.rules as r, i (r.exe)}
          <li>
            <b>{r.exe}</b>
            <select class="field" aria-label={t('au.scene')} value={r.scene} onchange={(e) => setScene(i, e.currentTarget.value)}>
              {#if !saved.some((s) => s.name === r.scene)}<option value={r.scene}>{t('au.missing', { name: r.scene })}</option>{/if}
              {#each saved as s (s.name)}<option>{s.name}</option>{/each}
            </select>
            <button class="text" onclick={() => onprefs({ ...prefs, rules: prefs.rules.filter((_, j) => j !== i) })}>{t('au.remove')}</button>
          </li>
        {/each}
      </ul>
    {/if}
    <form onsubmit={add}>
      <select class="field" aria-label={t('au.program')} bind:value={program}>
        <option value="" disabled>{t('au.program')}</option>
        {#each free as p (p)}<option>{p}</option>{/each}
        <option value={OTHER}>{t('au.other')}</option>
      </select>
      {#if program === OTHER}<input class="field" placeholder={t('au.exe')} aria-label={t('au.exe')} bind:value={typed} />{/if}
      <select class="field" aria-label={t('au.scene')} bind:value={scene}>
        <option value="" disabled>{t('au.scene')}</option>
        {#each saved as s (s.name)}<option>{s.name}</option>{/each}
      </select>
      <button class="solid" disabled={!exe || !scene}>{t('au.add')}</button>
    </form>
  </section>
</main>

<style>
  section { max-width: 860px; margin-bottom: 48px; }
  section > p { margin: 6px 0 18px; }
  ul { margin: 0 0 18px; padding: 0; list-style: none; }
  li { display: grid; grid-template-columns: 1fr 220px 90px; align-items: center; gap: 18px; padding: 10px 0; border-top: 1px solid var(--line); }
  li:last-child { border-bottom: 1px solid var(--line); }
  li button { justify-self: end; }
  li b { overflow: hidden; text-overflow: ellipsis; }
  form { display: flex; flex-wrap: wrap; align-items: center; gap: 12px; }
  form .field { min-width: 220px; }
  form input.field { min-width: 270px; }
</style>
