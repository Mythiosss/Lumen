// Confirmation window test: the debug build WITHOUT the e2e confirm bypass. Every destructive action opens
// Lumen's isolated confirmation window, answered with real key presses delivered to that window's page only
// (see keys below). Also checks that the chat page cannot answer or forge a confirmation.
// Windows only. Same build and data rules as run.mjs: refuses to run over existing Lumen data, cleans up.
// Usage: node e2e/dialog.mjs <debug lumen.exe> [screenshot folder]
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import assert from 'node:assert';
import { spawn, spawnSync } from 'node:child_process';
import { startMock } from './mock.mjs';

const exe = process.argv[2];
const shots = process.argv[3];
assert(exe && fs.existsSync(exe), 'usage: node e2e/dialog.mjs <path to debug lumen.exe> [screenshot folder]');
// A temp data folder (debug builds read LUMEN_E2E_DATA_DIR), so a real Lumen install is never touched.
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'lumen-e2e-data-'));
// Its own WebView2 profile too: a Lumen the person has open would otherwise absorb this window and its debug port.
const web = fs.mkdtempSync(path.join(os.tmpdir(), 'lumen-e2e-webview-'));
assert(!fs.existsSync(path.join(dir, 'settings.json')), `refusing to run: ${dir} already has Lumen settings`);
// Lumen's entries in Windows Credential Manager; entries that exist before the run are never touched.
const lumenCreds = () => spawnSync('cmdkey', ['/list'], { encoding: 'utf8' }).stdout.split('\n').map((l) => l.match(/target=(provider:\S+\.app\.lumen\.desktop)/)?.[1]).filter(Boolean);
const credsBefore = new Set(lumenCreds());
const { server, base, release } = await startMock();
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (fn, ms = 8000) => { for (let t = 0; t < ms / 100; t++) { if (await fn()) return; await wait(100); } throw new Error('timed out waiting'); };

const targets = async () => { try { return await (await fetch('http://127.0.0.1:9223/json/list')).json(); } catch { return []; } };
async function attach(target) {
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  let id = 0; const pending = new Map();
  ws.onmessage = (m) => { const d = JSON.parse(m.data); pending.get(d.id)?.(d); pending.delete(d.id); };
  ws.onclose = ws.onerror = () => { for (const res of pending.values()) res({ closed: true }); pending.clear(); };
  await new Promise((r) => (ws.onopen = r));
  const cdp = (method, params = {}) => new Promise((res) => {
    if (ws.readyState !== WebSocket.OPEN) return res({ closed: true });
    pending.set(++id, res);
    ws.send(JSON.stringify({ id, method, params }));
  });
  const js = async (expr) => {
    const r = await cdp('Runtime.evaluate', { expression: `(async () => (${expr}))()`, awaitPromise: true, returnByValue: true });
    if (r.closed) throw new Error('target closed');
    if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails.exception?.value ?? r.result.exceptionDetails.text));
    return r.result.result.value;
  };
  return { cdp, js, close: () => ws.close() };
}

const restoreFile = path.join(os.tmpdir(), `lumen-restore-${process.pid}.json`);
const env = { ...process.env, LUMEN_E2E_PICK: restoreFile, LUMEN_E2E_DATA_DIR: dir, WEBVIEW2_USER_DATA_FOLDER: web }; // debug builds: the open-file picker returns this file
delete env.LUMEN_E2E_CONFIRM;
const app = spawn(exe, [], { env, stdio: 'ignore' });
const exited = new Promise((r) => app.on('exit', (code) => r(code)));
let mainTarget;
await until(async () => (mainTarget = (await targets()).find((p) => p.type === 'page' && !p.url.includes('confirm.html'))), 60000);
const main = await attach(mainTarget);
await until(() => main.js(`document.readyState === 'complete' && !!window.__TAURI__ && !!window.api`));
const invoke = (cmd, args = {}) => main.js(`window.__TAURI__.core.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`);
const boot = () => invoke('bootstrap');
const chats = async () => (await boot()).conversations.length;

