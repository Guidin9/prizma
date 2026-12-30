<script lang="ts">
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { api } from '../api';
  import { i18n, pct, setLang, t, tx, type Lang } from '../i18n.svelte';
  import { LAYOUT_NAMES } from '../swcatalog';
  import { studio as s, type Desk } from '../studio.svelte';
  import Slider from './Slider.svelte';

  const DESKS: [Desk, 'set.auto' | 'set.lightDesk' | 'set.darkDesk'][] = [['auto', 'set.auto'], ['light', 'set.lightDesk'], ['dark', 'set.darkDesk']];
  const LANGS: { id: Lang; name: string }[] = [{ id: 'tr', name: 'Türkçe' }, { id: 'en', name: 'English' }];

  async function copyDiag() {
    try {
      await navigator.clipboard.writeText(await api.diagnostics());
      s.say(t('set.copiedDiag'));
    } catch (e) {
      s.say(String(e), true);
    }
  }
</script>

<main class="page">
  <section>
    <h3>{t('set.language')}</h3>
    <div class="words">{#each LANGS as l (l.id)}<button lang={l.id} class:on={i18n.lang === l.id} onclick={() => setLang(l.id)}>{l.name}</button>{/each}</div>
  </section>
  <section>
    <h3>{t('set.layout')}</h3>
    <div>
      <div class="words">{#each s.layouts as l (l.id)}<button class:on={s.layoutId === l.id} onclick={() => (s.layoutId = l.id)}>{LAYOUT_NAMES[l.id] ? tx(LAYOUT_NAMES[l.id]) : l.name}</button>{/each}</div>
      <p class="muted">{t('set.layoutHint')}</p>
    </div>
  </section>
  <section>
    <h3>{t('set.desk')}</h3>
    <div class="words">
      {#each DESKS as [id, key] (id)}<button class:on={s.desk === id} onclick={() => (s.desk = id)}>{t(key)}</button>{/each}
    </div>
  </section>
  {#if s.perkey}
  <section>
    <h3>{t('set.dark')}</h3>
    <div class="dark">
      <label class="check"><input type="checkbox" checked={s.prefs.dark_with_screen} onchange={(e) => s.changePrefs({ dark_with_screen: e.currentTarget.checked })} />{t('set.darkScreen')}</label>
      <label class="check"><input type="checkbox" checked={s.prefs.dark_on_lock} onchange={(e) => s.changePrefs({ dark_on_lock: e.currentTarget.checked })} />{t('set.darkLock')}</label>
      <div class="idle" role="group" aria-labelledby="dark-idle">
        <span id="dark-idle">{t('set.darkIdle')}</span>
        <div class="words">
          {#each [0, 5, 10, 30, 60] as n (n)}<button class:on={s.prefs.idle_min === n} aria-pressed={s.prefs.idle_min === n} onclick={() => s.changePrefs({ idle_min: n })}>{n ? t('set.min', { n }) : t('set.never')}</button>{/each}
        </div>
      </div>
    </div>
  </section>
  <section>
    <h3>{t('c.brightness')}</h3>
    <div class="slide">
      <Slider label={t('set.master')} value={s.prefs.brightness} min={0.1} max={1} step={0.05} show={pct(s.prefs.brightness)} onchange={(v) => s.changePrefs({ brightness: v })} />
      <label class="check"><input type="checkbox" checked={s.prefs.fine} onchange={(e) => s.changePrefs({ fine: e.currentTarget.checked })} />{t('set.fine')}</label>
      <p class="muted">{t('set.fineHint')}</p>
    </div>
  </section>
  {/if}
  <section>
    <h3>{t('set.startup')}</h3>
    <label class="check"><input type="checkbox" checked={s.autostart} onchange={s.toggleAutostart} />{t('set.autostart')}</label>
  </section>
  <section>
    <h3>{t('set.help')}</h3>
    <div>
      <div class="acts"><button class="solid" onclick={copyDiag}>{t('set.copyDiag')}</button><button class="text" onclick={() => openUrl('https://github.com/Guidin9/prizma/issues/new')}>{t('set.report')}</button></div>
      <p class="muted">{t('set.helpHint')}</p>
    </div>
  </section>
</main>

<style>
  section { display: grid; grid-template-columns: 170px minmax(0, 620px); gap: 24px; padding: 18px 0; border-top: 1px solid var(--line); max-width: 900px; }
  section:first-child { border-top: 0; padding-top: 0; }
  h3 { padding-top: 2px; }
  p { margin-top: 8px; }
  .dark { display: grid; gap: 14px; }
  .idle { display: grid; gap: 8px; }
  .slide > :global(:first-child) { max-width: 340px; }
  .slide .check { margin-top: 12px; }
  .acts { display: flex; align-items: center; gap: 22px; }
</style>
