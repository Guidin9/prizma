<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type StatusPrefs, type TimeRule } from '../api';
  import { t, type Key } from '../i18n.svelte';
  import { clock, studio as s } from '../studio.svelte';

  const OTHER = '*';
  const LIGHTS: [keyof StatusPrefs, Key][] = [['volume', 'au.volume'], ['mic', 'au.mic'], ['caps', 'au.caps']];
  let programs: string[] = $state([]);
  let program = $state('');
  let typed = $state('');
  let scene = $state('');
  let from = $state('22:00');
  let to = $state('07:00');
  let nightly = $state('');
  let exe = $derived(program === OTHER ? typed.trim() : program);
  let free = $derived(programs.filter((p) => !s.prefs.rules.some((r) => r.exe === p)));

  onMount(async () => {
    programs = await api.openPrograms().catch(() => []);
  });
  const minutes = (v: string) => +v.slice(0, 2) * 60 + +v.slice(3, 5);
  function addProgram(ev: SubmitEvent) {
    ev.preventDefault();
    if (!exe || !scene) return;
    // the way the core writes it, so a program that is in the list already gets the new scene
    let file = exe.split(/[\\/]/).pop()!.trim().toLowerCase();
    if (!file) return;
    if (!file.endsWith('.exe')) file += '.exe';
    s.changePrefs({ rules: [...s.prefs.rules.filter((r) => r.exe !== file), { exe: file, scene }] });
    program = typed = '';
  }
  function addTime(ev: SubmitEvent) {
    ev.preventDefault();
    if (!nightly || !from || !to || from === to) return;
    s.changePrefs({ times: [...s.prefs.times, { from: minutes(from), to: minutes(to), scene: nightly }] });
    nightly = '';
  }
  const setRule = (i: number, name: string) => s.changePrefs({ rules: s.prefs.rules.map((r, j) => (j === i ? { ...r, scene: name } : r)) });
  // a time is typed in parts and each part already counts as a change: wait for the rest
  const setTime = (i: number, patch: Partial<TimeRule>) => s.changePrefs({ times: s.prefs.times.map((r, j) => (j === i ? { ...r, ...patch } : r)) }, 1200);
</script>

{#snippet scenes(value: string, pick: (name: string) => void)}
  <select class="field" aria-label={t('au.scene')} {value} onchange={(e) => pick(e.currentTarget.value)}>
    {#if !s.saved.some((x) => x.name === value)}<option {value}>{t('au.missing', { name: value })}</option>{/if}
    {#each s.saved as x (x.name)}<option>{x.name}</option>{/each}
  </select>
{/snippet}

<main class="page">
  <section>
    <h2>{t('au.programs')}</h2>
    <p class="muted">{t('au.programsHint')}</p>
    {#if s.prefs.rules.length}
      <ul>
        {#each s.prefs.rules as r, i (r.exe)}
          <li>
            <b>{r.exe}</b>
            {@render scenes(r.scene, (n) => setRule(i, n))}
            <button class="text" onclick={() => s.changePrefs({ rules: s.prefs.rules.filter((_, j) => j !== i) })}>{t('au.remove')}</button>
          </li>
        {/each}
      </ul>
    {/if}
    <form onsubmit={addProgram}>
      <select class="field" aria-label={t('au.program')} bind:value={program}>
        <option value="" disabled>{t('au.program')}</option>
        {#each free as p (p)}<option>{p}</option>{/each}
        <option value={OTHER}>{t('au.other')}</option>
      </select>
      {#if program === OTHER}<input class="field" placeholder={t('au.exe')} aria-label={t('au.exe')} bind:value={typed} />{/if}
      <select class="field" aria-label={t('au.scene')} bind:value={scene}>
        <option value="" disabled>{t('au.scene')}</option>
        {#each s.saved as x (x.name)}<option>{x.name}</option>{/each}
      </select>
      <button class="solid" disabled={!exe || !scene}>{t('au.add')}</button>
    </form>
  </section>

  <section>
    <h2>{t('au.times')}</h2>
    <p class="muted">{t('au.timesHint')}</p>
    {#if s.prefs.times.length}
      <ul>
        {#each s.prefs.times as r, i (i)}
          <li>
            <div class="span">
              <input class="field" type="time" required aria-label={t('au.from')} value={clock(r.from)} onchange={(e) => e.currentTarget.value && setTime(i, { from: minutes(e.currentTarget.value) })} />
              <input class="field" type="time" required aria-label={t('au.to')} value={clock(r.to)} onchange={(e) => e.currentTarget.value && setTime(i, { to: minutes(e.currentTarget.value) })} />
            </div>
            {@render scenes(r.scene, (n) => setTime(i, { scene: n }))}
            <button class="text" onclick={() => s.changePrefs({ times: s.prefs.times.filter((_, j) => j !== i) })}>{t('au.remove')}</button>
          </li>
        {/each}
      </ul>
    {/if}
    <form onsubmit={addTime}>
      <label>{t('au.from')} <input class="field" type="time" required bind:value={from} /></label>
      <label>{t('au.to')} <input class="field" type="time" required bind:value={to} /></label>
      <select class="field" aria-label={t('au.scene')} bind:value={nightly}>
        <option value="" disabled>{t('au.scene')}</option>
        {#each s.saved as x (x.name)}<option>{x.name}</option>{/each}
      </select>
      <button class="solid" disabled={!nightly || !from || !to || from === to || s.prefs.times.length >= 12}>{t('au.add')}</button>
    </form>
  </section>

  <section>
    <h2>{t('au.status')}</h2>
    <p class="muted">{t('au.statusHint')}</p>
    <div class="lights">
      {#each LIGHTS as [id, key] (id)}
        <label class="check"><input type="checkbox" checked={s.prefs.status[id]} onchange={(e) => s.changePrefs({ status: { ...s.prefs.status, [id]: e.currentTarget.checked } })} />{t(key)}</label>
      {/each}
    </div>
  </section>
</main>

<style>
  section { max-width: 860px; margin-bottom: 44px; }
  section > p { margin: 6px 0 18px; max-width: 74ch; }
  ul { margin: 0 0 18px; padding: 0; list-style: none; }
  li { display: grid; grid-template-columns: 1fr 220px 90px; align-items: center; gap: 18px; padding: 10px 0; border-top: 1px solid var(--line); }
  li:last-child { border-bottom: 1px solid var(--line); }
  li button { justify-self: end; }
  li b { overflow: hidden; text-overflow: ellipsis; }
  form { display: flex; flex-wrap: wrap; align-items: center; gap: 12px; }
  form label { display: flex; align-items: center; gap: 9px; color: var(--ink-2); }
  form select { min-width: 220px; }
  form input.field:not([type='time']) { min-width: 270px; }
  .span { display: flex; gap: 10px; }
  input[type='time'] { width: 104px; color: var(--ink); font-variant-numeric: tabular-nums; }
  .lights { display: grid; gap: 14px; justify-items: start; }
</style>