// Starts a command that asks for confirmation; returns the confirmation window once it shows.
async function start(cmd, args = {}) {
  await main.js(`(window.__answer = window.__TAURI__.core.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)}).then((r) => ({ r }), (e) => ({ e: String(e) })), 1)`);
  let t;
  await until(async () => (t = (await targets()).find((p) => p.url.includes('confirm.html'))));
  const c = await attach(t);
  await until(() => c.js(`!!document.querySelector('dialog.lumen-confirm')?.open`));
  return c;
}
const result = () => main.js(`window.__answer`);
const gone = () => until(async () => !(await targets()).some((p) => p.url.includes('confirm.html')));

// Key presses go to the confirmation page only, through its DevTools connection (Input.dispatchKeyEvent,
// the browser's real input pipeline: trusted events, default actions such as Tab focus moves and Enter on
// a button). Nothing is typed at the OS level, so another app in front can never receive them.
// Before any key, the page must be the confirmation window showing the expected title.
const VK = { Enter: 13, Escape: 27, Tab: 9 };
const TOKENS = { '{TAB}': 'Tab', '{ENTER}': 'Enter', '{ESC}': 'Escape' };
async function keys(title, k, c) {
  assert(c, 'keys need the confirmation page');
  await c.cdp('Emulation.setFocusEmulationEnabled', { enabled: true });
  await c.js('new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))');
  const shown = await c.js(`({ url: location.pathname, open: !!document.querySelector('dialog.lumen-confirm')?.open, title: document.getElementById('lc-title')?.textContent })`);
  assert(shown.url.endsWith('confirm.html') && shown.open && shown.title === title, `not the expected dialog: ${JSON.stringify(shown)} (wanted "${title}")`);
  const seq = k.match(/\{[A-Z]+\}/g);
  assert(seq && seq.join('') === k && seq.every((t) => TOKENS[t]), `unsupported keys: ${k}`);
  for (const t of seq) {
    const key = TOKENS[t];
    const base = { key, code: key, windowsVirtualKeyCode: VK[key] };
    if (process.env.DIALOG_DEBUG) console.log('    key', key, 'on', await c.js('document.activeElement?.outerHTML.slice(0, 80)').catch(() => '(page gone)'));
    await c.cdp('Input.dispatchKeyEvent', key === 'Enter' ? { type: 'keyDown', text: '\r', ...base } : { type: 'rawKeyDown', ...base });
    await c.cdp('Input.dispatchKeyEvent', { type: 'keyUp', ...base });
    await wait(80);
  }
}

async function answer(cmd, args, title, k) {
  const c = await start(cmd, args);
  await keys(title, k, c);
  await gone();
  c.close();
  return result();
}

