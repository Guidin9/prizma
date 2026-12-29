<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import {
    api, onAutoState, onConnection, onEngineError, onEngineFrame, onEngineMode, onKbdEvent, onLock, onPrefs, onSceneStarted,
    type AutoState, type EffectInfo, type HwEffect, type Layout, type Prefs, type Rgb, type SavedScene, type Scene, type SwEffect,
  } from '$lib/api';
  import { DESCRIPTIONS, REACTIVE, geometry, shade, simPresses, type KeyGeo } from '$lib/preview';
  import { sceneShade, swShade } from '$lib/look';
  import { DIRECTIONS, GROUPS, KEY_GROUPS, SW, defaultBlend, hwName, makeEffect, makeLayer, sceneOf } from '$lib/swcatalog';
  import { enable as enableAutostart, disable as disableAutostart, isEnabled as autostartEnabled } from '@tauri-apps/plugin-autostart';
  import { errText, i18n, t, tx } from '$lib/i18n.svelte';
  import Titlebar, { type View } from '$lib/components/Titlebar.svelte';
  import Board from '$lib/components/Board.svelte';
  import Mini from '$lib/components/Mini.svelte';
  import Colours from '$lib/components/Colours.svelte';
  import Slider from '$lib/components/Slider.svelte';
  import LayersPanel from '$lib/components/LayersPanel.svelte';
  import ScenesView from '$lib/components/ScenesView.svelte';
  import AutoView from '$lib/components/AutoView.svelte';
  import SettingsView, { type Desk } from '$lib/components/SettingsView.svelte';

  const LABELS: Record<string, string> = {
    LShift: 'Shift', RShift: 'Shift', CapsLock: 'Caps', Backspace: '⌫', LCtrl: 'Ctrl', RCtrl: 'Ctrl',
    LWin: 'Win', LAlt: 'Alt', RAlt: 'AltGr', Space: '', Enter: 'Enter', Esc: 'Esc', Tab: 'Tab',
  };
  const HW_OFF = 0x16;
  const load = <T,>(key: string, fallback: T): T => {
    try {
      const v = localStorage.getItem(key);
      return v ? (JSON.parse(v) as T) : fallback;
    } catch {
      return fallback;
    }
  };
  const store = (key: string, v: unknown) => localStorage.setItem(key, JSON.stringify(v));

  let ready = $state(false);
  let layouts: Layout[] = $state([]);
  let layoutId = $state(load('prizma.layout', 'tr_iso'));
  let desk: Desk = $state(load<Desk>('prizma.desk', 'auto'));
  let catalog: EffectInfo[] = $state([]);
  let connected = $state(false);
  let openError: string | null = $state(null);
  /** false: the keyboard has no per-key channel, so only its own effects are offered */
  let perkey = $state(true);
  let lock: boolean | null = $state(null);
  /** what the keyboard has stored for each effect id (colour, speed, brightness, direction) */
  let stored: Record<number, HwEffect> = $state({});
  let hw: HwEffect = $state({ id: 0x03, colour: null, speed: 3, brightness: 4, reverse: false });
  /** which kind of light is being shown and edited: the keyboard's own effect or a live scene */
  let source = $state<'hw' | 'live'>('live');

  const firstScene = (): Scene => sceneOf(load<SwEffect | null>('prizma.sw', null) ?? makeEffect(SW.find((s) => s.kind === 'wave')!));
  const kept = load<Scene | null>('prizma.scene', null);
  const initial = kept?.layers?.length ? kept : firstScene();
  let scene: Scene = $state(initial);
  let sel = $state(initial.layers.length - 1);
  let sceneName: string | null = $state(load<string | null>('prizma.sceneName', null));
  let saved: SavedScene[] = $state([]);
  let painting = $state(false);
  let layersOpen = $state(false);
  let engine: 'off' | 'preview' | 'live' = $state('off');
  let liveColours: Rgb[] | null = $state.raw(null);
  let auto: AutoState = $state({ dark: '', exe: null, scene: null });
  let prefs: Prefs = $state({ brightness: 1, dark_with_screen: true, dark_on_lock: false, idle_min: 0, rules: [] });
  let autostart = $state(false);
  let view: View = $state('light');
  let message = $state('');
  let failed = $state(false);

  let filter: string = $state('all');
  let query = $state('');
  let favs: string[] = $state(load<string[]>('prizma.favs', []));
  let hover: string | null = $state(null);

  let geo = $derived.by(() => {
    const l = layouts.find((x) => x.id === layoutId) ?? layouts[0];
    if (!l) return null;
    const g = geometry(l);
    const app = i18n.lang === 'tr' ? 'Menü' : 'Menu';
    g.keys = g.keys.map((k: KeyGeo) => ({ ...k, name: k.name === 'App' ? app : (LABELS[k.name] ?? k.name) }));
    return g;
  });
  let layer = $derived(scene.layers[sel] ?? scene.layers[0]);
  let sw = $derived(SW.find((s) => s.kind === layer.effect.kind) ?? SW[0]);
  let hwInfo = $derived(catalog.find((e) => e.id === hw.id));
  let title = $derived(source === 'hw' ? (hwInfo ? hwName(hwInfo) : '') : tx(sw.name));
  let status = $derived.by(() => {
    if (message) return message;
    if (!connected) return openError && errText(openError) !== t('err.notFound') ? t('st.cannotOpen', { e: errText(openError) }) : t('st.plugIn');
    if (auto.dark === 'off') return t('st.off');
    if (auto.dark === 'idle') return t('st.idle');
    if (auto.exe) return t('st.program', { exe: auto.exe, scene: auto.scene ?? '' });
    if (painting) return t('st.paint');
    if (source === 'hw') return tx(DESCRIPTIONS[hw.id] ?? { tr: '', en: '' });
    if (sw.group === 'audio') return t('st.audio');
    return tx(sw.desc);
  });

  // ---- the effect library: live effects and the keyboard's own, in one list ----
  interface Item { id: string; name: string; group: string; paint: (t: number) => Rgb[] }
  let items = $derived.by((): Item[] => {
    if (!geo) return [];
    const keys = geo.keys;
    const live = (perkey ? SW : []).map((s) => {
      const e = makeEffect(s);
      return { id: s.kind, name: tx(s.name), group: s.group as string, paint: (t: number) => keys.map((k) => swShade(e, k, t, keys)) };
    });
    const own = catalog.filter((c) => c.id !== HW_OFF).map((c) => {
      const e: HwEffect = { id: c.id, colour: null, speed: 3, brightness: 4, reverse: false };
      // the still picture is the moment with the most light: some effects are dark in between
      let still = 0;
      let best = -1;
      for (let at = 2; at < 6; at += 0.35) {
        const sum = hwColours(e, keys, at).reduce((a, k) => a + k[0] + k[1] + k[2], 0);
        if (sum > best) [best, still] = [sum, at];
      }
      return { id: `hw${c.id}`, name: hwName(c), group: 'hw', paint: (t: number) => hwColours(e, keys, still + t) };
    });
    return [...live, ...own];
  });
  const fold = (s: string) => s.toLocaleLowerCase(i18n.lang).normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/ı/g, 'i');
  let shown = $derived(items.filter((i) => (query.trim() ? fold(i.name).includes(fold(query.trim())) : filter === 'all' || (filter === 'fav' ? favs.includes(i.id) : i.group === filter))));
  /** "All" is shown under headings; a single group or a search is one plain grid. */
  let sections = $derived.by(() => {
    if (query.trim() || filter !== 'all') return shown.length ? [{ id: filter, name: '', items: shown }] : [];
    const heads = [...GROUPS.map((g) => ({ id: g.id as string, name: tx(g.name) })), { id: 'hw', name: t('fx.hw') }];
    return heads.map((h) => ({ ...h, items: items.filter((i) => i.group === h.id) })).filter((h) => h.items.length);
  });
  let list: HTMLDivElement | undefined = $state();
  let current = $derived(source === 'hw' ? `hw${hw.id}` : layer.effect.kind);

  function hwColours(e: HwEffect, keys: KeyGeo[], time: number): Rgb[] {
    const presses = REACTIVE.has(e.id) ? simPresses(keys, time) : [];
    return keys.map((k) => shade(e, k, time, presses));
  }

  /** What the big keyboard shows. */
  function paintBoard(time: number): Rgb[] {
    const keys = geo!.keys;
    if (auto.dark) return keys.map(() => [0, 0, 0] as Rgb);
    if (source === 'hw' && !auto.exe) return hwColours(hw, keys, time);
    if (liveColours && liveColours.length === keys.length) return liveColours.slice();
    return sceneShade(scene, keys, time);
  }

  const times = (v: number) => `${v.toLocaleString(i18n.lang, { maximumFractionDigits: 1 })}x`;

  const say = (text: string, bad = false) => {
    message = text;
    failed = bad;
  };
  $effect(() => {
    if (!message || failed) return;
    const id = setTimeout(() => (message = ''), 5000);
    return () => clearTimeout(id);
  });

  async function refresh(adopt: boolean) {
    const s = await api.status();
    connected = s.connected;
    openError = s.error;
    lock = s.lock;
    engine = s.engine;
    perkey = s.perkey;
    if (!perkey) {
      source = 'hw';
      painting = false;
      if (view === 'scenes' || view === 'auto') view = 'light';
      if (filter !== 'fav') filter = 'all';
      adopt = true;
    }
    if (s.stored.length) stored = Object.fromEntries(s.stored.map((e) => [e.id, e]));
    if (adopt && s.effect && catalog.some((e) => e.id === s.effect!.id)) hw = { ...s.effect };
  }

  // ---- the keyboard's own effects: every write wears its flash a little, so quick changes in a
  // row become one write, and writes never overlap ----
  let hwTimer: ReturnType<typeof setTimeout> | undefined;
  let hwWriting = false;
  function changeHw(patch: Partial<HwEffect>, wait = 600) {
    hw = { ...hw, ...patch };
    source = 'hw';
    clearTimeout(hwTimer);
    if (connected) hwTimer = setTimeout(writeHw, wait);
  }
  async function writeHw() {
    hwTimer = undefined;
    if (hwWriting) {
      hwTimer = setTimeout(writeHw, 150);
      return;
    }
    hwWriting = true;
    try {
      const done = await api.applyEffect($state.snapshot(hw) as HwEffect);
      stored[done.id] = { ...done };
      engine = 'off';
      if (failed) say('');
    } catch (e) {
      say(t('fx.failed', { e: errText(e) }), true);
    } finally {
      hwWriting = false;
    }
  }
  /** The window is going away: do not lose a change that is still waiting. */
  function flushHw() {
    if (hwTimer === undefined) return;
    clearTimeout(hwTimer);
    writeHw();
  }

  // ---- live scenes ----
  let starting = false;
  async function startLive() {
    clearTimeout(hwTimer);
    hwTimer = undefined;
    source = 'live';
    if (!connected || starting) return;
    starting = true;
    try {
      await api.engineStart($state.snapshot(scene) as Scene);
      engine = 'live';
      if (failed) say('');
    } catch (e) {
      say(errText(e), true);
    } finally {
      starting = false;
    }
  }
  /** Running already? Then the scene effect below sends the change; otherwise start. */
  const ensureLive = () => {
    if (engine !== 'live' || source !== 'live' || auto.exe || auto.dark) startLive();
  };

  let past: { scene: Scene; sel: number }[] = $state([]);
  let future: { scene: Scene; sel: number }[] = $state([]);
  let lastEdit = 0;
  /** Change the scene; edits in quick succession (dragging a slider) are one undo step. */
  function setScene(next: Scene) {
    const now = Date.now();
    if (now - lastEdit > 600 || !past.length) past = [...past.slice(-49), { scene: $state.snapshot(scene) as Scene, sel }];
    lastEdit = now;
    future = [];
    scene = next;
  }
  function travel(back: boolean) {
    const from = back ? past : future;
    const to = from.at(-1);
    if (!to) return;
    const here = { scene: $state.snapshot(scene) as Scene, sel };
    if (back) {
      past = past.slice(0, -1);
      future = [...future, here];
    } else {
      future = future.slice(0, -1);
      past = [...past, here];
    }
    lastEdit = 0;
    scene = to.scene;
    sel = Math.min(to.sel, to.scene.layers.length - 1);
  }
  const editEffect = (patch: Partial<SwEffect>) => setScene({ layers: scene.layers.map((l, i) => (i === sel ? { ...l, effect: { ...l.effect, ...patch } } : l)) });

  function pick(id: string) {
    say('');
    if (id.startsWith('hw')) {
      const n = +id.slice(2);
      if (source === 'hw' && hw.id === n && !auto.dark && !auto.exe) return;
      painting = false;
      changeHw(stored[n] ? { ...stored[n] } : { id: n }, 250);
      return;
    }
    const info = SW.find((s) => s.kind === id)!;
    if (layer.effect.kind !== id) {
      const old = layer;
      // keep a blend the user chose; follow the effect's natural blend otherwise
      const blend = old.blend === defaultBlend(old.effect.kind) ? defaultBlend(id) : old.blend;
      setScene({ layers: scene.layers.map((l, i) => (i === sel ? { ...l, effect: makeEffect(info, old.effect), blend } : l)) });
    }
    ensureLive();
  }

  /** New layer above the selected one: WASD in one colour, ready for picking other keys. */
  function addLayer() {
    const wasd = KEY_GROUPS.find((g) => g.id === 'wasd')!.keys;
    const layers = [...scene.layers];
    layers.splice(sel + 1, 0, { ...makeLayer(SW.find((s) => s.kind === 'solid')!), keys: [...wasd] });
    setScene({ layers });
    sel += 1;
    painting = true;
  }
  function paintKey(id: string, add: boolean) {
    const keys = layer.keys.filter((k) => k !== id);
    if (add) keys.push(id);
    setScene({ layers: scene.layers.map((l, i) => (i === sel ? { ...l, keys } : l)) });
  }

  function showScene(s: SavedScene) {
    if (!s.scene.layers.length) return;
    setScene(structuredClone($state.snapshot(s.scene)) as Scene);
    sel = s.scene.layers.length - 1;
    sceneName = s.name;
    painting = false;
    source = 'live';
  }
  async function saveScene(name: string, what?: Scene): Promise<boolean> {
    try {
      saved = await api.saveScene(name, $state.snapshot(what ?? scene) as Scene);
      if (!what) sceneName = saved.find((s) => s.name.toLowerCase() === name.toLowerCase())?.name ?? name;
      say(t('sc.saved', { name }));
      return true;
    } catch (e) {
      say(errText(e), true);
      return false;
    }
  }
  async function deleteScene(name: string) {
    try {
      saved = await api.deleteScene(name);
      if (sceneName === name) sceneName = null;
      say(t('sc.deleted', { name }));
    } catch (e) {
      say(errText(e), true);
    }
  }

  let prefsTimer: ReturnType<typeof setTimeout> | undefined;
  function changePrefs(p: Prefs) {
    prefs = p;
    clearTimeout(prefsTimer);
    prefsTimer = setTimeout(async () => {
      prefsTimer = undefined;
      try {
        const done = await api.setPrefs($state.snapshot(prefs) as Prefs);
        if (prefsTimer === undefined) prefs = done;
      } catch (e) {
        say(errText(e), true);
      }
    }, 200);
  }
  async function toggleOff() {
    const off = auto.dark !== 'off';
    try {
      await api.lightOff(off);
      auto = { ...auto, dark: off ? 'off' : '' };
    } catch (e) {
      say(errText(e), true);
    }
  }
  async function toggleAutostart() {
    try {
      if (autostart) await disableAutostart();
      else await enableAutostart();
    } catch (e) {
      say(errText(e), true);
    }
    autostart = await autostartEnabled().catch(() => autostart);
  }
  const toggleFav = (id: string) => (favs = favs.includes(id) ? favs.filter((f) => f !== id) : [...favs, id]);

  function goto(next: View) {
    say('');
    view = next;
    painting = false;
  }
  function onkey(ev: KeyboardEvent) {
    if (ev.key === 'Escape') painting = false;
    if (!ev.ctrlKey || ev.altKey || source !== 'live' || view !== 'light') return;
    if (ev.target instanceof HTMLInputElement && ev.target.type !== 'range') return;
    const k = ev.key.toLowerCase();
    if (k === 'z' || k === 'y') {
      ev.preventDefault();
      travel(k === 'z' && !ev.shiftKey);
    }
  }

  onMount(() => {
    const un = [
      onLock((v) => (lock = v)),
      onConnection((c) => {
        connected = c;
        refresh(source === 'hw').catch(() => {});
      }),
      onKbdEvent((ev) => {
        // Fn shortcuts on the keyboard change its own effect
        if (['effect_key', 'brightness_key', 'speed_key'].includes(ev.kind)) setTimeout(() => hwTimer === undefined && refresh(true), 1500);
      }),
      onEngineFrame((keys) => (liveColours = keys)),
      onEngineMode((mode) => {
        engine = mode;
        if (mode === 'live' && failed) say('');
      }),
      onEngineError((msg) => {
        engine = 'preview';
        say(errText(msg), true);
      }),
      onAutoState((s) => (auto = s)),
      onPrefs((p) => (prefs = p)),
      onSceneStarted((s) => {
        showScene(s);
        engine = 'live';
      }),
    ];
    (async () => {
      layouts = (await api.layouts()).layouts;
      catalog = await api.catalog();
      // the scene on the keyboard (or the one that comes back when it is plugged in) wins over the
      // one this window remembers
      const live = await api.liveScene().catch(() => null);
      if (live?.layers?.length) {
        scene = live;
        sel = live.layers.length - 1;
      }
      await refresh(true);
      source = perkey && (live?.layers?.length || !connected) ? 'live' : 'hw';
      [saved, prefs, auto, autostart] = await Promise.all([
        api.scenes().catch(() => []),
        api.prefs().catch(() => prefs),
        api.autoState().catch(() => auto),
        autostartEnabled().catch(() => false),
      ]);
      if (sceneName && !saved.some((x) => x.name === sceneName)) sceneName = null;
      ready = true;
    })().catch((e) => say(errText(e), true));
    const vis = () => {
      if (document.hidden) flushHw();
      api.setVisible(!document.hidden);
    };
    document.addEventListener('visibilitychange', vis);
    window.addEventListener('pagehide', flushHw);
    return () => {
      un.forEach((p) => p.then((f) => f()));
      document.removeEventListener('visibilitychange', vis);
      window.removeEventListener('pagehide', flushHw);
    };
  });

  $effect(() => store('prizma.sceneName', sceneName));
  $effect(() => store('prizma.favs', favs));
  $effect(() => {
    document.documentElement.lang = i18n.lang; // the tray menu follows the interface language
    api.setLanguage(i18n.lang).catch(() => {});
  });
  $effect(() => {
    store('prizma.layout', layoutId);
    api.setLayout(layoutId);
  });
  $effect(() => {
    store('prizma.desk', desk);
    const q = matchMedia('(prefers-color-scheme: dark)');
    const set = () => (document.documentElement.dataset.desk = desk === 'auto' ? (q.matches ? 'dark' : 'light') : desk);
    set();
    q.addEventListener('change', set);
    return () => q.removeEventListener('change', set);
  });
  $effect(() => {
    if (!ready) return;
    const snap = $state.snapshot(scene) as Scene;
    store('prizma.scene', snap);
    const wanted = source === 'live' && (engine === 'live' || view === 'light');
    if (wanted) api.enginePreview(snap);
    else if (untrack(() => engine) !== 'live') api.enginePreview(null);
    if (!wanted && !auto.exe) liveColours = null;
  });
