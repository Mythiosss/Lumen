// End-to-end test: the real app (debug build) against mock OpenAI, Anthropic and Gemini servers,
// driven through WebView2's DevTools protocol. Windows only. See docs/verification.md for how to run it.
// It refuses to run if Lumen data already exists, and deletes its own data and keys when done.
import fs from 'node:fs';
import path from 'node:path';
import assert from 'node:assert';
import { spawn, spawnSync } from 'node:child_process';
import { startMock } from './mock.mjs';

const exe = process.argv[2];
const shots = process.argv[3];
assert(exe && fs.existsSync(exe), 'usage: node e2e/run.mjs <path to debug lumen.exe> [screenshot folder]');
const dir = path.join(process.env.APPDATA, 'app.lumen.desktop');
assert(!fs.existsSync(path.join(dir, 'settings.json')), `refusing to run: ${dir} already has Lumen settings`);
// Lumen's entries in Windows Credential Manager. Entries that exist before the run are never touched.
const lumenCreds = () => spawnSync('cmdkey', ['/list'], { encoding: 'utf8' }).stdout.split('\n').map((l) => l.match(/target=(provider:\S+\.app\.lumen\.desktop)/)?.[1]).filter(Boolean);
const credsBefore = new Set(lumenCreds());

const { server, base, calls } = await startMock();

const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const portOpen = () => fetch('http://127.0.0.1:9223/json/version').then(() => true, () => false);
// Killing lumen.exe alone leaves WebView2 running for a while, and a new launch would reuse it without the debug port.
const stopApp = async (child) => {
  spawnSync('taskkill', ['/PID', String(child.pid), '/T', '/F']);
  for (let t = 0; t < 100 && (await portOpen()); t++) await wait(100);
};
const launch = async () => {
  assert(!(await portOpen()), 'port 9223 is already in use; close other debug sessions first');
  const child = spawn(exe, [], { env: { ...process.env, LUMEN_E2E_CONFIRM: 'yes' }, stdio: 'ignore' });
  let target;
  for (let t = 0; t < 120 && !target; t++) { await wait(500); try { target = (await (await fetch('http://127.0.0.1:9223/json/list')).json()).find((p) => p.type === 'page'); } catch {} }
  assert(target, 'the app did not open a debuggable window (was it built with the e2e TAURI_CONFIG?)');
  return [child, target];
};
const [app, page] = await launch();
const ws = new WebSocket(page.webSocketDebuggerUrl);
let id = 0;
const pending = new Map();
const problems = [];
ws.onmessage = (m) => {
  const d = JSON.parse(m.data);
  if (d.method === 'Runtime.exceptionThrown') problems.push(d.params.exceptionDetails.exception?.description || d.params.exceptionDetails.text);
  if (d.method === 'Runtime.consoleAPICalled' && d.params.type === 'error') problems.push(d.params.args.map((a) => a.value ?? a.description).join(' '));
  pending.get(d.id)?.(d);
};
await new Promise((r) => (ws.onopen = r));
const cdp = (method, params = {}) => new Promise((res) => { pending.set(++id, res); ws.send(JSON.stringify({ id, method, params })); });
await cdp('Runtime.enable');
const js = async (expression) => {
  const r = await cdp('Runtime.evaluate', { expression: `(async () => (${expression}))()`, awaitPromise: true, returnByValue: true });
  if (r.result.exceptionDetails) throw new Error(`${expression}\n  → ${r.result.exceptionDetails.exception?.description ?? r.result.exceptionDetails.exception?.value ?? 'eval failed'}`);
  return r.result.result.value;
};
const shot = async (name) => { if (!shots) return; const r = await cdp('Page.captureScreenshot', { format: 'png' }); fs.writeFileSync(path.join(shots, name), Buffer.from(r.result.data, 'base64')); };
const until = async (expr, ms = 5000) => { for (let t = 0; t < ms; t += 100) { if (await js(expr).catch(() => false)) return; await wait(100); } throw new Error(`timed out waiting for: ${expr}`); };
const type = (text) => js(`(document.getElementById('input').value=${JSON.stringify(text)}, document.getElementById('input').dispatchEvent(new Event('input')), document.getElementById('composer').requestSubmit(), 1)`);
const addProvider = async (preset, name, baseUrl, key, model) => {
  await js(`(document.getElementById('open-settings').click(), 1)`);
  await until(`document.getElementById('settings').open`);
  await js(`(document.getElementById('prov-select').value='n:${preset}', document.getElementById('prov-select').dispatchEvent(new Event('change')), 1)`);
  await until(`!document.getElementById('settings-save').disabled && document.getElementById('prov-name').value === ${JSON.stringify(name)}`);
  await js(`(document.getElementById('base-url').value=${JSON.stringify(baseUrl)}, document.getElementById('api-key').value=${JSON.stringify(key)}, document.getElementById('prov-model').value=${JSON.stringify(model)}, document.getElementById('settings-form').requestSubmit(), 1)`);
  await until(`!document.getElementById('settings').open`);
};
const pickModel = (model) => js(`([...document.querySelectorAll('#model-menu button')].find((b) => b.querySelector('.m-name').textContent === ${JSON.stringify(model)}).click(), 1)`);
const lastReply = () => js(`document.querySelector('.turn.assistant:last-child .md').textContent`);
const secretsVisible = () => js(`['sk-oa-111','sk-an-222','gm-333'].filter((k) => document.documentElement.outerHTML.includes(k) || (typeof S === 'undefined' ? '' : JSON.stringify(S)).includes(k))`);

