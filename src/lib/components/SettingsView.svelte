<script lang="ts">
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { api, type Layout, type Prefs } from '../api';
  import { i18n, setLang, t, tx, type L, type Lang } from '../i18n.svelte';
  import Slider from './Slider.svelte';

  export type Desk = 'auto' | 'light' | 'dark';
  interface Props {
    layouts: Layout[];
    layoutId: string;
    desk: Desk;
    prefs: Prefs;
    /** the keyboard can show live light; without it there is nothing to dim or switch off by itself */
    live: boolean;
    autostart: boolean;
    say: (text: string, bad?: boolean) => void;
    onlayout: (id: string) => void;
    ondesk: (d: Desk) => void;
    onprefs: (p: Prefs) => void;
    onautostart: () => void;
  }
  let { layouts, layoutId, desk, prefs, live, autostart, say, onlayout, ondesk, onprefs, onautostart }: Props = $props();
  const LANGS: { id: Lang; name: string }[] = [{ id: 'tr', name: 'Türkçe' }, { id: 'en', name: 'English' }];
  const LAYOUT_NAMES: Record<string, L> = { tr_iso: { tr: 'Türkçe Q (ISO)', en: 'Turkish Q (ISO)' }, ansi: { tr: 'ABD (ANSI)', en: 'US (ANSI)' } };

  async function copyDiag() {
    try {
      await navigator.clipboard.writeText(await api.diagnostics());
      say(t('set.copiedDiag'));
    } catch (e) {
      say(String(e), true);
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
      <div class="words">{#each layouts as l (l.id)}<button class:on={layoutId === l.id} onclick={() => onlayout(l.id)}>{LAYOUT_NAMES[l.id] ? tx(LAYOUT_NAMES[l.id]) : l.name}</button>{/each}</div>
      <p class="muted">{t('set.layoutHint')}</p>
    </div>
  </section>
  <section>
    <h3>{t('set.desk')}</h3>
    <div class="words">
      {#each [['auto', 'set.auto'], ['light', 'set.lightDesk'], ['dark', 'set.darkDesk']] as const as [id, key] (id)}<button class:on={desk === id} onclick={() => ondesk(id)}>{t(key)}</button>{/each}
    </div>
  </section>
  {#if live}
  <section>
    <h3>{t('set.dark')}</h3>
    <div class="dark">
      <label class="check"><input type="checkbox" checked={prefs.dark_with_screen} onchange={(e) => onprefs({ ...prefs, dark_with_screen: e.currentTarget.checked })} />{t('set.darkScreen')}</label>
      <label class="check"><input type="checkbox" checked={prefs.dark_on_lock} onchange={(e) => onprefs({ ...prefs, dark_on_lock: e.currentTarget.checked })} />{t('set.darkLock')}</label>
      <div class="idle" role="group" aria-labelledby="dark-idle">
        <span id="dark-idle">{t('set.darkIdle')}</span>
        <div class="words">
          {#each [0, 5, 10, 30, 60] as n (n)}<button class:on={prefs.idle_min === n} aria-pressed={prefs.idle_min === n} onclick={() => onprefs({ ...prefs, idle_min: n })}>{n ? t('set.min', { n }) : t('set.never')}</button>{/each}
        </div>
      </div>
    </div>
  </section>
  <section>
    <h3>{t('c.brightness')}</h3>
    <div class="slide"><Slider label={t('set.master')} value={prefs.brightness} min={0.1} max={1} step={0.05} show={`%${Math.round(prefs.brightness * 100)}`} onchange={(v) => onprefs({ ...prefs, brightness: v })} /></div>
  </section>
  {/if}
  <section>
    <h3>{t('set.startup')}</h3>
    <label class="check"><input type="checkbox" checked={autostart} onchange={onautostart} />{t('set.autostart')}</label>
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
  .slide { max-width: 340px; }
  .acts { display: flex; align-items: center; gap: 22px; }
</style>
