// End-to-end test: the real app (debug build) against mock OpenAI, Anthropic, Gemini and custom servers,
// driven through WebView2's DevTools protocol with real key presses where keyboard behavior matters.
// Windows only. See docs/development/verification.md for how to build and run it.
// It refuses to run if Lumen data already exists, and deletes its own data and keys when done.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import assert from 'node:assert';
import { spawn, spawnSync } from 'node:child_process';
import { startMock } from './mock.mjs';

const exe = process.argv[2];
const shots = process.argv[3];
assert(exe && fs.existsSync(exe), 'usage: node e2e/run.mjs <path to debug lumen.exe> [screenshot folder]');
// A temp data folder (debug builds read LUMEN_E2E_DATA_DIR), so a real Lumen install is never touched.
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'lumen-e2e-data-'));
// Its own WebView2 profile too: a Lumen the person has open would otherwise absorb this window and its debug port.
const web = fs.mkdtempSync(path.join(os.tmpdir(), 'lumen-e2e-webview-'));
assert(!fs.existsSync(path.join(dir, 'settings.json')), `refusing to run: ${dir} already has Lumen settings`);
// Lumen's entries in Windows Credential Manager. Entries that exist before the run are never touched.
const lumenCreds = () => spawnSync('cmdkey', ['/list'], { encoding: 'utf8' }).stdout.split('\n').map((l) => l.match(/target=(provider:\S+\.app\.lumen\.desktop)/)?.[1]).filter(Boolean);
const credsBefore = new Set(lumenCreds());
const KEYS = ['sk-oa-111', 'sk-an-222', 'gm-333', 'cu-444', 'org-555', 'sk-oa-999', 'gm-999', 'sk-oa-bad', 'ms-111', 'ms-222', 'xa-111'];
const settingsFile = () => fs.readFileSync(path.join(dir, 'settings.json'), 'utf8');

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
  const child = spawn(exe, [], { env: { ...process.env, LUMEN_E2E_CONFIRM: 'yes', LUMEN_E2E_DATA_DIR: dir, WEBVIEW2_USER_DATA_FOLDER: web }, stdio: 'ignore' });
  let target;
  for (let t = 0; t < 120 && !target; t++) { await wait(500); try { target = (await (await fetch('http://127.0.0.1:9223/json/list')).json()).find((p) => p.type === 'page'); } catch {} }
  assert(target, 'the app did not open a debuggable window (was it built with the e2e TAURI_CONFIG?)');
  return [child, target];
};

let app, ws, id = 0;
const pending = new Map();
const problems = [];
async function connect(target) {
  ws = new WebSocket(target.webSocketDebuggerUrl);
  ws.onmessage = (m) => {
    const d = JSON.parse(m.data);
    if (d.method === 'Runtime.exceptionThrown') problems.push(d.params.exceptionDetails.exception?.description || d.params.exceptionDetails.text);
    if (d.method === 'Runtime.consoleAPICalled' && d.params.type === 'error') problems.push(d.params.args.map((a) => a.value ?? a.description).join(' '));
    pending.get(d.id)?.(d);
  };
  await new Promise((r) => (ws.onopen = r));
  await cdp('Runtime.enable');
}
const cdp = (method, params = {}) => new Promise((res) => { pending.set(++id, res); ws.send(JSON.stringify({ id, method, params })); });
const js = async (expression) => {
  const r = await cdp('Runtime.evaluate', { expression: `(async () => (${expression}))()`, awaitPromise: true, returnByValue: true });
  if (r.result.exceptionDetails) throw new Error(`${expression}\n  → ${r.result.exceptionDetails.exception?.description ?? r.result.exceptionDetails.exception?.value ?? 'eval failed'}`);
  return r.result.result.value;
};
const shot = async (name) => { if (!shots) return; const r = await cdp('Page.captureScreenshot', { format: 'png' }); fs.writeFileSync(path.join(shots, name), Buffer.from(r.result.data, 'base64')); };
const until = async (expr, ms = 5000) => { for (let t = 0; t < ms; t += 100) { if (await js(expr).catch(() => false)) return; await wait(100); } throw new Error(`timed out waiting for: ${expr}`); };

// Real key presses through the browser's input pipeline (not synthetic DOM events).
const VK = { Enter: 13, Escape: 27, ArrowDown: 40, ArrowUp: 38, Tab: 9 };
async function press(key, { ctrl = false, shift = false, alt = false } = {}) {
  const single = key.length === 1;
  const code = single ? (/[a-z]/i.test(key) ? `Key${key.toUpperCase()}` : /\d/.test(key) ? `Digit${key}` : key) : key;
  const base = { key: single && shift ? key.toUpperCase() : key, code, windowsVirtualKeyCode: single ? key.toUpperCase().charCodeAt(0) : VK[key], modifiers: (alt ? 1 : 0) | (ctrl ? 2 : 0) | (shift ? 8 : 0) };
  const text = single && !ctrl && !alt ? base.key : key === 'Enter' && !ctrl ? '\r' : undefined;
  await cdp('Input.dispatchKeyEvent', { type: text ? 'keyDown' : 'rawKeyDown', ...base, ...(text ? { text } : {}) });
  await cdp('Input.dispatchKeyEvent', { type: 'keyUp', ...base });
  await wait(60);
}

const DLG = `document.querySelector('dialog.settings')`;
const typeChat = (text) => js(`(document.getElementById('input').value=${JSON.stringify(text)}, document.getElementById('input').dispatchEvent(new Event('input')), document.getElementById('composer').requestSubmit(), 1)`);
const replyDone = (n) => until(`!document.getElementById('send').classList.contains('stop') && document.querySelectorAll('.turn').length === ${n}`, 8000);
const lastReply = () => js(`document.querySelector('.turn.assistant:last-child .md').textContent`);
// The model picker, used as a person would: open it from the composer, find the service heading, the account
// heading (shown when a service has several accounts) and the model, and click that row.
const openPicker = async () => {
  if (!(await js(`document.getElementById('model-menu').matches(':popover-open')`))) await js(`(document.getElementById('model-btn').click(), 1)`);
  await until(`document.getElementById('model-menu').matches(':popover-open') && !!document.querySelector('#mp-list')`);
};
const pickerRows = `(() => { let service = '', account = ''; const out = [];
  for (const el of document.querySelectorAll('#mp-list > *')) {
    if (el.classList.contains('mp-h')) { service = el.textContent; account = ''; }
    else if (el.classList.contains('mp-acct')) account = el.textContent;
    else if (el.classList.contains('mp-row')) out.push({ el, service, account, name: el.querySelector('.m-name').textContent });
  } return out; })()`;
