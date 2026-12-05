// Confirmation window test: the debug build WITHOUT the e2e confirm bypass. Every destructive action opens
// Lumen's isolated confirmation window, which is answered with OS-level key presses (PowerShell SendKeys),
// as a person at the keyboard would. Also checks that the chat page cannot answer or forge a confirmation.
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
const dir = path.join(process.env.APPDATA, 'app.lumen.desktop');
assert(!fs.existsSync(path.join(dir, 'settings.json')), `refusing to run: ${dir} already has Lumen settings`);
// Lumen's entries in Windows Credential Manager; entries that exist before the run are never touched.
const lumenCreds = () => spawnSync('cmdkey', ['/list'], { encoding: 'utf8' }).stdout.split('\n').map((l) => l.match(/target=(provider:\S+\.app\.lumen\.desktop)/)?.[1]).filter(Boolean);
const credsBefore = new Set(lumenCreds());
const { server, base } = await startMock();
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (fn, ms = 8000) => { for (let t = 0; t < ms / 100; t++) { if (await fn()) return; await wait(100); } throw new Error('timed out waiting'); };

const targets = async () => { try { return await (await fetch('http://127.0.0.1:9223/json/list')).json(); } catch { return []; } };
async function attach(target) {
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  let id = 0; const pending = new Map();
  ws.onmessage = (m) => { const d = JSON.parse(m.data); pending.get(d.id)?.(d); };
  await new Promise((r) => (ws.onopen = r));
  const cdp = (method, params = {}) => new Promise((res) => { pending.set(++id, res); ws.send(JSON.stringify({ id, method, params })); });
  const js = async (expr) => {
    const r = await cdp('Runtime.evaluate', { expression: `(async () => (${expr}))()`, awaitPromise: true, returnByValue: true });
    if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails.exception?.value ?? r.result.exceptionDetails.text));
    return r.result.result.value;
  };
  return { cdp, js, close: () => ws.close() };
}

const env = { ...process.env };
delete env.LUMEN_E2E_CONFIRM;
const app = spawn(exe, [], { env, stdio: 'ignore' });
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

// Brings the confirmation window (found by its title) to the front and types keys at the OS level.
function keys(title, k) {
  const ps = `$w = New-Object -ComObject WScript.Shell; for ($i = 0; $i -lt 40; $i++) { if ($w.AppActivate('${title}')) { Start-Sleep -Milliseconds 250; $w.SendKeys('${k}'); exit 0 }; Start-Sleep -Milliseconds 250 }; exit 1`;
  assert.strictEqual(spawnSync('powershell', ['-NoProfile', '-Command', ps]).status, 0, `could not reach the "${title}" window`);
}
async function answer(cmd, args, title, k) {
  const c = await start(cmd, args);
  keys(title, k);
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
const restoreFile = path.join(os.tmpdir(), `lumen-restore-${process.pid}.json`);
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
    keys('Clear chat history', '{ESC}');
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
    keys('Clear chat history', '{ENTER}');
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
    keys('Clear chat history', '{TAB}{ENTER}');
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
      keys('Clear chat history', '{TAB}{ENTER}');
      await until(() => c.js(`!!document.querySelector('dialog [role=alert]')`));
      assert.strictEqual(await c.js(`window.__busy`), true, 'showed the working state');
      assert.match(await c.js(`document.querySelector('dialog [role=alert]').textContent`), /\S/);
      assert.strictEqual(await c.js(`document.activeElement.textContent.trim()`), 'Close');
      assert.strictEqual(await chats(), 1, 'the chat is still there');
      keys('Clear chat history', '{ENTER}');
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
    keys('Delete chat', '{ESC}');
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
      await main.js(`(window.__answer = window.__TAURI__.core.invoke('data_restore').then((r) => ({ r }), (e) => ({ e: String(e) })), 1)`);
      await wait(2500);
      keys('Choose a Lumen backup', `%n${restoreFile.replace(/[+^%~(){}[\]]/g, '{$&}')}{ENTER}`); // the system file picker (kept native)
      let t;
      await until(async () => (t = (await targets()).find((p) => p.url.includes('confirm.html')))).catch(async (e) => {
        throw new Error(`no confirmation after choosing the backup; restore returned ${JSON.stringify(await main.js('Promise.race([window.__answer, new Promise((r) => setTimeout(() => r("still waiting"), 500))])'))}`);
      });
      const c = await attach(t);
      await until(() => c.js(`!!document.querySelector('dialog.wide')?.open`));
      if (expect) await capture('confirm-restore-wide.png');
      keys('Restore backup', k);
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
    await answer('provider_delete', { id: pid }, 'Delete provider', '{ESC}');
    assert.strictEqual(await count(), 1);
    await answer('provider_delete', { id: pid }, 'Delete provider', '{TAB}{ENTER}');
    assert.strictEqual(await count(), 0);
  });

  await step('delete all data: Escape keeps it, Tab then Enter deletes settings and chats', async () => {
    assert.deepStrictEqual(await answer('data_delete_all', {}, 'Delete all Lumen data', '{ESC}'), { r: false });
    assert(fs.existsSync(path.join(dir, 'settings.json')));
    assert.deepStrictEqual(await answer('data_delete_all', {}, 'Delete all Lumen data', '{TAB}{ENTER}'), { r: true });
    assert(!fs.existsSync(path.join(dir, 'settings.json')), 'settings file deleted');
    assert.strictEqual(await chats(), 0);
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
}
// The flow removes its key through the app; anything left (a failed run) is deleted here and reported.
const left = lumenCreds().filter((t) => !credsBefore.has(t));
if (left.length && !failed) { failed = true; console.error('FAIL', left.length, 'Lumen credential entries left behind'); }
for (const t of left) spawnSync('cmdkey', [`/delete:${t}`]);
console.log(failed ? `DIALOG TEST FAILED after ${results.length} checks` : `DIALOG TEST PASSED (${results.length} checks)`);
process.exit(failed ? 1 : 0);
