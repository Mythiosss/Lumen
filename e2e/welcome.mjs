// End-to-end test for the first-run welcome: fresh install, inline validation, an unreachable server,
// Back keeping what was typed, a keyless connection, preferences, finishing, revisiting from Settings,
// skipping with Escape, and settings from a version before the welcome existed.
// Windows only. Usage: node e2e/welcome.mjs <path to debug lumen.exe> [screenshot folder]
// Every run uses its own new data and WebView2 folders, deleted when done.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import assert from 'node:assert';
import { spawn, spawnSync } from 'node:child_process';
import { startMock } from './mock.mjs';

const exe = process.argv[2];
const shots = process.argv[3];
assert(exe && fs.existsSync(exe), 'usage: node e2e/welcome.mjs <path to debug lumen.exe> [screenshot folder]');
const { server, base, calls } = await startMock();
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const portOpen = () => fetch('http://127.0.0.1:9223/json/version').then(() => true, () => false);
assert(!(await portOpen()), 'port 9223 is already in use; close other debug sessions first');
const temps = [];
const tempDir = (name) => { const d = fs.mkdtempSync(path.join(os.tmpdir(), name)); temps.push(d); return d; };

// Starts the app on a data folder and returns helpers bound to its window.
async function launch(dir) {
  const web = tempDir('lumen-e2e-webview-');
  const child = spawn(exe, [], { env: { ...process.env, LUMEN_E2E_CONFIRM: 'yes', LUMEN_E2E_DATA_DIR: dir, WEBVIEW2_USER_DATA_FOLDER: web }, stdio: 'ignore' });
  let target;
  for (let t = 0; t < 120 && !target; t++) { await wait(500); try { target = (await (await fetch('http://127.0.0.1:9223/json/list')).json()).find((p) => p.type === 'page'); } catch {} }
  assert(target, 'the app did not open a debuggable window (was it built with the e2e TAURI_CONFIG?)');
  let id = 0;
  const pending = new Map();
  const problems = [];
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  ws.onmessage = (m) => {
    const d = JSON.parse(m.data);
    if (d.method === 'Runtime.exceptionThrown') problems.push(d.params.exceptionDetails.exception?.description || d.params.exceptionDetails.text);
    pending.get(d.id)?.(d);
  };
  await new Promise((r) => (ws.onopen = r));
  const cdp = (method, params = {}) => new Promise((res) => { pending.set(++id, res); ws.send(JSON.stringify({ id, method, params })); });
  await cdp('Runtime.enable');
  const js = async (expression) => {
    const r = await cdp('Runtime.evaluate', { expression: `(async () => (${expression}))()`, awaitPromise: true, returnByValue: true });
    if (r.result.exceptionDetails) throw new Error(`${expression}\n  → ${r.result.exceptionDetails.exception?.description ?? 'eval failed'}`);
    return r.result.result.value;
  };
  const until = async (expr, ms = 8000) => { for (let t = 0; t < ms; t += 100) { if (await js(expr).catch(() => false)) return; await wait(100); } throw new Error(`timed out waiting for: ${expr}`); };
  const shot = async (name) => { if (!shots) return; const r = await cdp('Page.captureScreenshot', { format: 'png' }); fs.writeFileSync(path.join(shots, name), Buffer.from(r.result.data, 'base64')); };
  const key = async (k, code) => { for (const type of ['rawKeyDown', 'keyUp']) await cdp('Input.dispatchKeyEvent', { type, key: k, code: k, windowsVirtualKeyCode: code }); await wait(60); };
  const stop = async () => {
    ws.close();
    spawnSync('taskkill', ['/PID', String(child.pid), '/T', '/F']);
    for (let t = 0; t < 100 && (await portOpen()); t++) await wait(100);
  };
  await until(`document.readyState === 'complete' && !!window.api && !!window.lumenWelcome`, 20000);
  await wait(800);
  return { js, until, shot, key, stop, problems };
}