const choose = async (model, service, account) => {
  await openPicker();
  const ok = await js(`(() => { const r = ${pickerRows}.find((r) => r.name === ${JSON.stringify(model)} && r.service !== 'Recent' && r.service !== 'This chat' && (${JSON.stringify(service ?? null)} === null || r.service === ${JSON.stringify(service ?? null)}) && (${JSON.stringify(account ?? null)} === null || r.account === ${JSON.stringify(account ?? null)})); if (!r) return false; r.el.click(); return true; })()`);
  assert(ok, `no picker row for ${model} / ${service} / ${account}`);
  await until(`!document.getElementById('model-menu').matches(':popover-open')`);
};
const pickModel = (model) => choose(model);
const bootstrap = () => js(`window.api.bootstrap()`);

// Settings helpers. Fields are found by their visible label, buttons by their text.
const openSettings = async (section) => {
  await js(`(window.lumenSettings.open(${JSON.stringify(section)}), 1)`);
  await until(`${DLG}.open && !!document.querySelector('.s-body') && !document.querySelector('.s-state')`);
};
const closeSettings = () => js(`(${DLG}.close(), 1)`);
const clickText = (text, scope = 'dialog.settings') => js(`(() => { const b = [...document.querySelectorAll('${scope} button')].find((b) => b.textContent.trim() === ${JSON.stringify(text)} && !b.disabled); if (!b) throw new Error('no enabled button: ' + ${JSON.stringify(text)}); b.click(); return 1; })()`);
const field = (label) => `[...document.querySelectorAll('dialog.settings label.field')].find((l) => l.firstChild.textContent.trim() === ${JSON.stringify(label)}).querySelector('input, select, textarea')`;
const fill = (label, value) => js(`(() => { const el = ${field(label)}; el.value = ${JSON.stringify(value)}; el.dispatchEvent(new Event('input', { bubbles: true })); el.dispatchEvent(new Event('change', { bubbles: true })); return 1; })()`);
const setById = (elId, value) => js(`(() => { const el = document.getElementById(${JSON.stringify(elId)}); if (el.type === 'checkbox') el.checked = ${JSON.stringify(value)}; else el.value = ${JSON.stringify(value)}; el.dispatchEvent(new Event('input', { bubbles: true })); el.dispatchEvent(new Event('change', { bubbles: true })); return 1; })()`);
const saved = () => until(`document.querySelector('.s-status').textContent === 'Saved'`);
const alertText = () => js(`[...document.querySelectorAll('dialog.settings [role=alert]')].map((a) => a.textContent.trim()).join(' | ')`);

async function addProvider(preset, name, baseUrl, key, model, advanced) {
  await js(`(document.getElementById('open-settings').click(), 1)`);
  await until(`${DLG}.open && !!document.querySelector('[data-section=providers]')`);
  await js(`(document.querySelector('[data-section=providers]').click(), 1)`);
  await until(`document.querySelector('.s-head h3').textContent === 'Connections' && !document.querySelector('.s-state')`);
  await clickText('Add service');
  const label = await js(`window.api.bootstrap().then((b) => b.presets.find((p) => p.id === '${preset}').name)`);
  await until(`[...document.querySelectorAll('.s-grid b')].some((b) => b.textContent === ${JSON.stringify(label)})`);
  await js(`([...document.querySelectorAll('.s-grid button')].find((b) => b.querySelector('b').textContent === ${JSON.stringify(label)}).click(), 1)`);
  await until(`!!document.querySelector('dialog.settings form[aria-label="New provider"]')`);
  if (preset === 'custom') await fill('Service name', name);
  await fill('Base URL', baseUrl);
  await fill('API key', key);
  await fill('Default model', model);
  if (advanced) await advanced();
  await clickText('Save');
  await until(`!!document.querySelector('.s-list')`, 8000);
  await closeSettings();
}

/** Relative luminance difference, enough to tell readable text from text drawn on its own color. */
const contrastOk = `(() => {
  const lum = (c) => { const [r, g, b] = c.match(/\\d+(\\.\\d+)?/g).slice(0, 3).map(Number).map((v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
  const bad = [];
  for (const o of document.querySelectorAll('dialog.settings option')) {
    const s = getComputedStyle(o), bg = s.backgroundColor;
    if (bg === 'rgba(0, 0, 0, 0)' || bg === 'transparent') { bad.push(o.textContent + ': no background'); continue; }
    const [a, b] = [lum(s.color), lum(bg)].sort((x, y) => y - x);
    if ((a + 0.05) / (b + 0.05) < 4.5) bad.push(o.textContent + ': ' + s.color + ' on ' + bg);
  }
  return bad;
})()`;
const secretsVisible = () => js(`(() => { const html = document.documentElement.outerHTML + [...document.querySelectorAll('input, textarea')].map((i) => i.value).join(' '); return ${JSON.stringify(KEYS)}.filter((k) => html.includes(k)); })()`);

