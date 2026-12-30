<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { t, type Key } from '../i18n.svelte';
  import { studio as s, type View } from '../studio.svelte';

  const win = getCurrentWindow();
  const TABS: [View, Key][] = [['light', 'nav.light'], ['scenes', 'nav.scenes'], ['auto', 'nav.auto'], ['settings', 'nav.settings']];
  // the other two are about live light
  let tabs = $derived(s.perkey ? TABS : TABS.filter(([id]) => id === 'light' || id === 'settings'));
</script>

<header data-tauri-drag-region>
  <strong data-tauri-drag-region>Prizma</strong>
  <nav aria-label={t('nav.sections')}>
    {#each tabs as [id, key] (id)}
      <button class:on={s.view === id} aria-current={s.view === id ? 'page' : undefined} onclick={() => s.goto(id)}>{t(key)}</button>
    {/each}
  </nav>
  <p class:muted={s.connected} data-tauri-drag-region title={s.connected ? t('bar.lockHint') : undefined}>
    {!s.connected ? t('bar.notFound') : s.lock ? t('bar.connectedLock') : t('bar.connected')}
  </p>
  <div class="win">
    <button aria-label={t('bar.minimize')} onclick={() => win.minimize()}><svg viewBox="0 0 10 10"><path d="M1 5h8" /></svg></button>
    <button aria-label={t('bar.maximize')} onclick={() => win.toggleMaximize()}><svg viewBox="0 0 10 10"><path d="M1.5 1.5h7v7h-7z" /></svg></button>
    <button aria-label={t('bar.toTray')} title={t('bar.toTrayHint')} onclick={() => win.close()}><svg viewBox="0 0 10 10"><path d="M2 2l6 6M8 2l-6 6" /></svg></button>
  </div>
</header>

<style>
  header { position: relative; z-index: 2; display: flex; align-items: center; height: 56px; padding-left: 32px; }
  strong { font-size: 20px; margin-right: 44px; }
  nav { display: flex; gap: 28px; }
  nav button { padding: 2px 0; color: var(--ink-2); }
  nav button:hover { color: var(--ink); }
  nav .on { color: var(--ink); font-weight: 700; box-shadow: 0 2px 0 var(--ink); }
  p { margin-left: auto; margin-right: 14px; white-space: nowrap; }
  .win { display: flex; align-self: stretch; }
  .win button { width: 46px; display: grid; place-items: center; }
  .win button:hover { background: var(--desk-2); }
  svg { width: 11px; fill: none; stroke: currentColor; stroke-width: 1.1; }
</style>
