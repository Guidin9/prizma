// Drives the built interface in a headless browser with a made-up app core. No keyboard needed.
//   npm run build && npm run test:ui [-- --shots <folder>]
// Uses the browser named by PRIZMA_BROWSER, else a Playwright headless shell, else Microsoft Edge;
// always with a throwaway profile.
import { chromium } from 'playwright-core';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const BUILD = path.join(ROOT, 'build');
const at = process.argv.indexOf('--shots');
const SHOTS = at > 0 ? process.argv[at + 1] : null;
if (SHOTS) fs.mkdirSync(SHOTS, { recursive: true });

const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.woff2': 'font/woff2', '.png': 'image/png' };
const server = http.createServer((req, res) => {
  let f = path.join(BUILD, decodeURIComponent(req.url.split('?')[0]));
  if (!fs.existsSync(f) || fs.statSync(f).isDirectory()) f = path.join(BUILD, 'index.html');
  res.setHeader('content-type', TYPES[path.extname(f)] ?? 'application/octet-stream');
  res.end(fs.readFileSync(f));
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const url = `http://127.0.0.1:${server.address().port}/`;

const layouts = fs.readFileSync(path.join(ROOT, 'src-tauri/layouts/k617.json'), 'utf8');
const KEYS = JSON.parse(layouts).layouts[0].keys.length;
const catalog = [...fs.readFileSync(path.join(ROOT, 'src-tauri/src/k617/effects.rs'), 'utf8').matchAll(/EffectInfo \{ id: (0x\w+|OFF), key: "(\w+)", name: "([^"]+)", animated: (\w+), colour: (\w+)/g)]
  .map((m) => ({ id: m[1] === 'OFF' ? 22 : +m[1], key: m[2], name: m[3], animated: m[4] === 'true', colour: m[5] === 'true' }));

// For screenshots the pictures come from the real engine, through the Rust test program.
const deps = path.join(ROOT, 'src-tauri/target/debug/deps');
const engine = SHOTS && fs.existsSync(deps) ? fs.readdirSync(deps).filter((f) => /^prizma_lib-.*\.exe$/.test(f)).map((f) => path.join(deps, f)).sort((a, b) => fs.statSync(b).mtimeMs - fs.statSync(a).mtimeMs)[0] : null;
let asked = 0;
const drawn = new Map();
function draw(layout, scenes, frames) {
  const key = JSON.stringify([layout, scenes, frames]);
  if (!drawn.has(key)) drawn.set(key, drawNow(layout, scenes, frames));
  return drawn.get(key);
}
function drawNow(layout, scenes, frames) {
  if (!engine) return Buffer.alloc((frames + 1) * KEYS * 3 * scenes.length, 150).toString('base64');
  const file = path.join(os.tmpdir(), `prizma-thumbs-${process.pid}-${asked++}.json`);
  fs.writeFileSync(file, JSON.stringify({ layout, scenes, frames }));
  execFileSync(engine, ['draw_for_interface_tests', '--ignored'], { env: { ...process.env, PRIZMA_THUMBS: file }, stdio: 'ignore' });
  const px = file.replace(/json$/, 'px');
  const out = fs.readFileSync(px).toString('base64');
  fs.rmSync(file);
  fs.rmSync(px);
  return out;
}

const layer = (kind, colours = [], more = {}) => ({ effect: { kind, speed: 1, brightness: 1, colours, direction: 'right', scale: 1 }, opacity: 1, blend: 'normal', keys: [], visible: true, ...more });
const SAVED = [
  { name: 'Aurora', scene: { layers: [layer('aurora'), layer('solid', [[255, 0, 0]], { keys: ['W', 'A', 'S', 'D'] })] } },
  { name: 'Music', scene: { layers: [layer('spectrum')] } },
  { name: 'Night', scene: { layers: [layer('solid', [[255, 90, 20]])] } },
];

const kept = path.join(process.env.LOCALAPPDATA ?? '', 'ms-playwright');
const shell = fs.existsSync(kept) ? fs.readdirSync(kept).filter((d) => d.startsWith('chromium_headless_shell-')).map((d) => path.join(kept, d, 'chrome-headless-shell-win64/chrome-headless-shell.exe')).findLast((f) => fs.existsSync(f)) : null;
const executablePath = process.env.PRIZMA_BROWSER ?? shell;
const browser = await chromium.launch(executablePath ? { executablePath } : { channel: 'msedge' });
const problems = [];
let passed = 0;
function ok(what, value) {
  if (value) passed++;
  else problems.push(what);
  console.log(value ? '  ok  ' : '  FAIL', what);
}

/** A window of its own. `live`: the first saved scene is already running. */
async function open({ perkey = true, lang = 'en', desk = 'light', live = false, layout = null, winLayout = 'tr_iso', remembers = null, w = 1320, h = 840 } = {}) {
  const context = await browser.newContext({ viewport: { width: w, height: h } });
  const p = await context.newPage();
  p.on('pageerror', (e) => problems.length < 12 && problems.push(`page error: ${e}`));
  p.on('console', (m) => m.type() === 'error' && problems.push(`console: ${m.text()}`));
  await p.exposeFunction('__draw', draw);
  await p.addInitScript((o) => {
    localStorage.setItem('prizma.lang', o.lang);
    localStorage.setItem('prizma.desk', JSON.stringify(o.desk));
    if (o.layout) localStorage.setItem('prizma.layout', JSON.stringify(o.layout));
    const mine = o.remembers ?? (o.live ? o.saved[0] : null);
    if (mine) {
      localStorage.setItem('prizma.scene', JSON.stringify(mine.scene));
      localStorage.setItem('prizma.sceneName', JSON.stringify(mine.name));
    }
    const calls = (window.__calls = []);
    const heard = {};
    const cbs = {};
    let n = 1;
    let saved = o.saved;
    let prefs = { brightness: 1, dark_with_screen: true, dark_on_lock: false, idle_min: 0, rules: [], times: [], status: { volume: false, mic: false, caps: false }, fine: false };
    const hw = { id: 3, colour: null, speed: 4, brightness: 4, reverse: false };
    const emit = (window.__emit = (event, payload) => (heard[event] ?? []).forEach((g) => g({ event, id: 0, payload })));
    const same = (a, b) => a.toLowerCase() === b.trim().toLowerCase();
    let shown = 0;
    const frame = async (scene) => {
      const mine = ++shown;
      const px = Uint8Array.from(atob(await window.__draw(o.layout ?? o.winLayout, [scene], 0)), (c) => c.charCodeAt(0));
      if (mine === shown) emit('engine-frame', Array.from({ length: px.length / 3 }, (_, i) => [px[i * 3], px[i * 3 + 1], px[i * 3 + 2]]));
    };
    const core = {
      status: () => ({ connected: true, perkey: o.perkey, lock: false, effect: hw, stored: o.catalog.map((e) => ({ ...hw, id: e.id })), engine: o.live ? 'live' : 'off', error: null }),
      layouts: () => o.layouts, effect_catalog: () => o.catalog, get_layout: () => o.winLayout,
      thumbs: async (a) => Uint8Array.from(atob(await window.__draw(a.layout, a.scenes, a.frames)), (c) => c.charCodeAt(0)).buffer,
      scenes_list: () => saved,
      scene_save: ({ name, scene }) => (saved = [...saved.filter((s) => !same(s.name, name)), { name, scene }].sort((a, b) => a.name.localeCompare(b.name))),
      scene_rename: ({ from, to }) => { if (saved.some((s) => s.name !== from && same(s.name, to))) throw 'another scene has this name'; return (saved = saved.map((s) => (s.name === from ? { ...s, name: to.trim() } : s))); },
      scene_delete: ({ name }) => (saved = saved.filter((s) => s.name !== name)),
      prefs_get: () => prefs, prefs_set: (a) => (prefs = a.prefs),
      auto_state: () => ({ dark: '', scene: null, exe: null, until: null }),
      live_scene: () => (o.live ? o.saved[0].scene : null),
      engine_preview: ({ scene }) => { if (scene) frame(scene); return null; },
      engine_start: ({ scene }) => { frame(scene); return null; },
      apply_effect: (a) => a.effect, open_programs: () => ['chrome.exe', 'spotify.exe'], diagnostics: () => 'diag',
      'plugin:autostart|is_enabled': () => true,
      'plugin:event|listen': (a) => { (heard[a.event] ??= []).push(cbs[a.handler]); return n++; },
    };
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main', windowLabel: 'main' } },
      transformCallback: (g) => { const i = n++; cbs[i] = g; return i; },
      invoke: async (name, args) => {
        calls.push([name, args instanceof Uint8Array ? null : JSON.parse(JSON.stringify(args ?? null))]);
        const r = core[name] ? await core[name](args) : null;
        return r instanceof ArrayBuffer ? r : structuredClone(r);
      },
    };
  }, { layouts, catalog, saved: SAVED, perkey, lang, desk, live, layout, winLayout, remembers });
  await p.goto(url);
  await p.waitForSelector('.fx');
  await p.waitForTimeout(SHOTS ? 2500 : 300);
  return p;
}
const tab = (p, name) => p.locator('header nav button', { hasText: name }).click();
const calls = (p, name) => p.evaluate((n) => window.__calls.filter((c) => c[0] === n).map((c) => c[1]), name);
const shot = (p, name) => SHOTS && p.screenshot({ path: path.join(SHOTS, `${name}.png`) });
const title = (p) => p.locator('h1').innerText();
const pickFx = (p, name) => p.locator('.go').filter({ has: p.locator('span', { hasText: new RegExp(`^${name}$`) }) }).first().click();
/** Middle of a key on the big keyboard, found through the layout. */
async function keyPos(p, id) {
  return p.evaluate(([json, id, lay]) => {
    const l = JSON.parse(json).layouts.find((x) => x.id === lay);
    const c = document.querySelector('.stage canvas').getBoundingClientRect();
    const r = l.keys.find((k) => k.ansi === id).rects[0];
    const all = l.keys.flatMap((k) => k.rects);
    const [x0, x1] = [Math.min(...all.map((a) => a[0])), Math.max(...all.map((a) => a[2]))];
    // same arithmetic as Board.svelte
    const [bw, bh] = [x1 - x0 + 20, 160 - 14 + 36.5 + 10];
    const s = Math.min((c.width - 64) / bw, (c.height - 56 - 120 - 36) / bh, 3);
    return [c.x + (c.width - bw * s) / 2 - (x0 - 10) * s + ((r[0] + r[2]) / 2) * s, c.y + 56 + (c.height - 176 - bh * s) / 2 - (14 - 9.6) * s + ((r[1] + r[3]) / 2) * s];
  }, [layouts, id, 'tr_iso']);
}

const TESTS = {
  async 'the keyboard stands still'() {
    for (const [w, h] of [[1320, 840], [1250, 760], [1080, 720]]) {
      const p = await open({ w, h, live: true });
      const seen = new Set();
      const spill = [];
      const look = async (what) => {
        const [y, height, over] = await p.evaluate(() => {
          const r = document.querySelector('.stage').getBoundingClientRect();
          const c = document.querySelector('.controls');
          return [r.y, r.height, [...c.children].some((k) => k.getBoundingClientRect().bottom > c.getBoundingClientRect().bottom + 1)];
        });
        seen.add(`${y}/${height}`);
        if (over) spill.push(what);
      };
      const n = await p.locator('.go').count();
      for (let i = 0; i < n; i++) {
        await p.locator('.go').nth(i).click();
        await look(await p.locator('.go').nth(i).innerText());
      }
      await pickFx(p, 'Rainbow wave');
      await p.getByRole('button', { name: /^Layers/ }).click();
      await look('layers');
      await p.getByRole('button', { name: 'Add layer' }).click();
      await look('new layer');
      ok(`${w}x${h}: same place for ${n} effects and the layers (${[...seen].join(' ')})`, seen.size === 1);
      ok(`${w}x${h}: controls fit ${spill.join(', ')}`, spill.length === 0);
      await shot(p, `layers-${w}`);
      await p.context().close();
    }
  },
  async 'painting keys'() {
    const p = await open();
    await pickFx(p, 'Paint keys');
    const [q, w, e] = await Promise.all(['Q', 'W', 'E'].map((k) => keyPos(p, k)));
    await p.mouse.move(...q);
    await p.mouse.down();
    await p.mouse.move(...w, { steps: 6 });
    await p.mouse.move(...e, { steps: 6 });
    await p.mouse.up();
    const paint = async () => (await calls(p, 'engine_preview')).at(-1).scene.layers[0].effect.paint ?? {};
    ok('a stroke paints the keys it crosses', JSON.stringify(Object.keys(await paint()).sort()) === '["E","Q","W"]');
    await p.locator('.controls .chip').nth(5).click();
    await p.mouse.click(...w);
    ok('another colour goes over the first', (await paint()).W.join() === '60,90,255');
    await p.mouse.click(...w);
    ok('the same colour again takes it off', !('W' in (await paint())));
    await p.getByRole('button', { name: 'Eraser' }).click();
    await p.mouse.click(...q);
    ok('the eraser erases', JSON.stringify(Object.keys(await paint())) === '["E"]');
    await p.keyboard.press('Control+z');
    ok('undo brings it back', 'Q' in (await paint()));
    await p.locator('.controls .chip').nth(2).click();
    await p.getByRole('button', { name: 'Paint all' }).click();
    ok('paint all', Object.keys(await paint()).length === KEYS);
    await shot(p, 'paint');
    await p.getByRole('button', { name: 'Clear' }).click();
    ok('clear', Object.keys(await paint()).length === 0);
    await p.getByRole('button', { name: /^Layers/ }).click();
    await p.getByRole('button', { name: 'Add layer' }).click();
    await pickFx(p, 'Paint keys');
    await p.mouse.click(...e);
    const top = (await calls(p, 'engine_preview')).at(-1).scene.layers[1];
    ok('a new layer can be painted anywhere', top.keys.length === 0 && 'E' in top.effect.paint);
    ok('light was started', (await calls(p, 'engine_start')).length >= 1);
    await p.context().close();
  },
  async 'scenes'() {
    const p = await open({ live: true });
    ok('the title is the scene, not a layer', (await title(p)) === 'Aurora');
    await shot(p, 'light');
    await p.locator('.controls input[type=range]').first().press('ArrowLeft');
    ok('a change shows', (await title(p)) === 'Aurora, changed');
    await p.getByRole('button', { name: 'Save changes' }).click();
    await p.waitForTimeout(80);
    const saves = await calls(p, 'scene_save');
    ok('and is saved in place', saves.length === 1 && saves[0].name === 'Aurora' && (await title(p)) === 'Aurora');
    await tab(p, 'Scenes');
    await p.locator('.go', { hasText: 'Night' }).click();
    await tab(p, 'Lighting');
    ok('another scene, another title', (await title(p)) === 'Night');
    await p.keyboard.press('Control+z');
    ok('undo brings the name back too', (await title(p)) === 'Aurora');
    await tab(p, 'Scenes');
    await p.locator('#scene-name').fill('night');
    await p.getByRole('button', { name: 'Save scene' }).click();
    ok('a taken name is not written over at once', (await calls(p, 'scene_save')).length === 1 && (await p.getByText('already a scene').count()) === 1);
    await shot(p, 'scenes');
    await p.getByRole('button', { name: 'Replace it' }).click();
    await p.waitForTimeout(80);
    ok('but after saying so', (await calls(p, 'scene_save')).length === 2);
    const card = p.locator('li').filter({ hasText: 'Music' });
    await card.getByRole('button', { name: 'Rename' }).click();
    await p.locator('.rename input').fill('Aurora');
    await p.getByRole('button', { name: 'OK' }).click();
    ok('a name can only be used once', (await p.locator('.note.bad').innerText()).includes('another scene has this name'));
    await p.locator('.rename input').fill('Party');
    await p.locator('.rename input').press('Enter');
    await p.waitForTimeout(80);
    ok('rename', (await p.locator('li', { hasText: 'Party' }).count()) === 1 && (await p.locator('li', { hasText: 'Music' }).count()) === 0);
    await p.context().close();
    // the light was changed from the tray while the window was closed
    const q = await open({ live: true, remembers: { scene: SAVED[2].scene, name: 'Night' } });
    ok('a scene started from the tray keeps its own name', (await title(q)) === 'Aurora');
    await q.context().close();
  },
  async 'scene codes carry painted keys'() {
    const p = await open();
    await tab(p, 'Scenes');
    const code = (scene) => 'PRIZMA1:' + Buffer.from(JSON.stringify({ name: 'Gift', scene })).toString('base64');
    const paint = { Q: [1, 2, 300], '<img src=x onerror=alert(1)>': [1, 1, 1], W: 'red' };
    await p.locator('#scene-code').fill(code({ layers: [{ ...layer('paint'), effect: { ...layer('paint').effect, paint, evil: 1 } }, { effect: { kind: 'nope' } }] }));
    await p.getByRole('button', { name: 'Add from code' }).click();
    await p.waitForTimeout(80);
    const got = (await calls(p, 'scene_save'))[0]?.scene;
    ok('only sane values get through', got?.layers.length === 1 && JSON.stringify(got.layers[0].effect.paint) === '{"Q":[1,2,255],"W":[0,0,0]}' && !('evil' in got.layers[0].effect));
    await p.locator('#scene-code').fill('hello');
    await p.getByRole('button', { name: 'Add from code' }).click();
    ok('nonsense is refused', (await p.locator('.note.bad').count()) === 1);
    await p.context().close();
  },
  async 'automatic'() {
    const p = await open({ live: true });
    await tab(p, 'Automatic');
    await p.locator('input[type=time]').first().fill('21:30');
    await p.locator('form').nth(1).locator('select').selectOption('Night');
    await p.locator('form').nth(1).getByRole('button', { name: 'Add' }).click();
    await p.getByLabel('volume changes').click();
    await p.waitForTimeout(400);
    const prefs = (await calls(p, 'prefs_set')).at(-1).prefs;
    ok('a time rule', JSON.stringify(prefs.times) === '[{"from":1290,"to":420,"scene":"Night"}]');
    ok('status lights', prefs.status.volume === true && prefs.status.mic === false);
    await p.locator('form').first().locator('select').first().selectOption('*');
    for (const [typed, scene] of [['C:\\Games\\Game.EXE', 'Night'], ['game', 'Music']]) {
      await p.locator('form').first().locator('input').fill(typed);
      await p.locator('form').first().locator('select').nth(1).selectOption(scene);
      await p.locator('form').first().getByRole('button', { name: 'Add' }).click();
      await p.locator('form').first().locator('select').first().selectOption('*');
    }
    await p.waitForTimeout(400);
    ok('one rule per program, the last one counts', JSON.stringify((await calls(p, 'prefs_set')).at(-1).prefs.rules) === '[{"exe":"game.exe","scene":"Music"}]');
    await p.locator('li input[type=time]').first().fill('07:00');
    await p.waitForTimeout(1500);
    ok('a rule survives being changed halfway', (await p.locator('li input[type=time]').count()) === 2);
    await p.locator('li input[type=time]').first().fill('21:30');
    await shot(p, 'automatic');
    await p.evaluate(() => window.__emit('auto-state', { dark: '', scene: 'Night', exe: null, until: 420 }));
    await tab(p, 'Lighting');
    ok('says why another scene shows', (await p.locator('.status').innerText()).includes('until 07:00'));
    await p.context().close();
  },
  async 'settings'() {
    const p = await open({ lang: 'tr' });
    await tab(p, 'Ayarlar');
    ok('the light follows the screen only', (await p.getByLabel('Ekran kapanınca').isChecked()) && !(await p.getByLabel('Windows kilitliyken').isChecked()) && (await p.locator('.idle .on').innerText()) === 'Sönmesin');
    ok('percent the Turkish way', (await p.locator('em').first().innerText()) === '%100');
    await p.getByLabel('Kısık ışıkta').click();
    await p.waitForTimeout(400);
    ok('fine dimming reaches the core', (await calls(p, 'prefs_set')).at(-1).prefs.fine === true);
    await shot(p, 'settings-tr');
    await p.context().close();
  },
  async 'first start'() {
    const p = await open({ winLayout: 'ansi' });
    ok('the layout comes from Windows', (await calls(p, 'set_layout')).at(-1).id === 'ansi');
    ok('and one chosen before stays', (await calls(await open({ winLayout: 'ansi', layout: 'tr_iso' }), 'set_layout')).at(-1).id === 'tr_iso');
    await p.context().close();
  },
  async 'a keyboard without live light'() {
    const p = await open({ perkey: false, layout: 'ansi' });
    ok('only two sections', (await p.locator('header nav button').allInnerTexts()).join() === 'Lighting,Settings');
    ok('only its 20 effects, and why', (await p.locator('.fx').count()) === 20 && (await p.getByText('no USB channel').count()) === 1);
    await pickFx(p, 'Collision');
    await p.waitForTimeout(500);
    const applied = await calls(p, 'apply_effect');
    ok('one write per choice', applied.length === 1 && applied[0].effect.id === 0x13);
    ok('live light is never started', (await calls(p, 'engine_start')).length === 0);
    await shot(p, 'no-live');
    await p.context().close();
  },
};
if (SHOTS) {
  TESTS['pictures'] = async () => {
    const wave = await open();
    await pickFx(wave, 'Rainbow wave');
    await wave.mouse.move(400, 600);
    await wave.waitForTimeout(900);
    await shot(wave, 'wave');
    await wave.context().close();
    const own = await open();
    await pickFx(own, 'Paint keys');
    await own.locator('.controls .chip').nth(5).click();
    await own.getByRole('button', { name: 'Paint all' }).click();
    for (const [chip, ids] of [[0, ['W', 'A', 'S', 'D']], [2, ['Q', 'E', 'R', 'F']], [4, ['1', '2', '3', '4', '5']], [6, ['Space', 'LShift', 'LCtrl']], [1, ['Esc']]]) {
      await own.locator('.controls .chip').nth(chip).click();
      for (const id of ids) await own.mouse.click(...(await keyPos(own, id)));
    }
    await own.waitForTimeout(900);
    await shot(own, 'paint-own');
    await own.context().close();
    const p = await open({ desk: 'dark', live: true });
    await p.getByRole('button', { name: /^Layers/ }).click();
    await p.waitForTimeout(900);
    await shot(p, 'layers-dark');
    await p.context().close();
  };
}

const names = Object.keys(TESTS);
await Promise.all([0, 1, 2].map(async () => {
  for (let name; (name = names.shift()); ) {
    try {
      await TESTS[name]();
      console.log(name);
    } catch (e) {
      problems.push(`${name}: ${String(e).split('\n').slice(0, 3).join(' ')}`);
    }
  }
}));
await browser.close();
server.close();
console.log(problems.length ? `\n${problems.length} problem(s):\n  ${problems.join('\n  ')}` : `\nall ${passed} checks passed`);
process.exit(problems.length ? 1 : 0);