const results = [];
const step = async (name, fn) => { await fn(); results.push(name); console.log('  ok', name); };
let code = 0;
try {
  await step('app starts with the Geist font and opens provider setup on first run', async () => {
    await until(`document.readyState === 'complete' && !!window.api && !!document.getElementById('settings')`, 20000);
    await until(`document.getElementById('settings').open`);
    assert.strictEqual(await js(`getComputedStyle(document.body).fontFamily.includes('Geist')`), true);
    await js(`(document.getElementById('settings').close(), 1)`);
  });
  await step('sending without a provider opens setup instead of failing', async () => {
    await type('hello');
    await until(`document.getElementById('settings').open`);
    await js(`(document.getElementById('settings').close(), 1)`);
  });
  await step('add an OpenAI-compatible provider; the key goes to the credential store, not the UI', async () => {
    await addProvider('openai', 'OpenAI', `${base}/oa/v1`, 'sk-oa-111', 'gpt-test');
    const b = await js(`window.api.bootstrap()`);
    assert.strictEqual(Object.values(b.credentials)[0].hasKey, true);
    assert(!JSON.stringify(b).includes('sk-oa-111'), 'bootstrap must not contain the key');
    assert.deepStrictEqual(await secretsVisible(), []);
    assert.match(await js(`document.getElementById('key-state').textContent`), /1 connected/);
  });
  await step('stream a reply from the OpenAI mock', async () => {
    await type('Hello there');
    await until(`document.querySelectorAll('.turn').length === 2 && !document.getElementById('send').classList.contains('stop')`);
    assert.match(await lastReply(), /Reply \d+ with code/);
    assert.strictEqual(await js(`document.querySelector('.model-tag').textContent`), 'gpt-test');
    assert.strictEqual(await js(`document.getElementById('title-text').textContent`), 'Hello there');
    const c = calls.findLast((x) => x.path === '/oa/v1/chat/completions');
    assert.strictEqual(c.body.model, 'gpt-test');
    assert.strictEqual(c.body.stream, true);
  });
  await step('retry replaces the last reply', async () => {
    const before = calls.length;
    await js(`(document.querySelector('.turn.assistant:last-child .retry').click(), 1)`);
    await until(`!document.getElementById('send').classList.contains('stop') && document.querySelectorAll('.turn').length === 2`);
    assert(calls.length > before);
    assert.strictEqual((await js(`window.api.bootstrap()`)).conversations[0].messages.length, 2);
  });
  await step('stop mid-stream keeps the saved history unchanged', async () => {
    await type('Stop me');
    await wait(90);
    await js(`(document.getElementById('send').click(), 1)`);
    await until(`!document.getElementById('send').classList.contains('stop')`);
    assert.strictEqual((await js(`window.api.bootstrap()`)).conversations[0].messages.length, 2);
    assert.strictEqual(await js(`document.getElementById('input').value`), 'Stop me');
  });
  await step('remote images in a reply become links and never load', async () => {
    await type('image please');
    await until(`!document.getElementById('send').classList.contains('stop') && document.querySelectorAll('.turn').length === 4`);
    assert.strictEqual(await js(`document.querySelectorAll('.turn.assistant:last-child img').length`), 0);
    assert.strictEqual(await js(`document.querySelector('.turn.assistant:last-child a').getAttribute('href')`), 'https://tracker.example/p.png?leak=1');
  });
  await step('add an Anthropic provider and chat with it in a new chat', async () => {
    await addProvider('anthropic', 'Anthropic', `${base}/an`, 'sk-an-222', 'claude-test');
    await js(`(document.getElementById('new-chat').click(), 1)`);
    await pickModel('claude-test');
    await type('Hi Claude');
    await until(`!document.getElementById('send').classList.contains('stop') && document.querySelectorAll('.turn').length === 2`);
    assert.match(await lastReply(), /Reply \d+ with code/);
    const c = calls.findLast((x) => x.path === '/an/v1/messages');
    assert.strictEqual(c.headers['anthropic-version'], '2026-10-21');
    assert.strictEqual(c.headers['anthropic-beta'], undefined, 'no fallback beta through a custom base URL');
    assert.strictEqual(c.body.temperature, undefined);
  });
  await step('add a Gemini provider and chat with it', async () => {
    await addProvider('gemini', 'Google Gemini', `${base}/gm/v1beta`, 'gm-333', 'gem-test');
    await js(`(document.getElementById('new-chat').click(), 1)`);
    await pickModel('gem-test');
    await type('Hi Gemini');
    await until(`!document.getElementById('send').classList.contains('stop') && document.querySelectorAll('.turn').length === 2`);
    assert.match(await lastReply(), /Reply \d+ with code/);
    const c = calls.findLast((x) => x.path.startsWith('/gm/'));
    assert.strictEqual(c.path, '/gm/v1beta/models/gem-test:streamGenerateContent');
    assert.strictEqual(c.query, '?alt=sse');
    assert.strictEqual(await js(`window.api.bootstrap().then((b) => b.conversations.length)`), 3);
  });
  await step('switching models in an open chat is saved on that chat', async () => {
    await pickModel('gpt-test');
    const c = (await js(`window.api.bootstrap()`)).conversations.find((x) => x.title === 'Hi Gemini');
    assert.strictEqual(c.model, 'gpt-test');
  });
  await step('a saved key is not sent to a changed address', async () => {
    const before = calls.filter((c) => c.path.startsWith('/evil')).length;
    await js(`(document.getElementById('open-settings').click(), 1)`);
    await until(`document.getElementById('settings').open`);
    const openai = await js(`window.api.bootstrap().then((b) => b.settings.providers.find((p) => p.protocol === 'openai').id)`);
    await js(`(document.getElementById('prov-select').value='p:${openai}', document.getElementById('prov-select').dispatchEvent(new Event('change')), 1)`);
    await until(`!document.getElementById('settings-save').disabled && document.getElementById('prov-name').value === 'OpenAI'`);
    await js(`(document.getElementById('base-url').value=${JSON.stringify(base.replace('127.0.0.1', 'localhost') + '/evil/v1')}, document.getElementById('settings-form').requestSubmit(), 1)`);
    await until(`!document.getElementById('settings-error').hidden`);
    assert.match(await js(`document.getElementById('settings-error').textContent`), /Enter the key again/);
    await shot('e2e-settings.png');
    assert.strictEqual(await js(`document.getElementById('settings').open`), true);
    const draft = await js(`window.api.bootstrap().then((b) => ({ ...b.settings.providers.find((p) => p.id === '${openai}'), baseUrl: ${JSON.stringify(base.replace('127.0.0.1', 'localhost') + '/evil/v1')} }))`);
    const steps = await js(`window.api.providerTest(${JSON.stringify(draft)}, {}, 'gpt-test')`);
    assert.strictEqual(steps[0].status, 'fail');
    assert.match(steps[0].detail, /Enter the key again/);
    await assert.rejects(js(`window.__TAURI__.core.invoke('models_fetch', { provider: ${JSON.stringify(draft)}, secret: {} })`), /Enter the key again/);
    assert.strictEqual(calls.filter((c) => c.path.startsWith('/evil')).length, before, 'no request reached the new address');
    await js(`(document.getElementById('settings').close(), 1)`);
  });
  await step('rename and delete a chat', async () => {
    await js(`(document.getElementById('rename-btn').click(), 1)`);
    await js(`(() => { const i = document.getElementById('title-input'); i.value = 'Renamed'; i.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' })); return 1; })()`);
    await wait(300);
    assert((await js(`window.api.bootstrap()`)).conversations.some((c) => c.title === 'Renamed'));
    await js(`(document.getElementById('delete-btn').click(), 1)`);
    await until(`document.getElementById('confirm').open`);
    await js(`(document.getElementById('confirm').close('ok'), 1)`);
    await wait(300);
    assert.strictEqual((await js(`window.api.bootstrap()`)).conversations.length, 2);
  });
  await step('no key value anywhere in the page or UI state', async () => {
    assert.deepStrictEqual(await secretsVisible(), []);
    const log = await js(`window.__TAURI__.core.invoke('netlog_get')`);
    assert(!JSON.stringify(log).match(/sk-oa-111|sk-an-222|gm-333/));
  });
  await shot('e2e-chat.png');
  await step('settings and chats survive a restart', async () => {
    const before = await js(`window.api.bootstrap()`);
    ws.close();
    await stopApp(app);
    const [again, p2] = await launch();
    await wait(1500);
    const ws2 = new WebSocket(p2.webSocketDebuggerUrl);
    await new Promise((r) => (ws2.onopen = r));
    const r = await new Promise((res) => { ws2.onmessage = (m) => res(JSON.parse(m.data)); ws2.send(JSON.stringify({ id: 1, method: 'Runtime.evaluate', params: { expression: `window.api.bootstrap()`, awaitPromise: true, returnByValue: true } })); });
    const after = r.result.result.value;
    assert.strictEqual(after.settings.providers.length, before.settings.providers.length);
    assert.deepStrictEqual(after.conversations.map((c) => c.messages.length), before.conversations.map((c) => c.messages.length));
    assert(Object.values(after.credentials).every((c) => c.hasKey));
    // Clean up through the app itself, which also removes the keys from the credential store.
    const del = await new Promise((res) => { ws2.onmessage = (m) => res(JSON.parse(m.data)); ws2.send(JSON.stringify({ id: 2, method: 'Runtime.evaluate', params: { expression: `window.__TAURI__.core.invoke('data_delete_all')`, awaitPromise: true, returnByValue: true } })); });
    assert.strictEqual(del.result.result.value, true);
    ws2.close();
    await stopApp(again);
  });
  assert.deepStrictEqual(problems, [], 'page errors');
  console.log(`E2E OK (${results.length} checks)`);
} catch (e) {
  console.error('FAIL', e.message);
  if (problems.length) console.error('page errors:', problems);
  console.error('mock calls:', calls.map((c) => c.path).join(', '));
  console.error('passed before the failure:', results.join(' | '));
  code = 1;
  try { await js(`window.__TAURI__.core.invoke('data_delete_all')`); } catch {}
}
try { ws.close(); } catch {}
await stopApp(app);
server.close();
fs.rmSync(dir, { recursive: true, force: true });
const left = lumenCreds().filter((t) => !credsBefore.has(t));
if (left.length) {
  console.error('FAIL the app left credential store entries behind (removed now):', left);
  for (const t of left) spawnSync('cmdkey', [`/delete:${t}`]);
  code = 1;
}
console.log(code ? 'E2E FAILED' : 'E2E PASSED');
process.exit(code);