const results = [];
const step = async (name, fn) => { await fn(); results.push(name); console.log('  ok', name); };
let code = 0;
try {
  [app] = await launch().then(async ([child, target]) => { await connect(target); return [child]; });

  await step('first run: Geist font, the welcome shows, and "Set up later" is remembered without opening Settings', async () => {
    await until(`document.readyState === 'complete' && !!window.lumenSettings && !!document.querySelector('dialog.welcome')?.open`, 20000);
    assert.strictEqual(await js(`getComputedStyle(document.body).fontFamily.includes('Geist')`), true);
    assert.strictEqual(await js(`document.getElementById('w-title').textContent`), 'Welcome to Lumen');
    await shot('e2e-welcome.png');
    await clickText('Set up later', 'dialog.welcome');
    await until(`!document.querySelector('dialog.welcome').open`);
    await until(`window.api.bootstrap().then((b) => b.settings.general.onboarding === 'skipped')`);
    assert.strictEqual(await js(`${DLG}?.open ?? false`), false, 'skipping does not push the person into Settings');
    await openSettings('providers');
    await until(`document.querySelector('.s-body')?.textContent.includes('No connections yet')`, 5000);
    await shot('e2e-settings-empty.png');
  });

  await step('the bottom-left button is Settings: keyboard opens it on General; it stays reachable when the sidebar is collapsed', async () => {
    await closeSettings();
    const btn = `document.getElementById('open-settings')`;
    assert.strictEqual(await js(`${btn}.querySelector('.txt').textContent`), 'Settings');
    assert.strictEqual(await js(`${btn}.querySelector('use').getAttribute('href')`), '#i-settings');
    assert(!/credential|providers/i.test(await js(`${btn}.querySelector('.txt').textContent`)));
    assert.strictEqual(await js(`document.getElementById('key-state').textContent`), 'Add a connection');
    await js(`(${btn}.focus(), 1)`);
    await press('Enter');
    await until(`${DLG}.open && document.querySelector('.s-head h3').textContent === 'General'`);
    assert.strictEqual(await js(`document.activeElement.dataset.section`), 'general');
    await closeSettings();
    await js(`(document.getElementById('toggle-side').click(), 1)`);
    await until(`document.body.classList.contains('side-collapsed')`);
    await wait(300);
    const r = await js(`(() => { const r = ${btn}.getBoundingClientRect(); return [r.width, r.height, r.bottom, innerHeight]; })()`);
    assert(r[0] > 0 && r[1] > 0 && r[2] <= r[3], `collapsed Settings button must be visible: ${r}`);
    await shot('e2e-sidebar-collapsed.png');
    await js(`(${btn}.click(), 1)`);
    await until(`${DLG}.open && document.querySelector('.s-head h3').textContent === 'General'`);
    await closeSettings();
    await js(`(document.getElementById('toggle-side').click(), 1)`);
    await until(`!document.body.classList.contains('side-collapsed')`);
    await openSettings('general');
  });

  await step('Settings fits an 800 px window and every section opens without errors', async () => {
    const r = await js(`(() => { const r = ${DLG}.getBoundingClientRect(); return [r.top, r.bottom, innerHeight]; })()`);
    assert(r[0] >= 0 && r[1] <= r[2], `dialog ${r} must fit the window`);
    const names = await js(`[...document.querySelectorAll('.s-nav button')].map((b) => b.dataset.section)`);
    assert.strictEqual(names.length, 13);
    for (const s of names) {
      await js(`(document.querySelector('[data-section=${s}]').click(), 1)`);
      await until(`document.querySelector('[data-section=${s}]').getAttribute('aria-current') === 'page' && !document.querySelector('.s-state')`);
      assert.strictEqual(await alertText(), '', `section ${s} shows an error`);
    }
  });

  await step('keyboard: arrow keys move between sections and Esc closes Settings', async () => {
    await js(`(document.querySelector('[data-section=general]').click(), document.querySelector('[data-section=general]').focus(), 1)`);
    await press('ArrowDown');
    await press('ArrowDown');
    assert.strictEqual(await js(`document.activeElement.dataset.section`), 'shortcuts');
    assert.strictEqual(await js(`document.querySelector('.s-head h3').textContent`), 'Shortcuts');
    await press('ArrowUp');
    assert.strictEqual(await js(`document.activeElement.dataset.section`), 'appearance');
    await press('Escape');
    await until(`!${DLG}.open`);
  });

  await step('sending without a provider opens Settings on Providers', async () => {
    await typeChat('hello');
    await until(`${DLG}.open && document.querySelector('.s-head h3').textContent === 'Connections'`);
    await closeSettings();
  });

  await step('add an OpenAI provider in the editor; the key goes to the credential store only', async () => {
    await addProvider('openai', 'OpenAI', `${base}/oa/v1`, 'sk-oa-111', 'gpt-test');
    const b = await bootstrap();
    assert.strictEqual(Object.values(b.credentials)[0].hasKey, true);
    assert(!JSON.stringify(b).includes('sk-oa-111'), 'bootstrap must not contain the key');
    assert(!settingsFile().includes('sk-oa-111'), 'settings.json must not contain the key');
    assert.deepStrictEqual(await secretsVisible(), []);
    assert.strictEqual(await js(`document.getElementById('key-state').textContent`), '', 'the add-a-provider note goes away');
  });

  await step('editing: the provider list shows status, and Test connection reports each step', async () => {
    await openSettings('providers');
    assert.match(await js(`document.querySelector('.s-list').textContent`), /OpenAI.*Ready/s);
    await js(`(document.querySelector('.s-list button').click(), 1)`);
    await until(`!!document.querySelector('form[aria-label="Edit provider"]')`);
    assert.match(await js(`document.querySelector('form[aria-label="Edit provider"]').textContent`), /A key is saved/);
    await clickText('Test connection');
    await until(`document.querySelectorAll('.s-steps li').length > 0 && !document.querySelector('[aria-label="Connection test"]').getAttribute('aria-busy')?.includes('true')`, 10000);
    const steps = await js(`[...document.querySelectorAll('.s-steps li')].map((l) => l.className)`);
    assert(steps.length >= 3 && !steps.includes('fail'), `steps: ${steps}`);
    await clickText('Cancel');
    await closeSettings();
  });

  await step('models: discovery lists new models and adds the chosen one; default model is selectable', async () => {
    await openSettings('models');
    await clickText('Find available models');
    await until(`!!document.querySelector('input[type=checkbox][value="gpt-extra"]')`, 8000);
    await js(`(document.querySelector('input[type=checkbox][value="gpt-extra"]').click(), 1)`);
    await clickText('Add 1 selected');
    await until(`window.api.bootstrap().then((b) => b.settings.providers[0].models.some((m) => m.id === 'gpt-extra'))`);
    const p = (await bootstrap()).settings.providers[0];
    await setById('m-default', `${p.id}|gpt-test`);
    await saved();
    assert.deepStrictEqual((await bootstrap()).settings.defaultModel, { provider: p.id, model: 'gpt-test' });
    await closeSettings();
  });

  await step('stream a reply from the OpenAI mock', async () => {
    await typeChat('Hello there');
    await replyDone(2);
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
    await replyDone(2);
    assert(calls.length > before);
    assert.strictEqual((await bootstrap()).conversations[0].messages.length, 2);
  });

  await step('stop mid-stream keeps the saved history unchanged', async () => {
    await typeChat('Stop me');
    await wait(90);
    await js(`(document.getElementById('send').click(), 1)`);
    await until(`!document.getElementById('send').classList.contains('stop')`);
    assert.strictEqual((await bootstrap()).conversations[0].messages.length, 2);
    assert.strictEqual(await js(`document.getElementById('input').value`), 'Stop me');
  });

  await step('remote images in a reply become links and never load', async () => {
    await typeChat('image please');
    await replyDone(4);
    assert.strictEqual(await js(`document.querySelectorAll('.turn.assistant:last-child img').length`), 0);
    assert.strictEqual(await js(`document.querySelector('.turn.assistant:last-child a').getAttribute('href')`), 'https://tracker.example/p.png?leak=1');
  });

  await step('add an Anthropic provider and chat with it in a new chat', async () => {
    await addProvider('anthropic', 'Anthropic', `${base}/an`, 'sk-an-222', 'claude-test');
    await js(`(document.getElementById('new-chat').click(), 1)`);
    await pickModel('claude-test');
    await typeChat('Hi Claude');
    await replyDone(2);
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
    await typeChat('Hi Gemini');
    await replyDone(2);
    assert.match(await lastReply(), /Reply \d+ with code/);
    const c = calls.findLast((x) => x.path.startsWith('/gm/'));
    assert.strictEqual(c.path, '/gm/v1beta/models/gem-test:streamGenerateContent');
    assert.strictEqual(c.query, '?alt=sse');
    assert.strictEqual((await bootstrap()).conversations.length, 3);
  });

  await step('custom endpoint: own chat path, header auth without prefix, a secret header and a query parameter', async () => {
    await addProvider('custom', 'My server', '', 'cu-444', 'cu-model', async () => {
      await js(`(document.querySelector('details.s-more').open = true, 1)`);
      await fill('Endpoint URL', `${base}/cu/chat`);
      await fill('Authentication', 'header');
      await until(`!!${field('Header name').replace('.querySelector', '?.querySelector')}`);
      await fill('Header name', 'x-custom-key');
      await clickText('Add header');
      await js(`(() => { const [n, v] = document.querySelectorAll('.s-pairs')[0].querySelectorAll('input'); n.value = 'X-Org'; n.dispatchEvent(new Event('input', { bubbles: true })); return 1; })()`);
      await js(`(() => { const v = document.querySelectorAll('.s-pairs')[0].querySelectorAll('input')[1]; v.value = 'org-555'; v.dispatchEvent(new Event('input', { bubbles: true })); return 1; })()`);
      await clickText('Add parameter');
      await js(`(() => { const [n, v] = document.querySelectorAll('.s-pairs')[1].querySelectorAll('input'); n.value = 'tenant'; n.dispatchEvent(new Event('input', { bubbles: true })); v.value = 't1'; v.dispatchEvent(new Event('input', { bubbles: true })); return 1; })()`);
    });
    await js(`(document.getElementById('new-chat').click(), 1)`);
    await pickModel('cu-model');
    await typeChat('Hi server');
    await replyDone(2);
    assert.match(await lastReply(), /Reply \d+ with code/);
    const c = calls.findLast((x) => x.path.startsWith('/cu/'));
    assert.strictEqual(c.path, '/cu/chat');
    assert.strictEqual(c.headers.authorization, undefined);
    const b = await bootstrap();
    const p = b.settings.providers.find((x) => x.name === 'My server');
    assert.deepStrictEqual(b.credentials[p.id], { hasKey: true, headers: ['X-Org'], needsReentry: false });
    assert(!settingsFile().match(/cu-444|org-555/), 'secret header and key stay out of settings.json');
  });

  await step('a provider setting Rust rejects is explained in the editor and nothing is saved', async () => {
    await openSettings('providers');
    await js(`([...document.querySelectorAll('.s-list > li > button:not(.s-link)')].find((b) => b.textContent.includes('My server')).click(), 1)`);
    await until(`!!document.querySelector('form[aria-label="Edit provider"]')`);
    await js(`(document.querySelector('details.s-more').open = true, 1)`);
    await clickText('Add parameter');
    await js(`(() => { const [n, v] = [...document.querySelectorAll('.s-pairs')[1].querySelectorAll('div')].at(-1).querySelectorAll('input'); n.value = 'api_key'; n.dispatchEvent(new Event('input', { bubbles: true })); v.value = 'oops'; v.dispatchEvent(new Event('input', { bubbles: true })); return 1; })()`);
    await clickText('Save');
    await until(`!!document.querySelector('form[aria-label="Edit provider"] .error')`);
    assert.match(await alertText(), /looks like a credential/);
    assert(!settingsFile().includes('oops'));
    await clickText('Cancel');
    await closeSettings();
  });

  await step('switching models in an open chat is saved on that chat', async () => {
    await js(`([...document.querySelectorAll('#chats .open')].find((b) => b.textContent === 'Hi Gemini').click(), 1)`);
    await pickModel('gpt-test');
    await until(`window.api.bootstrap().then((b) => b.conversations.find((x) => x.title === 'Hi Gemini').model === 'gpt-test')`);
    const c = (await bootstrap()).conversations.find((x) => x.title === 'Hi Gemini');
    assert.strictEqual(c.model, 'gpt-test');
  });

  await step('a saved key is not sent to a changed address', async () => {
    const before = calls.filter((c) => c.path.startsWith('/evil')).length;
    const evil = base.replace('127.0.0.1', 'localhost') + '/evil/v1';
    await openSettings('providers');
    await js(`([...document.querySelectorAll('.s-list > li > button:not(.s-link)')].find((b) => b.querySelector('b').textContent === 'OpenAI').click(), 1)`);
    await until(`!!document.querySelector('form[aria-label="Edit provider"]')`);
    await fill('Base URL', evil);
    await clickText('Save');
    await until(`!!document.querySelector('form[aria-label="Edit provider"] .error')`);
    assert.match(await alertText(), /Enter the key again/);
    await clickText('Test connection');
    await until(`document.querySelectorAll('.s-steps li').length > 0`);
    assert.match(await js(`document.querySelector('.s-steps li').textContent`), /Enter the key again/);
    const draft = await js(`window.api.bootstrap().then((b) => ({ ...b.settings.providers.find((p) => p.name === 'OpenAI'), baseUrl: ${JSON.stringify(evil)} }))`);
    await assert.rejects(js(`window.__TAURI__.core.invoke('models_fetch', { provider: ${JSON.stringify(draft)}, secret: {} })`), /Enter the key again/);
    assert.strictEqual(calls.filter((c) => c.path.startsWith('/evil')).length, before, 'no request reached the new address');
    await shot('e2e-settings-provider.png');
    await clickText('Cancel');
    await closeSettings();
  });

  await step('validation: an out-of-range value is rejected by Rust, explained, and not saved', async () => {
    await openSettings('behavior');
    await setById('b-temp', '5');
    await until(`!!document.querySelector('dialog.settings [role=alert]')`);
    assert.match(await alertText(), /Temperature must be between 0 and 2/);
    await until(`document.getElementById('b-temp').value === ''`);
    assert(!JSON.parse(settingsFile()).behavior.params.temperature);
    await setById('b-temp', '0.4');
    await saved();
    assert.strictEqual(JSON.parse(settingsFile()).behavior.params.temperature, 0.4);
  });

  await step('instructions are saved and sent to the model', async () => {
    await openSettings('prompts');
    await setById('p-system', 'Always answer like a pirate.');
    await saved();
    await closeSettings();
    await typeChat('Ahoy');
    await replyDone(4);
    const c = calls.findLast((x) => x.path === '/oa/v1/chat/completions');
    assert.match(JSON.stringify(c.body.messages[0]), /Always answer like a pirate/);
    assert.strictEqual(c.body.temperature, 0.4);
  });

  await step('settings confirmation dialog: Cancel is focused, Enter and Escape cancel, Tab reaches the action', async () => {
    await openSettings('prompts');
    const roles = async () => (await bootstrap()).settings.prompts.presets.length;
    const n = await roles();
    const modal = `document.querySelector('dialog.lumen-confirm')`;
    const ask = async () => {
      await js(`(() => { const d = [...document.querySelectorAll('dialog.settings .s-more')].at(-1); d.open = true; d.querySelector('.s-actions button').click(); return 1; })()`);
      await until(`!!${modal}?.open`);
    };
    const focused = () => js(`document.activeElement.textContent.trim()`);
    await ask();
    assert.strictEqual(await focused(), 'Cancel');
    assert.strictEqual(await js(`${modal}.getAttribute('role')`), 'alertdialog');
    await shot('e2e-confirm-inapp.png');
    await press('Enter');
    await until(`!${modal}`);
    assert.strictEqual(await roles(), n, 'Enter cancelled');
    await ask();
    await press('Escape');
    await until(`!${modal}`);
    assert.strictEqual(await js(`${DLG}.open`), true, 'Escape closed only the confirmation');
    assert.strictEqual(await roles(), n, 'Escape cancelled');
    await ask();
    await press('Tab');
    assert.strictEqual(await focused(), 'Delete role');
    await press('Tab');
    assert.strictEqual(await focused(), 'Cancel', 'Tab stays inside the dialog');
    await press('Tab', { shift: true });
    await press('Enter');
    await until(`!${modal}`);
    assert.strictEqual(await roles(), n - 1, 'only the deliberate choice deleted the role');
    await closeSettings();
  });

  await step('shortcuts: record with real keys, reject conflicts and bare letters, then use it', async () => {
    await openSettings('shortcuts');
    const rec = `document.querySelector('[aria-labelledby="k-newChat k-newChat-v"]')`;
    await js(`(${rec}.click(), ${rec}.focus(), 1)`);
    await press('y', { ctrl: true, shift: true });
    await saved();
    assert.strictEqual((await bootstrap()).settings.shortcuts.newChat, 'Mod+Shift+Y');
    await js(`(${rec}.click(), ${rec}.focus(), 1)`);
    await press('k', { ctrl: true });
    await until(`!!document.querySelector('dialog.settings [role=alert]')`);
    assert.match(await alertText(), /used by both “New chat” and “Search chats”/);
    await js(`(${rec}.click(), ${rec}.focus(), 1)`);
    await press('j');
    await until(`/get in the way of typing/.test(document.querySelector('dialog.settings [role=alert]')?.textContent || '')`);
    assert.strictEqual((await bootstrap()).settings.shortcuts.newChat, 'Mod+Shift+Y');
    await closeSettings();
    assert.strictEqual(await js(`document.getElementById('main').classList.contains('empty')`), false);
    await js(`(document.getElementById('input').focus(), 1)`);
    await press('y', { ctrl: true, shift: true });
    await until(`document.getElementById('main').classList.contains('empty')`);
  });

  await step('Enter sends can be turned off: Enter adds a line, Ctrl+Enter sends', async () => {
    await openSettings('general');
    await setById('g-enter', false);
    await saved();
    await closeSettings();
    await js(`(document.getElementById('input').focus(), document.getElementById('input').value = 'Line one', document.getElementById('input').dispatchEvent(new Event('input')), 1)`);
    const sent = calls.length;
    await press('Enter');
    await wait(300);
    assert.strictEqual(calls.length, sent, 'Enter must not send');
    assert.match(await js(`document.getElementById('input').value`), /Line one\n/);
    await press('Enter', { ctrl: true });
    await replyDone(2);
    assert(calls.length > sent);
  });

  await step('appearance applies at once: theme, reply text size and zoom', async () => {
    await openSettings('appearance');
    await setById('a-theme', 'light');
    await saved();
    assert.strictEqual(await js(`document.documentElement.dataset.theme`), 'light');
    assert.strictEqual(await js(`getComputedStyle(document.body).backgroundColor`), 'rgb(255, 255, 255)');
    await setById('a-theme', 'dark');
    await saved();
    assert.strictEqual(await js(`getComputedStyle(document.body).backgroundColor`), 'rgb(10, 10, 10)');
    await setById('a-size', '18');
    await saved();
    assert.strictEqual(await js(`getComputedStyle(document.querySelector('.md')).fontSize`), '18px');
    await setById('a-zoom', '110');
    await saved();
    assert.strictEqual(await js(`document.documentElement.style.zoom`), '1.1');
    await setById('a-zoom', '100');
    await saved();
  });

  await step('dropdown options are readable in both themes (regression: blank dropdown)', async () => {
    for (const theme of ['light', 'dark']) {
      await setById('a-theme', theme);
      await saved();
      for (const s of ['appearance', 'general', 'behavior', 'models', 'data']) {
        await js(`(document.querySelector('[data-section=${s}]').click(), 1)`);
        await until(`!document.querySelector('.s-state')`);
        assert.deepStrictEqual(await js(contrastOk), [], `${theme} / ${s}`);
      }
      await js(`(document.querySelector('[data-section=appearance]').click(), 1)`);
      await until(`!!document.getElementById('a-theme')`);
    }
    await shot('e2e-settings-dark.png');
  });

  await step('loading and error states: a failed load is shown with Try again, and recovers', async () => {
    await closeSettings();
    // Fake a failing bootstrap and a slow data_info for the Settings UI (its api.ts looks up window.__TAURI__ per call).
    await js(`(() => { const real = window.__realTauri = window.__TAURI__; const invoke = (cmd, args) => cmd === 'bootstrap' ? Promise.reject('Simulated failure') : cmd === 'data_info' ? new Promise((r) => setTimeout(() => r(real.core.invoke(cmd, args)), 800)) : real.core.invoke(cmd, args); window.__TAURI__ = { ...real, core: { ...real.core, invoke } }; return 1; })()`);
    await js(`(window.lumenSettings.open('data'), 1)`);
    await until(`/could not be loaded: Simulated failure/.test(document.querySelector('.s-load-error')?.textContent || '')`);
    assert.strictEqual(await js(`document.querySelector('.s-body').textContent.includes('Reading storage')`), true);
    await until(`!!document.querySelector('.s-kv')`);
    await js(`(window.__TAURI__ = window.__realTauri, 1)`);
    await clickText('Try again');
    await until(`!document.querySelector('.s-load-error')`);
  });

  await step('privacy: the network log shows requests without keys', async () => {
    await openSettings('privacy');
    await setById('v-log', true);
    await saved();
    await closeSettings();
    await typeChat('Logged request');
    await replyDone(4);
    await openSettings('privacy');
    await until(`document.querySelectorAll('.s-table tbody tr').length > 0`);
    const text = await js(`document.querySelector('.s-table').textContent`);
    assert.match(text, /POST/);
    assert(!KEYS.some((k) => text.includes(k)));
    await closeSettings();
  });

  await step('deleting a provider: its chats explain the model is gone (regression: raw model ID)', async () => {
    const before = calls.length;
    await openSettings('providers');
    await js(`([...document.querySelectorAll('.s-list > li > button:not(.s-link)')].find((b) => b.querySelector('b').textContent === 'Anthropic').click(), 1)`);
    await until(`!!document.querySelector('form[aria-label="Edit provider"]')`);
    await clickText('Delete');
    await until(`!!document.querySelector('.s-list')`);
    await closeSettings();
    await js(`([...document.querySelectorAll('#chats .open')].find((b) => b.textContent === 'Hi Claude').click(), 1)`);
    await until(`document.getElementById('title-text').textContent === 'Hi Claude'`);
    assert.strictEqual(await js(`document.getElementById('model-name').textContent`), 'Choose a model');
    assert.strictEqual(await js(`document.querySelector('.turn.assistant .model-tag').textContent`), 'claude-test · provider removed');
    assert.match(await js(`document.getElementById('error').textContent`), /claude-test, can't be used: provider removed/);
    await typeChat('Still there?');
    await wait(300);
    assert.strictEqual(calls.length, before, 'no request for a removed provider');
    assert.match(await js(`document.getElementById('error').textContent`), /Choose another model/);
    await js(`(document.getElementById('input').value = '', 1)`);
  });

  await step('rename and delete a chat', async () => {
    await js(`(document.getElementById('rename-btn').click(), 1)`);
    await js(`(() => { const i = document.getElementById('title-input'); i.value = 'Renamed'; i.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' })); return 1; })()`);
    await wait(300);
    const n = (await bootstrap()).conversations.length;
    assert((await bootstrap()).conversations.some((c) => c.title === 'Renamed'));
    // Rust confirms in the isolated window (answered "yes" here by the debug-only e2e switch; e2e/dialog.mjs
    // drives the real window). The chat page has no confirmation of its own to click.
    assert.strictEqual(await js(`document.getElementById('confirm')`), null);
    await js(`(document.getElementById('delete-btn').click(), 1)`);
    await wait(300);
    assert.strictEqual((await bootstrap()).conversations.length, n - 1);
  });

  // Second accounts on their own mock paths with their own keys (/oa2/ wants sk-oa-999, /gm2/ wants gm-999),
  // so a key sent to the wrong account's address fails the reply.
  const addAccount = async (service, label, baseUrl, key, model) => {
    await openSettings('providers');
    // A service with several accounts is folded; open it to reach its "Add account" link.
    await js(`(() => { const b = [...document.querySelectorAll('.s-list > li > button:not(.s-link)')].find((b) => b.querySelector('b').textContent === ${JSON.stringify(service)}); if (b?.getAttribute('aria-expanded') === 'false') b.click(); return 1; })()`);
    await clickText(`Add ${service} account`);
    await until(`!!document.querySelector('dialog.settings form[aria-label="New provider"]')`);
    await fill('Account name', label);
    await fill('Base URL', baseUrl);
    await fill('API key', key);
    await fill('Default model', model);
    await clickText('Save');
    await until(`!!document.querySelector('.s-list')`, 8000);
    await closeSettings();
  };
  const chatWith = async (service, account, model, text) => {
    await js(`(document.getElementById('new-chat').click(), 1)`);
    await wait(200);
    const before = calls.length;
    await choose(model, service, account);
    await wait(300);
    assert.strictEqual(calls.length, before, 'choosing a model never sends the draft (regression)');
    const n = calls.length;
    await typeChat(text);
    await replyDone(2);
    return calls.slice(n);
  };
  const expand = async (service) => {
    await js(`(() => { const b = [...document.querySelectorAll('.s-list > li > button:not(.s-link)')].find((b) => b.querySelector('b').textContent === ${JSON.stringify(service)}); if (b.getAttribute('aria-expanded') === 'false') b.click(); return 1; })()`);
    await until(`!!document.querySelector('.s-accounts[aria-label="${service} accounts"]')`);
  };
  const accounts = async (service) => (await bootstrap()).settings.providers.filter((p) => p.service === service);

  await step('multi-account: a second OpenAI and Gemini account, each chat uses its own account and key', async () => {
    await addAccount('OpenAI', 'Work', `${base}/oa2/v1`, 'sk-oa-999', 'gpt-test');
    await addAccount('Google Gemini', 'Work', `${base}/gm2/v1beta`, 'gm-999', 'gem-test');
    const oa = await accounts('openai'), gm = await accounts('gemini');
    assert.deepStrictEqual(oa.map((p) => p.label), ['Main', 'Work']);
    assert.deepStrictEqual(gm.map((p) => p.label), ['Main', 'Work']);
    const creds = (await bootstrap()).credentials;
    assert([...oa, ...gm].every((p) => creds[p.id].hasKey));
    assert(!KEYS.some((k) => settingsFile().includes(k)));

    // Each pick goes to that account's address with that account's key and the exact model id; nothing else.
    let sent = await chatWith('OpenAI', 'Work', 'gpt-test', 'from work');
    assert.match(await lastReply(), /Reply \d+ with code/);
    assert(sent.length && sent.every((c) => c.path.startsWith('/oa2/') && c.headers.authorization === 'Bearer sk-oa-999' && c.body.model === 'gpt-test'), JSON.stringify(sent.map((c) => c.path)));
    assert.strictEqual(await js(`document.querySelector('#model-name .mn').textContent + '|' + document.querySelector('#model-name .ma').textContent`), 'gpt-test|Work', 'the composer names the account');
    assert.match(await js(`document.getElementById('model-btn').getAttribute('aria-label')`), /gpt-test, OpenAI · Work/);
    sent = await chatWith('OpenAI', 'Main', 'gpt-test', 'from main');
    assert(sent.length && sent.every((c) => c.path.startsWith('/oa/') && c.headers.authorization === 'Bearer sk-oa-111' && c.body.model === 'gpt-test'));
    sent = await chatWith('Google Gemini', 'Work', 'gem-test', 'gemini work');
    assert(sent.length && sent.every((c) => c.path === '/gm2/v1beta/models/gem-test:streamGenerateContent' && c.headers['x-goog-api-key'] === 'gm-999'));
    sent = await chatWith('My server', undefined, 'cu-model', 'custom one');
    assert(sent.length && sent.every((c) => c.path.startsWith('/cu/')), 'a third service, picked without an account heading');

    // A failing account fails honestly: no retry through another account.
    await addAccount('OpenAI', 'Broken', `${base}/oa2/v1`, 'sk-oa-bad', 'gpt-test');
    await js(`(document.getElementById('new-chat').click(), 1)`);
    await wait(200);
    await choose('gpt-test', 'OpenAI', 'Broken');
    const n = calls.length;
    await typeChat('should fail');
    await until(`!document.getElementById('send').classList.contains('stop') && /401|key/i.test(document.getElementById('error').textContent + document.querySelector('.turn.assistant:last-child')?.textContent)`, 8000);
    const tried = calls.slice(n);
    assert(tried.length && tried.every((c) => c.path.startsWith('/oa2/') && c.headers.authorization === 'Bearer sk-oa-bad'), `only the chosen account was tried: ${JSON.stringify(tried.map((c) => [c.path, c.headers.authorization?.slice(-3)]))}`);
    const broken = (await accounts('openai')).find((p) => p.label === 'Broken');
    await openSettings('providers');
    await expand('OpenAI');
    await js(`([...document.querySelectorAll('.s-accounts button')].find((b) => b.textContent.includes('Broken')).click(), 1)`);
    await until(`!!document.querySelector('form[aria-label="Edit provider"]')`);
    await clickText('Delete');
    await until(`!!document.querySelector('.s-list')`);
    await closeSettings();
    assert(!(await accounts('openai')).some((p) => p.id === broken.id));
  });

  await step('multi-account: grouped list, rename keeps the key, deleting one account keeps the other', async () => {
    await openSettings('providers');
    assert.match(await js(`document.querySelector('.s-list').textContent`), /OpenAI\s*2 accounts/);
    assert.strictEqual(await js(`[...document.querySelectorAll('.s-list > li > button:not(.s-link)')].find((b) => b.querySelector('b').textContent === 'Google Gemini').getAttribute('aria-expanded')`), 'false', 'accounts stay folded until asked for');
    await expand('OpenAI');
    await js(`([...document.querySelectorAll('.s-accounts button')].find((b) => b.textContent.includes('Work')).click(), 1)`);
    await until(`!!document.querySelector('form[aria-label="Edit provider"]')`);
    await fill('Account name', 'Client A');
    await clickText('Save');
    await until(`!!document.querySelector('.s-list')`, 8000);
    const work = (await accounts('openai')).find((p) => p.baseUrl.includes('/oa2/'));
    assert.strictEqual(work.label, 'Client A');
    assert((await bootstrap()).credentials[work.id].hasKey, 'renaming keeps the key');

    const gmWork = (await accounts('gemini')).find((p) => p.label === 'Work');
    await expand('Google Gemini');
    await js(`([...document.querySelectorAll('.s-accounts button')].find((b) => b.textContent.includes('Work')).click(), 1)`);
    await until(`!!document.querySelector('form[aria-label="Edit provider"]')`);
    await clickText('Delete');
    await until(`!!document.querySelector('.s-list')`);
    await closeSettings();
    const gm = await accounts('gemini');
    assert.deepStrictEqual(gm.map((p) => p.label), ['Main']);
    const creds = (await bootstrap()).credentials;
    assert(!creds[gmWork.id] && creds[gm[0].id].hasKey, 'only the deleted account loses its key');
    assert(!lumenCreds().some((t) => t.includes(gmWork.id)), 'its credential store entry is gone');
    const sent = await chatWith('Google Gemini', undefined, 'gem-test', 'still here');
    assert(sent.every((c) => c.path.startsWith('/gm/') && c.headers['x-goog-api-key'] === 'gm-333'));
  });

  await step('Stage C presets: two Mistral accounts and xAI (Responses) route by the explicit pick', async () => {
    await addProvider('mistral', '', `${base}/ms/v1`, 'ms-111', 'mistral-test');
    await addAccount('Mistral AI', 'Work', `${base}/ms2/v1`, 'ms-222', 'mistral-test');
    await addProvider('xai', '', `${base}/xa/v1`, 'xa-111', 'grok-test');
    const ms = await accounts('mistral');
    assert.deepStrictEqual(ms.map((p) => p.label), ['Main', 'Work']);
    assert.strictEqual((await accounts('xai'))[0].protocol, 'responses');
    let sent = await chatWith('Mistral AI', 'Work', 'mistral-test', 'mistral work');
    assert(sent.length && sent.every((c) => c.path === '/ms2/v1/chat/completions' && c.headers.authorization === 'Bearer ms-222' && c.body.model === 'mistral-test'), JSON.stringify(sent.map((c) => c.path)));
    sent = await chatWith('Mistral AI', 'Main', 'mistral-test', 'mistral main');
    assert(sent.length && sent.every((c) => c.path === '/ms/v1/chat/completions' && c.headers.authorization === 'Bearer ms-111'));
    sent = await chatWith('xAI', undefined, 'grok-test', 'grok');
    assert(sent.length && sent.every((c) => c.path === '/xa/v1/responses' && c.headers.authorization === 'Bearer xa-111' && c.body.model === 'grok-test'));
    assert.match(await lastReply(), /Reply \d+ with code/);
    // Discovery reads Mistral's own context field; the list comes from that account only.
    const models = await js(`window.__TAURI__.core.invoke('models_fetch', { provider: ${JSON.stringify(ms[1])}, secret: {} })`);
    assert.deepStrictEqual(models, [{ id: 'mistral-test', name: 'mistral-test', facts: { context: { value: 32768, source: 'provider' }, imageInput: { value: true, source: 'provider' } } }, { id: 'mistral-extra', name: 'mistral-extra', facts: {} }], 'Work\'s own list, the repeated id listed once, the invalid context unknown');
    assert(calls.filter((c) => c.path.startsWith('/ms')).every((c) => c.headers.authorization === (c.path.startsWith('/ms2/') ? 'Bearer ms-222' : 'Bearer ms-111')), 'no key crossed accounts');
  });

  await step('Stage D: model facts stay with their account, keep their source, and unknown stays unknown', async () => {
    const [main, work] = await accounts('mistral');
    const section = (p) => `document.querySelector('section[aria-labelledby="m-${p.id}"]')`;
    const model = async (p, id) => (await accounts('mistral')).find((x) => x.id === p.id).models.find((m) => m.id === id);
    await openSettings('models');
    assert.strictEqual(await js(`document.getElementById('m-${work.id}').textContent`), 'Mistral AI · Work', 'two accounts are told apart');
    for (const p of [main, work]) {
      await js(`([...${section(p)}.querySelectorAll('button')].find((b) => b.textContent === 'Find available models').click(), 1)`);
      await until(`/models available/.test(${section(p)}.textContent)`, 8000);
    }
    await js(`(${section(work)}.querySelector('input[type=checkbox][value="mistral-extra"]').click(), 1)`);
    await js(`([...${section(work)}.querySelectorAll('button')].find((b) => b.textContent.startsWith('Add 1')).click(), 1)`);
    await until(`window.api.bootstrap().then((b) => b.settings.providers.find((p) => p.id === ${JSON.stringify(work.id)}).models.some((m) => m.id === 'mistral-extra'))`);
    const a = await model(main, 'mistral-test'), b = await model(work, 'mistral-test'), x = await model(work, 'mistral-extra');
    assert.strictEqual(a.facts.context.value, 131072);
    assert.deepStrictEqual([a.facts.tools.value, a.facts.imageInput.value, a.facts.tools.source], [true, false, 'provider']);
    assert.match(a.facts.context.checked, /^\d{4}-\d{2}-\d{2}$/, 'dated when read');
    assert.strictEqual(b.facts.context.value, 32768, 'same id, other account: its own context');
    assert.strictEqual(b.facts.imageInput.value, true);
    assert.strictEqual(b.facts.tools, undefined, "Main's tool support does not leak to Work");
    assert.deepStrictEqual([x.facts, x.own], [{}, {}], 'nothing reported: unknown');
    assert.strictEqual(await model(main, 'mistral-extra'), undefined, 'only Work lists it');

    // The user's own value is kept apart from the reported one and can be cleared.
    await js(`([...${section(main)}.querySelectorAll('button')].find((b) => b.textContent === 'Capabilities').click(), 1)`);
    const sel = `cap-${main.id}|mistral-test-tools`;
    await until(`!!document.getElementById(${JSON.stringify(sel)})`);
    assert.match(await js(`document.getElementById(${JSON.stringify(sel)}).options[0].textContent`), /^Yes, from the account's model list, \d{4}/);
    await setById(sel, 'no');
    await until(`window.api.bootstrap().then((b) => b.settings.providers.find((p) => p.id === ${JSON.stringify(main.id)}).models[0].own.tools?.value === false)`);
    let m = await model(main, 'mistral-test');
    assert.deepStrictEqual([m.own.tools.source, m.facts.tools.value], ['user', true], 'override saved as the user\'s; the list value untouched');
    await setById(sel, '');
    await until(`window.api.bootstrap().then((b) => !b.settings.providers.find((p) => p.id === ${JSON.stringify(main.id)}).models[0].own.tools)`);
    const ctx = `[aria-label="Context window for mistral-test"]`;
    await js(`(() => { const el = ${section(main)}.querySelector('${ctx}'); el.value = '64000'; el.dispatchEvent(new Event('change', { bubbles: true })); return 1; })()`);
    await until(`window.api.bootstrap().then((b) => b.settings.providers.find((p) => p.id === ${JSON.stringify(main.id)}).models[0].own.context?.value === 64000)`);
    m = await model(main, 'mistral-test');
    assert.strictEqual(m.facts.context.value, 131072, 'reported context kept');
    assert.strictEqual((await model(work, 'mistral-test')).own.context, undefined, 'the other account is untouched');
    await closeSettings();

    // The picker shows them without asking the network, per account, with unknowns said plainly.
    await js(`(document.getElementById('new-chat').click(), 1)`);
    await wait(200);
    const before = calls.length;
    await openPicker();
    await wait(400);
    assert.strictEqual(calls.length, before, 'opening the picker sends no request');
    const rowOf = (acct, id) => `${pickerRows}.find((r) => r.service === 'Mistral AI' && r.account === ${JSON.stringify(acct)} && r.name === ${JSON.stringify(id)}).el`;
    assert.strictEqual(await js(`${rowOf('Main', 'mistral-test')}.querySelector('.m-desc').textContent`), '64K context');
    assert.strictEqual(await js(`${rowOf('Work', 'mistral-test')}.querySelector('.m-desc').textContent`), '33K context · images');
    assert.strictEqual(await js(`${rowOf('Work', 'mistral-extra')}.querySelector('.m-desc').textContent`), '');
    const said = await js(`${rowOf('Work', 'mistral-test')}.getAttribute('aria-description')`);
    assert.match(said, /Not known: tools, JSON schema, streaming\./);
    assert.match(said, /The account's model list, \d{4}-\d{2}-\d{2}: context, images\./);
    assert.match(await js(`${rowOf('Main', 'mistral-test')}.getAttribute('aria-description')`), /Set by you: context\./);
    // focus() fires focusin only while the page has focus; the test window may not be in front, so emulate it.
    await cdp('Emulation.setFocusEmulationEnabled', { enabled: true });
    await js(`(${rowOf('Work', 'mistral-test')}.focus(), 1)`);
    assert.match(await js(`document.querySelector('.mp-detail:not([hidden])').textContent`), /Context: 32,768 tokens/);
    await cdp('Emulation.setFocusEmulationEnabled', { enabled: false });
    await js(`(document.getElementById('model-menu').hidePopover(), 1)`);
    assert.strictEqual(calls.length, before, 'still no request');

    // Picking sends the exact id to the chosen account only.
    const sent = await chatWith('Mistral AI', 'Work', 'mistral-extra', 'extra');
    assert(sent.length && sent.every((c) => c.path === '/ms2/v1/chat/completions' && c.headers.authorization === 'Bearer ms-222' && c.body.model === 'mistral-extra'));
  });

  await step('no key value anywhere in the page, inputs, settings file or network log', async () => {
    assert.deepStrictEqual(await secretsVisible(), []);
    const log = await js(`window.__TAURI__.core.invoke('netlog_get')`);
    assert(!KEYS.some((k) => JSON.stringify(log).includes(k)));
    assert(!KEYS.some((k) => settingsFile().includes(k)));
  });
  await shot('e2e-chat.png');

  await step('settings, providers, keys and chats survive a restart', async () => {
    const before = await bootstrap();
    ws.close();
    await stopApp(app);
    const [again, target] = await launch();
    app = again;
    await connect(target);
    await until(`document.readyState === 'complete' && !!window.api && !!window.lumenSettings`, 20000);
    await wait(800);
    const after = await bootstrap();
    assert.strictEqual(after.settings.providers.length, before.settings.providers.length);
    assert.deepStrictEqual(after.settings.providers.map((p) => [p.id, p.service, p.label]), before.settings.providers.map((p) => [p.id, p.service, p.label]), 'accounts keep their names');
    assert.deepStrictEqual(after.conversations.map((c) => c.messages.length), before.conversations.map((c) => c.messages.length));
    assert(Object.values(after.credentials).every((c) => c.hasKey));
    const s = after.settings;
    assert.deepStrictEqual([s.appearance.theme, s.appearance.fontSize, s.general.enterSends, s.shortcuts.newChat, s.behavior.params.temperature, s.prompts.system, s.privacy.networkLog],
      ['dark', 18, false, 'Mod+Shift+Y', 0.4, 'Always answer like a pirate.', true]);
    assert.strictEqual(await js(`document.documentElement.dataset.theme`), 'dark');
    // Clean up through the app itself, which also removes the keys from the credential store.
    assert.strictEqual(await js(`window.__TAURI__.core.invoke('data_delete_all')`), true);
  });
  assert.deepStrictEqual(problems, [], 'page errors');
  console.log(`E2E OK (${results.length} checks)`);
} catch (e) {
  console.error('FAIL', e.message);
  if (problems.length) console.error('page errors:', problems);
  console.error('mock calls:', calls.map((c) => c.path).join(', '));
  console.error('last calls:', JSON.stringify(calls.slice(-3).map((c) => [c.path, JSON.stringify(c.body?.messages || c.body?.contents || '').slice(-120)])));
  console.error('passed before the failure:', results.join(' | '));
  code = 1;
  try { await shot('e2e-failure.png'); } catch {}
  try { console.error('page state:', JSON.stringify(await js(`({ error: document.getElementById('error').textContent, turns: [...document.querySelectorAll('.turn')].map((t) => t.className + ': ' + t.textContent.slice(0, 80)), input: document.getElementById('input').value, title: document.getElementById('title-text').textContent })`))); } catch {}
  try { await js(`window.__TAURI__.core.invoke('data_delete_all')`); } catch {}
}
try { ws.close(); } catch {}
if (app) await stopApp(app);
server.close();
fs.rmSync(dir, { recursive: true, force: true });
fs.rmSync(web, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
const left = lumenCreds().filter((t) => !credsBefore.has(t));
if (left.length) {
  console.error('FAIL the app left credential store entries behind (removed now):', left);
  for (const t of left) spawnSync('cmdkey', [`/delete:${t}`]);
  code = 1;
}
console.log(code ? 'E2E FAILED' : 'E2E PASSED');
process.exit(code);