const W = `document.querySelector('dialog.welcome')`;
const results = [];
const step = async (name, fn) => { await fn(); results.push(name); console.log('  ok', name); };
let s;
let code = 0;
try {
  const dirA = tempDir('lumen-e2e-data-');
  s = await launch(dirA);
  const { js, until, shot } = s;
  const click = (text) => js(`(() => { const b = [...${W}.querySelectorAll('button')].find((b) => b.textContent.trim().startsWith(${JSON.stringify(text)}) && !b.disabled); if (!b) throw new Error('no enabled button: ' + ${JSON.stringify(text)}); b.click(); return 1; })()`);
  const title = () => js(`document.getElementById('w-title').textContent`);
  const input = (label) => `[...${W}.querySelectorAll('label.field')].find((l) => l.firstChild.textContent.trim() === ${JSON.stringify(label)})?.querySelector('input, select')`;
  const fill = (label, value) => js(`(() => { const el = ${input(label)}; el.value = ${JSON.stringify(value)}; el.dispatchEvent(new Event('input', { bubbles: true })); el.dispatchEvent(new Event('change', { bubbles: true })); return 1; })()`);
  const settingsFile = () => JSON.parse(fs.readFileSync(path.join(dirA, 'settings.json'), 'utf8'));

  await step('a fresh install opens the welcome, not Settings, and names where keys are kept', async () => {
    await until(`${W}.open`);
    assert.strictEqual(await title(), 'Welcome to Lumen');
    assert.strictEqual(await js(`document.querySelector('dialog.settings')?.open ?? false`), false);
    assert.match(await js(`${W}.querySelector('.w-fine').textContent`), /Windows Credential Manager/);
    assert.strictEqual(await js(`document.activeElement.textContent.trim()`), 'Connect a service', 'the primary action has focus');
    await shot('welcome-hello.png');
  });

  await step('featured services come first; the rest are one click away', async () => {
    await click('Connect a service');
    await until(`!!${W}.querySelector('.w-services')`);
    const names = await js(`[...${W}.querySelectorAll('.w-services b')].map((b) => b.textContent)`);
    assert.deepStrictEqual(names, ['OpenAI', 'Anthropic', 'Google Gemini', 'OpenRouter', 'Ollama']);
    await click('More services');
    await until(`${W}.querySelectorAll('.w-services b').length > 5`);
    await shot('welcome-services.png');
  });

  await step('an empty key is caught inline before any request', async () => {
    const before = calls.length;
    await click('OpenAI');
    await until(`!!${input('API key')}`);
    assert.strictEqual(await js(`${input('Server address')} ?? null`), null, 'a service with a known address does not ask for one');
    await js(`(${W}.querySelector('.w-form').requestSubmit(), 1)`);
    await until(`${input('API key')}.getAttribute('aria-invalid') === 'true'`);
    assert(await js(`!!document.getElementById('w-key-err')?.textContent`), 'the field says what is wrong');
    assert.strictEqual(await js(`document.activeElement === ${input('API key')}`), true, 'focus moves to the field');
    assert.strictEqual(calls.length, before, 'nothing was sent');
    await shot('welcome-invalid.png');
  });

  await step('an unreachable server shows a problem with Try again; Back keeps what was typed', async () => {
    await click('Back');
    await until(`!!${W}.querySelector('.w-services')`);
    await click('Ollama');
    await until(`!!${input('Server address')}`);
    assert.strictEqual(await js(`${input('API key')} ?? null`), null, 'a keyless service asks for no key');
    await fill('Server address', 'http://127.0.0.1:9/v1');
    await fill('Model', 'text-test');
    await click('Connect');
    await until(`!!${W}.querySelector('.w-problem')`, 20000);
    assert.match(await js(`${W}.querySelector('.w-problem').textContent`), /couldn’t connect/);
    assert(await js(`[...${W}.querySelectorAll('.w-problem button')].some((b) => b.textContent === 'Try again')`));
    await shot('welcome-problem.png');
    await click('Back');
    await until(`!!${W}.querySelector('.w-services')`);
    await click('Ollama');
    await until(`!!${input('Server address')}`);
    assert.strictEqual(await js(`${input('Server address')}.value`), 'http://127.0.0.1:9/v1');
    assert.strictEqual(await js(`${input('Model')}.value`), 'text-test');
  });

  await step('a keyless local server connects, lists its models and moves to preferences', async () => {
    await fill('Server address', `${base}/lo/v1`);
    await click('Connect');
    await until(`document.getElementById('w-title').textContent === 'You’re connected'`, 20000);
    assert(calls.some((c) => c.path.startsWith('/lo/v1/models')), 'models were listed');
    const b = await js(`window.api.bootstrap()`);
    assert.strictEqual(b.settings.providers.length, 1);
    assert.strictEqual(b.settings.defaultModel.provider, b.settings.providers[0].id);
    // Connected counts as set up: closing the app on the preferences step does not bring the welcome back.
    assert.strictEqual(b.settings.general.onboarding, 'done');
    await shot('welcome-prefs.png');
  });

  await step('Back from preferences and Connect again updates the same account', async () => {
    await click('Back');
    await until(`!!${W}.querySelector('.w-form')`);
    await click('Connect');
    await until(`document.getElementById('w-title').textContent === 'You’re connected'`, 20000);
    assert.strictEqual((await js(`window.api.bootstrap()`)).settings.providers.length, 1, 'no duplicate account');
  });

  await step('preferences apply at once and are saved', async () => {
    await click('Light');
    await until(`document.documentElement.dataset.theme === 'light'`);
    await shot('welcome-prefs-light.png');
    await click('Dark');
    await until(`document.documentElement.dataset.theme === 'dark'`);
    await js(`(document.getElementById('w-enter').click(), 1)`);
    await until(`window.api.bootstrap().then((b) => b.settings.appearance.theme === 'dark' && b.settings.general.enterSends === false)`);
    await shot('welcome-prefs-dark.png');
  });

  await step('Start chatting closes the welcome, records it as done and focuses the message box', async () => {
    await click('Start chatting');
    await until(`!${W}.open`);
    await until(`window.api.bootstrap().then((b) => b.settings.general.onboarding === 'done')`);
    assert.strictEqual(settingsFile().general.onboarding, 'done');
    assert.strictEqual(await js(`document.activeElement.id`), 'input');
  });

  await step('the guide reopens from Settings → General, and closing it keeps the setup as done', async () => {
    await js(`(window.lumenSettings.open('general'), 1)`);
    await until(`document.querySelector('dialog.settings').open && [...document.querySelectorAll('dialog.settings button')].some((b) => b.textContent.trim() === 'Open')`);
    await js(`([...document.querySelectorAll('dialog.settings .s-row')].find((r) => r.textContent.includes('Welcome guide')).querySelector('button').click(), 1)`);
    await until(`${W}.open && document.getElementById('w-title').textContent === 'Welcome to Lumen'`);
    assert.strictEqual(await js(`document.querySelector('dialog.settings').open`), false);
    await s.key('Escape', 27);
    await until(`!${W}.open`);
    await wait(300);
    assert.strictEqual((await js(`window.api.bootstrap()`)).settings.general.onboarding, 'done');
  });
  assert.deepStrictEqual(s.problems, [], 'page errors');
  await s.stop();

  await step('after a restart the welcome does not return', async () => {
    s = await launch(dirA);
    await wait(700);
    assert.strictEqual(await s.js(`${W}.open`), false);
    assert.strictEqual(await s.js(`document.querySelector('dialog.settings')?.open ?? false`), false);
    await s.stop();
  });

  await step('Escape on a fresh install means "Set up later", and it is remembered', async () => {
    const dirB = tempDir('lumen-e2e-data-');
    s = await launch(dirB);
    await s.until(`${W}.open`);
    await s.key('Escape', 27);
    await s.until(`!${W}.open`);
    await s.until(`window.api.bootstrap().then((b) => b.settings.general.onboarding === 'skipped')`);
    assert.strictEqual(await s.js(`document.querySelector('dialog.settings')?.open ?? false`), false);
    await s.stop();
    s = await launch(dirB);
    await wait(700);
    assert.strictEqual(await s.js(`${W}.open`), false, 'skipped stays skipped');
    assert.strictEqual(await s.js(`document.querySelector('dialog.settings')?.open ?? false`), false, 'and Settings is not forced open');
    await s.stop();
  });

  await step('settings from before the welcome existed: no welcome, nothing overwritten', async () => {
    const dirC = tempDir('lumen-e2e-data-');
    const old = JSON.parse(fs.readFileSync(path.join(dirA, 'settings.json'), 'utf8'));
    delete old.general.onboarding;
    old.appearance.fontSize = 17;
    fs.writeFileSync(path.join(dirC, 'settings.json'), JSON.stringify(old, null, 2));
    s = await launch(dirC);
    await wait(700);
    assert.strictEqual(await s.js(`${W}.open`), false);
    const b = (await s.js(`window.api.bootstrap()`)).settings;
    assert.strictEqual(b.general.onboarding, 'done');
    assert.deepStrictEqual([b.providers.length, b.appearance.theme, b.appearance.fontSize, b.general.enterSends], [1, 'dark', 17, false]);
    await s.stop();
  });

  console.log(`\nwelcome e2e: ${results.length} checks passed`);
} catch (e) {
  code = 1;
  console.error('\nFAILED:', e.message);
  if (s?.problems.length) console.error('page errors:', s.problems);
  await s?.shot('welcome-failure.png').catch(() => {});
} finally {
  await s?.stop().catch(() => {});
  server.close();
  for (const d of temps) fs.rmSync(d, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
}
process.exit(code);