// A real screen capture of the app with the confirmation over it (the composite a person sees).
async function capture(name) {
  if (!shots) return;
  const [p, s] = await main.js(`(async () => { const w = window.__TAURI__.window.getCurrentWindow(); const p = await w.outerPosition(), s = await w.outerSize(); return [p, s]; })()`);
  const file = path.join(shots, name).replace(/'/g, "''");
  const ps = `Add-Type -AssemblyName System.Drawing; Add-Type -TypeDefinition 'using System.Runtime.InteropServices; public class Dpi { [DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); }'; [Dpi]::SetProcessDPIAware() | Out-Null; $b = New-Object System.Drawing.Bitmap ${s.width}, ${s.height}; $g = [System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(${p.x}, ${p.y}, 0, 0, $b.Size); $b.Save('${file}'); exit 0`;
  spawnSync('powershell', ['-NoProfile', '-Command', ps]);
}
const lum = `((c) => { const [r, g, b] = c.match(/\\d+/g).slice(0, 3).map(Number); return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255; })`;

const results = [];
const step = async (name, fn) => { await fn(); results.push(name); console.log('  ok', name); };
let failed = false;
try {
  const preset = await invoke('preset_get', { id: 'openai' });
  const saved = await invoke('provider_save', { provider: { ...preset, baseUrl: `${base}/oa/v1`, defaultModel: 'gpt-test', models: [{ id: 'gpt-test' }] }, secret: { key: 'sk-oa-111' } });
  const pid = saved.provider.id;
  for (const t of ['first', 'second', 'third']) await invoke('chat_send', { convId: `d-${t}`, text: t, retry: false, provider: pid, model: 'gpt-test' });
  await until(async () => (await chats()) === 3);

  await step('the chat page cannot answer, read or forge a confirmation; the app window is disabled while it is open', async () => {
    await invoke('settings_update', { patch: { appearance: { theme: 'light' } } });
    const c = await start('data_clear_history');
    const id = await c.js(`window.__TAURI__.core.invoke('confirm_request').then((r) => r.id)`);
    assert.match(String(await main.js(`window.__TAURI__.core.invoke('confirm_answer', { id: ${JSON.stringify(id)}, accept: true }).then(() => 'answered', String)`)), /Only Lumen's confirmation window/);
    assert.match(String(await main.js(`window.__TAURI__.core.invoke('confirm_request').then(() => 'read', String)`)), /Only Lumen's confirmation window/);
    assert.strictEqual(await main.js(`window.__TAURI__.window.getCurrentWindow().isEnabled()`), false, 'the app window is disabled');
    // The page's permissions do not allow creating windows, so it cannot open a look-alike.
    const made = await main.js(`new Promise((res) => { const w = new window.__TAURI__.webviewWindow.WebviewWindow('fake', { url: 'confirm.html' }); w.once('tauri://error', (e) => res('error: ' + JSON.stringify(e.payload))); w.once('tauri://created', () => res('created')); setTimeout(() => res('timeout'), 3000); })`);
    assert.match(made, /^error/, made);
    assert.strictEqual(await chats(), 3, 'nothing was deleted');
    // Rendering: light theme, Cancel focused, labelled alert dialog.
    assert.strictEqual(await c.js(`document.documentElement.dataset.theme`), 'light');
    assert(await c.js(`${lum}(getComputedStyle(document.querySelector('dialog')).backgroundColor) > 0.9`), 'light dialog');
    assert.strictEqual(await c.js(`document.activeElement.textContent.trim()`), 'Cancel');
    assert.strictEqual(await c.js(`document.querySelector('dialog').getAttribute('role')`), 'alertdialog');
    assert.deepStrictEqual(await c.js(`[...document.querySelectorAll('dialog button')].map((b) => b.textContent.trim())`), ['Cancel', 'Clear history']);
    await capture('confirm-light.png');
    await keys('Clear chat history', '{ESC}', c);
    await gone();
    c.close();
    assert.deepStrictEqual(await result(), { r: false });
    assert.strictEqual(await main.js(`window.__TAURI__.window.getCurrentWindow().isEnabled()`), true, 'enabled again');
  });

  await step('Enter cancels (Cancel is the default), Escape cancels, Tab then Enter clears history', async () => {
    await invoke('settings_update', { patch: { appearance: { theme: 'dark' } } });
    const c = await start('data_clear_history');
    assert.strictEqual(await c.js(`document.documentElement.dataset.theme`), 'dark');
    assert(await c.js(`${lum}(getComputedStyle(document.querySelector('dialog')).backgroundColor) < 0.1`), 'dark dialog');
    await capture('confirm-dark.png');
    await keys('Clear chat history', '{ENTER}', c);
    await gone();
    c.close();
    assert.deepStrictEqual(await result(), { r: false }, 'Enter');
    assert.strictEqual(await chats(), 3);
    assert.deepStrictEqual(await answer('data_clear_history', {}, 'Clear chat history', '{ESC}'), { r: false }, 'Escape');
    assert.strictEqual(await chats(), 3);
    // Stays readable in a small window.
    const s = await start('data_clear_history');
    await s.cdp('Emulation.setDeviceMetricsOverride', { width: 480, height: 360, deviceScaleFactor: 1, mobile: false });
    const fits = await s.js(`(() => { const r = document.querySelector('dialog').getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth && r.top >= 0 && r.bottom <= innerHeight; })()`);
    assert.strictEqual(fits, true, 'fits a 480x360 window');
    await s.cdp('Emulation.clearDeviceMetricsOverride');
    await keys('Clear chat history', '{TAB}{ENTER}', s);
    await gone();
    s.close();
    assert.deepStrictEqual(await result(), { r: true });
    assert.strictEqual(await chats(), 0, 'only the deliberate choice deleted');
  });

  await step('a failed action keeps the dialog open with its error; nothing changes', async () => {
    await invoke('chat_send', { convId: 'd-keep', text: 'keep', retry: false, provider: pid, model: 'gpt-test' });
    await until(async () => (await chats()) === 1);
    const file = path.join(dir, 'conversations.json');
    fs.chmodSync(file, 0o444); // read-only: saving fails
    try {
      const c = await start('data_clear_history');
      await c.js(`(window.__busy = false, new MutationObserver(() => { if (document.querySelector('dialog')?.getAttribute('aria-busy') === 'true') window.__busy = true; }).observe(document.body, { subtree: true, attributes: true, childList: true }), 1)`);
      await keys('Clear chat history', '{TAB}{ENTER}', c);
      await until(() => c.js(`!!document.querySelector('dialog [role=alert]')`));
      assert.strictEqual(await c.js(`window.__busy`), true, 'showed the working state');
      assert.match(await c.js(`document.querySelector('dialog [role=alert]').textContent`), /\S/);
      assert.strictEqual(await c.js(`document.activeElement.textContent.trim()`), 'Close');
      assert.strictEqual(await chats(), 1, 'the chat is still there');
      await keys('Clear chat history', '{ENTER}', c);
      await gone();
      c.close();
      assert.ok((await result()).e, 'the command reports the error');
      assert.strictEqual(await main.js(`window.__TAURI__.window.getCurrentWindow().isEnabled()`), true);
    } finally {
      fs.chmodSync(file, 0o644);
    }
  });

  await step('a repeated or replayed answer is refused, even from the confirmation window', async () => {
    const c = await start('chat_delete', { id: 'd-keep' });
    const id = await c.js(`window.__TAURI__.core.invoke('confirm_request').then((r) => r.id)`);
    // Two "yes" answers at once: the second is refused while the first runs.
    const second = await c.js(`(() => { const i = window.__TAURI__.core.invoke; i('confirm_answer', { id: ${JSON.stringify(id)}, accept: true }); return i('confirm_answer', { id: ${JSON.stringify(id)}, accept: true }).then(() => 'ran twice', String); })()`);
    assert.match(second, /Already working|no longer open/);
    await gone();
    c.close();
    assert.deepStrictEqual(await result(), { r: true });
    assert.strictEqual(await chats(), 0, 'deleted once');
    // The old id is useless for the next confirmation.
    await invoke('chat_send', { convId: 'd-next', text: 'next', retry: false, provider: pid, model: 'gpt-test' });
    await until(async () => (await chats()) === 1);
    const n = await start('chat_delete', { id: 'd-next' });
    assert.match(await n.js(`window.__TAURI__.core.invoke('confirm_answer', { id: ${JSON.stringify(id)}, accept: true }).then(() => 'replayed', String)`), /no longer open/);
    await keys('Delete chat', '{ESC}', n);
    await gone();
    n.close();
    assert.deepStrictEqual(await result(), { r: false });
    assert.strictEqual(await chats(), 1);
  });

  await step('delete a chat: Escape keeps it, Tab then Enter deletes it', async () => {
    assert.deepStrictEqual(await answer('chat_delete', { id: 'd-next' }, 'Delete chat', '{ESC}'), { r: false });
    assert.strictEqual(await chats(), 1);
    assert.deepStrictEqual(await answer('chat_delete', { id: 'd-next' }, 'Delete chat', '{TAB}{ENTER}'), { r: true });
    assert.strictEqual(await chats(), 0);
  });

  await step('restore a backup: Escape keeps everything, "Replace everything" replaces', async () => {
    const day = 86_400_000;
    const settings = (await boot()).settings;
    const conversations = [
      { id: 'old', title: 'Old chat', updated: Date.now() - 100 * day, created: Date.now() - 100 * day, messages: [] },
      { id: 'new', title: 'New chat', updated: Date.now(), created: Date.now(), messages: [] },
    ];
    fs.writeFileSync(restoreFile, JSON.stringify({ lumen: 'backup', version: 1, created: Date.now(), settings, conversations }));
    for (const [k, expect] of [['{ESC}', 0], ['{TAB}{ENTER}', 2]]) {
      await main.js(`(window.__answer = window.__TAURI__.core.invoke('data_restore').then((r) => ({ r }), (e) => ({ e: String(e) })), 1)`); // the native picker itself is a manual check
      let t;
      await until(async () => (t = (await targets()).find((p) => p.url.includes('confirm.html')))).catch(async (e) => {
        throw new Error(`no confirmation after choosing the backup; restore returned ${JSON.stringify(await main.js('Promise.race([window.__answer, new Promise((r) => setTimeout(() => r("still waiting"), 500))])'))}`);
      });
      const c = await attach(t);
      await until(() => c.js(`!!document.querySelector('dialog.wide')?.open`));
      if (expect) await capture('confirm-restore-wide.png');
      await keys('Restore backup', k, c);
      await gone();
      c.close();
      await result();
      assert.strictEqual(await chats(), expect);
    }
  });

  await step('a shorter "keep chats" period asks before deleting old chats', async () => {
    const days = async () => (await boot()).settings.privacy.retentionDays;
    const view = await answer('settings_update', { patch: { privacy: { retentionDays: 30 } } }, 'Delete old chats', '{ESC}');
    assert.strictEqual(view.r.privacy.retentionDays, 0, 'cancel returns the unchanged settings');
    assert.strictEqual(await days(), 0);
    assert.strictEqual(await chats(), 2);
    await answer('settings_update', { patch: { privacy: { retentionDays: 30 } } }, 'Delete old chats', '{TAB}{ENTER}');
    assert.strictEqual(await days(), 30);
    assert.deepStrictEqual((await boot()).conversations.map((c) => c.id), ['new']);
  });

  await step('remove saved keys: Escape keeps the key, Tab then Enter removes it', async () => {
    const hasKey = async () => (await boot()).credentials[pid]?.hasKey;
    assert.strictEqual(await hasKey(), true);
    await answer('credentials_clear', {}, 'Remove saved keys', '{ESC}');
    assert.strictEqual(await hasKey(), true);
    await answer('credentials_clear', {}, 'Remove saved keys', '{TAB}{ENTER}');
    assert.strictEqual(await hasKey(), false);
  });

  await step('delete a provider: Escape keeps it, Tab then Enter deletes it', async () => {
    const count = async () => (await boot()).settings.providers.length;
    await answer('provider_delete', { id: pid }, 'Delete account', '{ESC}');
    assert.strictEqual(await count(), 1);
    await answer('provider_delete', { id: pid }, 'Delete account', '{TAB}{ENTER}');
    assert.strictEqual(await count(), 0);
  });

  await step('delete all data: Escape keeps it, Tab then Enter deletes settings and chats', async () => {
    assert.deepStrictEqual(await answer('data_delete_all', {}, 'Delete all Lumen data', '{ESC}'), { r: false });
    assert(fs.existsSync(path.join(dir, 'settings.json')));
    assert.deepStrictEqual(await answer('data_delete_all', {}, 'Delete all Lumen data', '{TAB}{ENTER}'), { r: true });
    assert(!fs.existsSync(path.join(dir, 'settings.json')), 'settings file deleted');
    assert.strictEqual(await chats(), 0);
  });

  await step('quit during a reply: Enter and Escape keep the app and the reply; Tab then Enter quits cleanly', async () => {
    const preset2 = await invoke('preset_get', { id: 'openai' });
    const p2 = (await invoke('provider_save', { provider: { ...preset2, baseUrl: `${base}/oa/v1`, defaultModel: 'gpt-test', models: [{ id: 'gpt-test' }] }, secret: { key: 'sk-oa-111' } })).provider;
    const reply = async (convId) => {
      await main.js(`(window.__reply = window.__TAURI__.core.invoke('chat_send', { convId: ${JSON.stringify(convId)}, text: 'hold please', retry: false, provider: ${JSON.stringify(p2.id)}, model: 'gpt-test' }), 1)`);
      await wait(800); // the mock has sent its first delta and holds the rest
    };
    // The window's own close button (Rust sees CloseRequested and asks, because a reply is running).
    const closeWindow = async () => {
      await main.js(`(document.getElementById('win-close').click(), 1)`);
      let t;
      await until(async () => (t = (await targets()).find((p) => p.url.includes('confirm.html'))));
      const c = await attach(t);
      await until(() => c.js(`!!document.querySelector('dialog.lumen-confirm')?.open`));
      return c;
    };
    const alive = () => Promise.race([exited.then(() => false), wait(1500).then(() => true)]);
    await reply('q1');
    for (const k of ['{ENTER}', '{ESC}']) {
      const c = await closeWindow();
      assert.strictEqual(await c.js(`document.querySelector('#lc-title').textContent`), 'Quit Lumen');
      assert.strictEqual(await c.js(`document.activeElement.textContent.trim()`), 'Cancel');
      if (k === '{ENTER}') await capture('confirm-quit.png');
      await keys('Quit Lumen', k, c);
      await gone();
      c.close();
      assert.strictEqual(await alive(), true, `${k} kept Lumen open`);
      assert.strictEqual(await main.js(`window.__TAURI__.window.getCurrentWindow().isEnabled()`), true);
    }
    release(); // the reply that was running the whole time finishes and is saved
    const done = await main.js(`window.__reply`);
    assert.match(JSON.stringify(done.conv.messages.at(-1)), /Still writing, done\./, 'the reply was not discarded');
    await reply('q2');
    // Remove the test key now that the reply is running (the app is about to quit); provider_save clears it without asking.
    await invoke('provider_save', { provider: p2, secret: { clearKey: true } });
    const last = await closeWindow();
    await keys('Quit Lumen', '{TAB}{ENTER}', last);
    const code = await Promise.race([exited, wait(10000).then(() => 'still running')]);
    assert.strictEqual(code, 0, 'Lumen exited with code 0');
    release();
  });
} catch (e) {
  failed = true;
  console.error('FAIL', e.stack || e.message);
} finally {
  main.close();
  spawnSync('taskkill', ['/PID', String(app.pid), '/T', '/F']);
  server.close();
  fs.rmSync(restoreFile, { force: true });
  await wait(1500);
  fs.rmSync(dir, { recursive: true, force: true });
  fs.rmSync(web, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
}
// The flow removes its key through the app; anything left (a failed run) is deleted here and reported.
const left = lumenCreds().filter((t) => !credsBefore.has(t));
if (left.length && !failed) { failed = true; console.error('FAIL', left.length, 'Lumen credential entries left behind'); }
for (const t of left) spawnSync('cmdkey', [`/delete:${t}`]);
console.log(failed ? `DIALOG TEST FAILED after ${results.length} checks` : `DIALOG TEST PASSED (${results.length} checks)`);
process.exit(failed ? 1 : 0);