</script>

<svelte:window onkeydown={onkey} />

<div class="app">
  <Titlebar {view} {connected} live={perkey} {lock} onview={goto} />
  {#if view === 'light' && geo}
    <div class="light">
      <main>
        <div class="stage">
          <Board keys={geo.keys} bounds={geo.bounds} paint={paintBoard} lock={!!lock} mask={layersOpen && source === 'live' && layer.keys.length ? layer.keys : null} onpaint={painting ? paintKey : null} />
        </div>

        <div class="now">
          <div class="name">
            <h1>{title}</h1>
            <p class:bad={failed} role="status">{status}</p>
          </div>
          {#if painting}<button class="solid" onclick={() => (painting = false)}>{t('st.done')}</button>{/if}
          {#if source === 'live'}
            {#if past.length}<button class="text" title={`${t('c.undo')} (Ctrl+Z)`} aria-label={t('c.undo')} onclick={() => travel(true)}><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 6.5h6.5a3.5 3.5 0 0 1 0 7H6M3 6.5 6 3.5M3 6.5l3 3" /></svg></button>{/if}
            <button class="text" onclick={() => goto('scenes')}><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 2.5h8v11l-4-3-4 3z" /></svg>{t('sc.save')}</button>
            <button class="text" aria-expanded={layersOpen} onclick={() => { layersOpen = !layersOpen; painting = false; }}><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2 14 5.2 8 8.4 2 5.2zM2.5 8.4 8 11.3l5.5-2.9M2.5 11.2 8 14l5.5-2.8" /></svg>{t('c.layers')}{#if scene.layers.length > 1}&nbsp;({scene.layers.length}){/if}</button>
          {/if}
          <button class="solid" disabled={!connected} onclick={toggleOff}><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2v6M4.6 4.2a5 5 0 1 0 6.8 0" /></svg>{auto.dark === 'off' ? t('c.on') : t('c.off')}</button>
        </div>

        <div class="controls">
          {#if source === 'hw'}
            {#if hwInfo?.colour}<Colours kind="hw" colours={hw.colour ? [hw.colour] : []} onchange={(c) => changeHw({ colour: c[0] ?? null })} />{/if}
            {#if hwInfo?.animated}
              <label class="dir"><span>{t('c.direction')}</span>
                <select class="field" value={hw.reverse ? '1' : ''} onchange={(e) => changeHw({ reverse: !!e.currentTarget.value })}><option value="">{t('c.normal')}</option><option value="1">{t('c.reverse')}</option></select>
              </label>
              <div class="sl"><Slider label={t('c.speed')} value={hw.speed} min={1} max={5} step={1} show={`${hw.speed} / 5`} onchange={(v) => changeHw({ speed: v })} /></div>
            {/if}
            <div class="sl"><Slider label={t('c.brightness')} value={hw.brightness} min={0} max={4} step={1} show={`${hw.brightness + 1} / 5`} onchange={(v) => changeHw({ brightness: v })} /></div>
          {:else}
            {#if sw.uses.colours}<Colours kind={sw.kind === 'solid' ? 'single' : 'multi'} colours={layer.effect.colours} onchange={(c) => editEffect({ colours: c })} />{/if}
            {#if sw.uses.direction}
              <label class="dir"><span>{t('c.direction')}</span>
                <select class="field" value={layer.effect.direction} onchange={(e) => editEffect({ direction: e.currentTarget.value })}>{#each sw.uses.direction as d (d)}<option value={d}>{tx(DIRECTIONS[d])}</option>{/each}</select>
              </label>
            {/if}
            {#if sw.kind !== 'solid' && !['cpu', 'gpu', 'ram'].includes(sw.kind)}<div class="sl"><Slider label={t('c.speed')} value={layer.effect.speed} min={0.2} max={3} step={0.1} show={times(layer.effect.speed)} onchange={(v) => editEffect({ speed: v })} /></div>{/if}
            {#if sw.uses.scale}<div class="sl"><Slider label={t('c.size')} value={layer.effect.scale} min={0.4} max={3} step={0.1} show={times(layer.effect.scale)} onchange={(v) => editEffect({ scale: v })} /></div>{/if}
            <div class="sl"><Slider label={t('c.brightness')} value={layer.effect.brightness} min={0.05} max={1} step={0.05} show={`%${Math.round(layer.effect.brightness * 100)}`} onchange={(v) => editEffect({ brightness: v })} /></div>
          {/if}
        </div>

        {#if layersOpen && source === 'live'}
          <LayersPanel {scene} selected={sel} keys={geo.keys} bounds={geo.bounds} {painting} onscene={setScene} onselect={(i) => (sel = i)} onpainting={(on) => (painting = on)} onadd={addLayer} />
        {/if}
      </main>

      <aside>
        <div class="find">
          <input class="field" type="search" placeholder={t('fx.find')} aria-label={t('fx.find')} bind:value={query} />
          {#if perkey || favs.length}
          <div class="words">
            {#each [['all', t('fx.all')], ...(favs.length ? [['fav', t('fx.fav')]] : []), ...(perkey ? [...GROUPS.map((g) => [g.id, tx(g.name)]), ['hw', t('fx.hwShort')]] : [])] as [id, name] (id)}
              <button class:on={!query && filter === id} aria-pressed={!query && filter === id} onclick={() => { filter = id; query = ''; list?.scrollTo(0, 0); }}>{name}</button>
            {/each}
          </div>
          {/if}
        </div>
        <div class="library" bind:this={list}>
          {#if !perkey}<p class="muted">{t('fx.noLive')}</p>{/if}
          {#each sections as sec (sec.id)}
            {#if sec.name}<h3>{sec.name}</h3>{/if}
            <div class="grid">
              {#each sec.items as it (it.id)}
                <div class="fx" role="presentation" onpointerenter={() => (hover = it.id)} onpointerleave={() => (hover = null)}>
                  <button class="go" aria-pressed={current === it.id} onclick={() => pick(it.id)}>
                    <Mini keys={geo.keys} bounds={geo.bounds} paint={it.paint} run={hover === it.id} />
                    <span class:on={current === it.id}>{it.name}</span>
                  </button>
                  <button class="star" class:on={favs.includes(it.id)} aria-pressed={favs.includes(it.id)} title={favs.includes(it.id) ? t('fx.removeFav') : t('fx.addFav')} aria-label={`${it.name}: ${favs.includes(it.id) ? t('fx.removeFav') : t('fx.addFav')}`} onclick={() => toggleFav(it.id)}>
                    <svg viewBox="0 0 16 16"><path d="M8 1.8l1.9 4 4.3.5-3.2 3 .9 4.3L8 11.4l-3.9 2.2.9-4.3-3.2-3 4.3-.5z" /></svg>
                  </button>
                </div>
              {/each}
            </div>
          {:else}
            <p class="muted">{t('fx.none')}</p>
          {/each}
        </div>
      </aside>
    </div>
  {:else if view === 'scenes' && geo}
    <ScenesView {saved} current={auto.exe ? auto.scene : source === 'live' ? sceneName : null} keys={geo.keys} bounds={geo.bounds} {say} onstart={(s) => { showScene(s); startLive(); }} onsave={saveScene} ondelete={deleteScene} />
  {:else if view === 'auto'}
    <AutoView {prefs} {saved} onprefs={changePrefs} />
  {:else if view === 'settings'}
    <SettingsView {layouts} {layoutId} {desk} {prefs} live={perkey} {autostart} {say} onlayout={(id) => (layoutId = id)} ondesk={(d) => (desk = d)} onprefs={changePrefs} onautostart={toggleAutostart} />
  {/if}
  {#if message && view !== 'light'}<p class="note" class:bad={failed} role="status">{message}</p>{/if}
</div>

<style>
  .app { height: 100vh; display: grid; grid-template-rows: 56px minmax(0, 1fr); }
  .light { display: grid; grid-template-columns: minmax(0, 1fr) clamp(330px, 32vw, 520px); min-height: 0; }
  .light main { display: flex; flex-direction: column; min-height: 0; min-width: 0; padding-bottom: 26px; }
  .stage { position: relative; z-index: 0; flex: 1 1 0; min-height: 230px; }
  .now, .controls, .light main > :global(.layers) { position: relative; z-index: 1; flex: none; }
  .now { display: flex; align-items: center; gap: 12px; padding: 0 32px; }
  .name { flex: 1; min-width: 0; }
  h1 { font-size: 36px; line-height: 1.1; font-weight: 600; letter-spacing: -0.025em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .name p { margin-top: 3px; min-height: 20px; color: var(--ink-2); }
  .name p.bad { color: var(--bad); font-weight: 600; }
  .controls { z-index: 2; display: flex; flex-wrap: wrap; align-items: flex-start; gap: 14px 32px; padding: 18px 32px 0; }
  .sl { flex: 1 1 110px; max-width: 220px; }
  .dir { display: grid; gap: 5px; font-size: 14px; color: var(--ink-2); }
  .dir select { height: 29px; padding: 0 30px 0 11px; font-weight: 600; color: var(--ink); }

  aside { display: flex; flex-direction: column; min-height: 0; border-left: 1px solid var(--line); }
  .find { display: grid; gap: 14px; padding: 6px 24px 16px; border-bottom: 1px solid var(--line); }
  .library { flex: 1; min-height: 0; overflow-y: scroll; padding: 0 12px 28px 24px; }
  .library h3 { position: sticky; top: 0; z-index: 1; padding: 16px 0 10px; background: var(--desk); }
  .library > .muted, .grid:first-child { padding-top: 16px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(112px, 1fr)); gap: 16px; }
  .fx { position: relative; }
  .go { display: grid; gap: 3px; width: 100%; font-size: 14px; line-height: 1.2; }
  .go :global(canvas) { transition: transform 90ms; }
  .go:active :global(canvas) { transform: scale(0.97); }
  .go span { justify-self: start; }
  .go span.on { font-weight: 700; text-decoration: underline; text-decoration-thickness: 2px; text-underline-offset: 4px; }
  .star { position: absolute; right: 3px; top: 3px; width: 24px; height: 24px; display: grid; place-items: center; color: #fff; background: #101113; border-radius: 0 3px 0 4px; opacity: 0; }
  .fx:hover .star, .star:focus-visible, .star.on { opacity: 1; }
  .star svg { width: 15px; fill: none; stroke: currentColor; stroke-width: 1.2; }
  .star.on svg { fill: currentColor; }
  @media (max-width: 1240px) {
    h1 { font-size: 26px; }
    .now { gap: 9px; }
    .now :global(button) { padding: 0 10px; font-size: 14px; }
  }
  @media (max-height: 780px) {
    .light main { padding-bottom: 16px; }
    .stage { min-height: 200px; }
    .controls { padding-top: 12px; gap: 8px 28px; }
  }
  .note { position: fixed; left: 32px; bottom: 20px; padding: 10px 16px; border-radius: 5px; background: var(--ink); color: var(--on-ink); }
  .note.bad { background: var(--bad); }
</style>
