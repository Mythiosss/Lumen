// End-to-end test for attachments, workspace folders, projects and sidebar chat folders: the real app
// (debug build) against the mock server's keyless local route, with files and folders in a temp directory.
// Windows only. Usage: node e2e/workspace.mjs <path to debug lumen.exe> [screenshot folder]
// Like run.mjs it refuses to run if Lumen data already exists, and deletes its own data when done.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import crypto from 'node:crypto';
import assert from 'node:assert';
import { spawn, spawnSync } from 'node:child_process';
import { startMock } from './mock.mjs';

const exe = process.argv[2];
const shots = process.argv[3];
assert(exe && fs.existsSync(exe), 'usage: node e2e/workspace.mjs <path to debug lumen.exe> [screenshot folder]');
// A temp data folder (debug builds read LUMEN_E2E_DATA_DIR), so a real Lumen install is never touched.
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'lumen-e2e-data-'));
// Its own WebView2 profile too: a Lumen the person has open would otherwise absorb this window and its debug port.
const web = fs.mkdtempSync(path.join(os.tmpdir(), 'lumen-e2e-webview-'));
assert(!fs.existsSync(path.join(dir, 'settings.json')), `refusing to run: ${dir} already has Lumen settings`);

// Test files and a workspace folder, all in a fresh temp directory.
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'lumen-ws-e2e-'));
const put = (rel, data) => { const p = path.join(tmp, rel); fs.mkdirSync(path.dirname(p), { recursive: true }); fs.writeFileSync(p, data); return p; };
const PNG = Buffer.from('89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4890000000d4944415478da63f8cfc0f01f0005fe02fea7d6a5b00000000049454e44ae426082', 'hex');
const files = [
  put('in/notes.md', '# Launch notes\nShip on Friday.\n'),
  put('in/table.csv', 'name,qty\nbolts,40\n'),
  put('in/shot.png', PNG),
  put('in/blob.bin', Buffer.from([0, 1, 2, 0, 255, 0, 7])),
];
const proj = path.join(tmp, 'shop');
put('shop/src/payments.rs', ['use std::fmt;', '', '/// Sends money back to the customer.', 'pub fn refund_order(id: u64) -> Result<(), String> {', '    log("refund");', '    Ok(())', '}', ''].join('\n'));
put('shop/README.md', '# Shop\nA small shop backend.\n');
put('shop/AGENTS.md', 'Use tabs for indentation.\n');
put('shop/.env', 'SECRET_TOKEN=e2e-secret-value\nrefund_order=1\n');
put('shop/node_modules/pay/index.js', 'export function refund_order() { return "from node_modules"; }\n');
put('shop/.gitignore', 'ignored.txt\n');
put('shop/ignored.txt', 'refund_order mentioned in an ignored file\n');
const digest = (p) => crypto.createHash('sha256').update(fs.readFileSync(p)).digest('hex');
const originals = () => [...files, ...fs.readdirSync(proj, { recursive: true }).map((r) => path.join(proj, r)).filter((p) => fs.statSync(p).isFile())]
  .map((p) => `${p} ${digest(p)} ${fs.statSync(p).mtimeMs}`).sort();
const before = originals();

const { server, base, calls } = await startMock();
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const portOpen = () => fetch('http://127.0.0.1:9223/json/version').then(() => true, () => false);
const stopApp = async (child) => {
  spawnSync('taskkill', ['/PID', String(child.pid), '/T', '/F']);
  for (let t = 0; t < 100 && (await portOpen()); t++) await wait(100);
};
assert(!(await portOpen()), 'port 9223 is already in use; close other debug sessions first');
// The native pickers can't be driven, so debug builds take the picks from these variables.
const app = spawn(exe, [], { env: { ...process.env, LUMEN_E2E_CONFIRM: 'yes', LUMEN_E2E_DATA_DIR: dir, WEBVIEW2_USER_DATA_FOLDER: web, LUMEN_E2E_PICK_FILES: files.join('|'), LUMEN_E2E_PICK_DIR: proj }, stdio: 'ignore' });
let target;
for (let t = 0; t < 120 && !target; t++) { await wait(500); try { target = (await (await fetch('http://127.0.0.1:9223/json/list')).json()).find((p) => p.type === 'page'); } catch {} }
assert(target, 'the app did not open a debuggable window (was it built with the e2e TAURI_CONFIG?)');

let ws, id = 0;
const pending = new Map();
const problems = [];
ws = new WebSocket(target.webSocketDebuggerUrl);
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
  if (r.result.exceptionDetails) throw new Error(`${expression}\n  → ${r.result.exceptionDetails.exception?.description ?? 'eval failed'}`);
  return r.result.result.value;
};
const until = async (expr, ms = 6000) => { for (let t = 0; t < ms; t += 100) { if (await js(expr).catch(() => false)) return; await wait(100); } throw new Error(`timed out waiting for: ${expr}`); };
const shot = async (name) => { if (!shots) return; const r = await cdp('Page.captureScreenshot', { format: 'png' }); fs.writeFileSync(path.join(shots, name), Buffer.from(r.result.data, 'base64')); };
const invoke = (cmd, args = {}) => js(`window.__TAURI__.core.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`);
const settingsFile = () => JSON.parse(fs.readFileSync(path.join(dir, 'settings.json'), 'utf8'));
const convsFile = () => JSON.parse(fs.readFileSync(path.join(dir, 'conversations.json'), 'utf8')).conversations;
const typeChat = (text) => js(`(document.getElementById('input').value=${JSON.stringify(text)}, document.getElementById('input').dispatchEvent(new Event('input')), document.getElementById('composer').requestSubmit(), 1)`);
const idle = () => until(`!document.getElementById('send').classList.contains('stop') && !document.querySelector('.turn.pending')`, 8000);
const lastBody = () => calls.filter((c) => c.path.startsWith('/lo/') && c.body?.messages).at(-1)?.body;
const choose = async (model) => {
  await js(`(document.getElementById('model-btn').click(), 1)`);
  await until(`!!document.querySelector('#mp-list .mp-row')`);
  await js(`([...document.querySelectorAll('#mp-list .mp-row')].find((r) => r.querySelector('.m-name').textContent === ${JSON.stringify(model)}).click(), 1)`);
  await until(`!document.getElementById('model-menu').matches(':popover-open')`);
};
const menuClick = (label) => js(`(() => { const b = [...document.querySelectorAll('#row-menu button, #sort-menu button')].find((b) => b.textContent.trim() === ${JSON.stringify(label)}); if (!b) throw new Error('no menu item ' + ${JSON.stringify(label)}); b.click(); return 1; })()`);
const nameDialog = async (name) => {
  await until(`document.getElementById('name-dialog').open`);
  await js(`(document.getElementById('name-input').value = ${JSON.stringify(name)}, document.getElementById('name-ok').click(), 1)`);
  await until(`!document.getElementById('name-dialog').open`);
};

const results = [];
const step = async (name, fn) => { await fn(); results.push(name); console.log('  ok', name); };
let code = 0;
try {
  await until(`document.readyState === 'complete' && !!window.api && !!window.lumenSettings`, 20000);
  await wait(800);
  // A fresh install opens the first-run welcome; this test sets up its account directly instead.
  await js(`(document.querySelectorAll('dialog[open]').forEach((d) => d.close()), 1)`);

  await step('a keyless local account with one model that reads images and one not known to', async () => {
    const p = await invoke('preset_get', { id: 'ollama' });
    const m = (id, own = {}) => ({ id, alias: '', facts: {}, own, params: {} });
    Object.assign(p, { name: 'Local', label: 'Main', baseUrl: `${base}/lo/v1`, defaultModel: 'text-test',
      models: [m('text-test'), m('vision-test', { imageInput: { value: true, source: 'user' } })] });
    await invoke('provider_save', { provider: p, secret: {} });
    await js(`(window.dispatchEvent(new Event('lumen:settings-changed')), 1)`);
    await until(`document.getElementById('model-name').textContent.includes('text-test')`);
  });

  await step('attach: picker adds files as chips; an unsupported file is reported with a reason and Retry', async () => {
    await js(`(document.getElementById('attach-btn').click(), 1)`);
    await until(`document.querySelectorAll('#tray .att').length === 4`);
    const chips = await js(`[...document.querySelectorAll('#tray .att')].map((c) => [c.querySelector('.att-name').textContent, c.querySelector('.att-meta').textContent, c.classList.contains('bad'), !!c.querySelector('.att-btn')])`);
    assert.deepStrictEqual(chips.map((c) => c[0]), ['notes.md', 'table.csv', 'shot.png', 'blob.bin']);
    assert(chips[0][1].startsWith('Text · '), chips[0][1]);
    assert.deepStrictEqual(chips[3].slice(2), [true, true], 'blob.bin is marked bad with Retry');
    assert(/binary|not supported|can.t be read/i.test(chips[3][1]), chips[3][1]);
    await until(`!!document.querySelector('#tray .att-thumb img')`);
    assert(await js(`document.getElementById('tray').dataset.note.includes('images')`), 'image warning for a model not known to read images');
    await shot('ws-tray.png');
    // A bad file blocks sending until it is removed or retried.
    const n = calls.length;
    await typeChat('summarize');
    await until(`document.getElementById('error').textContent.includes('Remove or retry')`);
    assert.strictEqual(calls.length, n);
    await js(`(document.querySelector('#tray .att.bad .att-x').click(), 1)`);
    await until(`document.querySelectorAll('#tray .att').length === 3`);
  });

  await step('an image is refused, not silently dropped, for a model not known to read images', async () => {
    const n = calls.length;
    await typeChat('summarize these');
    await until(`document.getElementById('error').textContent.includes('isn’t known to read images') || document.getElementById('error').textContent.includes("isn't known to read images")`);
    await idle();
    assert.strictEqual(calls.length, n, 'nothing was sent');
    assert.strictEqual(await js(`document.getElementById('input').value`), 'summarize these');
    assert.strictEqual(await js(`document.querySelectorAll('#tray .att').length`), 3, 'the attachments stay in the composer');
    assert.strictEqual((await invoke('bootstrap')).conversations.length, 0);
  });

  await step('a model that reads images gets text files as file blocks and the image as image content', async () => {
    await choose('vision-test');
    await typeChat('summarize these');
    await idle();
    const body = lastBody();
    const user = body.messages.at(-1);
    assert(Array.isArray(user.content), 'content parts');
    const text = user.content.filter((c) => c.type === 'text').map((c) => c.text).join('');
    assert(text.includes('<file name="notes.md" type="Text">\n# Launch notes'), text);
    assert(text.includes('<file name="table.csv" type="Text">'), text);
    assert(text.trimEnd().endsWith('summarize these'));
    const img = user.content.find((c) => c.type === 'image_url');
    assert(img.image_url.url.startsWith('data:image/png;base64,'));
    assert(body.messages[0].role === 'system' && body.messages[0].content.startsWith('Text inside <file>'), 'the data rule leads the system prompt');
    assert.strictEqual(await js(`document.querySelectorAll('.turn.user .att').length`), 3);
    assert.strictEqual(await js(`document.querySelectorAll('#tray .att').length`), 0);
    const [c] = convsFile();
    assert.deepStrictEqual(c.messages[0].files.map((f) => f.name), ['notes.md', 'table.csv', 'shot.png']);
    for (const f of c.messages[0].files) assert(fs.existsSync(path.join(dir, 'files', f.id)), 'managed copy exists');
    assert(!JSON.stringify(settingsFile()).includes('Launch notes'), 'no file contents in settings');
    assert(!JSON.stringify(convsFile()).includes('Launch notes'), 'no file contents in the chat file');
  });

  await step('a workspace folder: status, exclusions, instruction file, retrieval with paths and lines', async () => {
    await js(`(document.getElementById('new-chat').click(), 1)`);
    await js(`(document.getElementById('ctx-btn').click(), 1)`);
    await until(`!!document.querySelector('#ctx-menu .ctx-btn2')`);
    await js(`([...document.querySelectorAll('#ctx-menu .ctx-btn2')].find((b) => b.textContent.includes('Add folder')).click(), 1)`);
    await until(`!!document.querySelector('#ctx-menu .ctx-folders li')`);
    const state = await js(`document.querySelector('#ctx-menu .ctx-fstate').textContent`);
    assert(/^4 files/.test(state), state);
    assert(/1 sensitive/.test(state) && /build or dependency/.test(state) && /\.gitignore/.test(state), state);
    assert(await js(`document.getElementById('ctx-menu').textContent.includes('shop/AGENTS.md')`));
    await shot('ws-context.png');
    await js(`(document.getElementById('ctx-menu').hidePopover(), 1)`);
    await choose('text-test');
    await typeChat('Where is refund_order handled?');
    await idle();
    const body = lastBody();
    const all = JSON.stringify(body);
    const user = body.messages.at(-1).content;
    assert(user.includes('<excerpt path="shop/src/payments.rs"'), user);
    assert(user.includes('4 | pub fn refund_order(id: u64)'), user);
    assert(user.includes('<project_file name="shop/AGENTS.md">\nUse tabs'), user);
    assert(!all.includes('e2e-secret-value') && !all.includes('.env'), 'sensitive file stays out');
    assert(!all.includes('node_modules') && !all.includes('ignored.txt'), 'excluded folders and .gitignore entries stay out');
    await until(`!!document.querySelector('.turn.assistant:last-child .sources')`);
    assert(await js(`document.querySelector('.turn.assistant:last-child .sources').textContent.includes('shop/src/payments.rs')`));
    const c = convsFile().find((x) => x.messages[0].parts[0].text.startsWith('Where'));
    assert.strictEqual(c.workspaces.length, 1);
    assert(c.messages[1].sources.some((s) => s.path === 'shop/src/payments.rs'));
  });

  await step('a project: instructions and default folders reach a chat; its extra folders never change the project', async () => {
    const [, pid] = await invoke('project_save', { project: { id: '', name: 'Shop', description: '', instructions: 'Answer as the shop team.', instructionFiles: true, folders: [] } });
    await invoke('project_add_folder', { id: pid });
    await js(`(window.dispatchEvent(new Event('lumen:settings-changed')), 1)`);
    await js(`(document.getElementById('new-chat').click(), 1)`);
    await js(`(document.getElementById('ctx-btn').click(), 1)`);
    await until(`!!document.querySelector('#ctx-menu select')`);
    await js(`(() => { const s = document.querySelector('#ctx-menu select'); s.value = ${JSON.stringify(pid)}; s.dispatchEvent(new Event('change')); return 1; })()`);
    await until(`document.getElementById('ctx-label').textContent.startsWith('Shop')`);
    await js(`(document.getElementById('ctx-menu').hidePopover(), 1)`);
    await typeChat('How does refund_order work?');
    await idle();
    const body = lastBody();
    assert(body.messages[0].content.includes('Project "Shop" instructions:\nAnswer as the shop team.'));
    assert(body.messages.at(-1).content.includes('<excerpt path="shop/src/payments.rs"'));
    const s = settingsFile();
    assert.strictEqual(s.projects[0].folders.length, 1);
    assert.strictEqual(s.version, 3);
  });

  await step('sidebar: new folder, move a chat, collapse, sort, rename and delete the folder', async () => {
    await js(`(document.getElementById('sort-btn').click(), 1)`);
    await until(`document.getElementById('sort-menu').matches(':popover-open')`);
    await menuClick('New folder…');
    await nameDialog('Work');
    await until(`!!document.querySelector('.folder .fname')`);
    const chatTitle = await js(`document.querySelector('.chat-list li:not(.none) .open').textContent`);
    await js(`(document.querySelector('.chat-list li:not(.none) .more').click(), 1)`);
    await until(`document.getElementById('row-menu').matches(':popover-open')`);
    await menuClick('Work');
    await until(`document.querySelector('.folder .count').textContent === '1'`);
    assert.strictEqual(await js(`document.querySelector('.folder .chat-list .open').textContent`), chatTitle);
    const fid = settingsFile().chatFolders[0].id;
    assert.strictEqual(convsFile().find((c) => c.title === chatTitle).folder, fid);
    await js(`(document.querySelector('.folder-toggle').click(), 1)`);
    await until(`document.querySelector('.folder-toggle').getAttribute('aria-expanded') === 'false'`);
    await until(`(window.api.bootstrap().then((b) => b.settings.collapsedFolders.length === 1))`);
    await js(`(document.getElementById('sort-btn').click(), 1)`);
    await until(`document.getElementById('sort-menu').matches(':popover-open')`);
    await menuClick('Name A–Z');
    await until(`window.api.bootstrap().then((b) => b.settings.chatSort === 'aToZ')`);
    const titles = await js(`[...document.querySelectorAll('#chats > .chat-list .open')].map((b) => b.textContent)`);
    assert.deepStrictEqual(titles, [...titles].sort((a, b) => a.localeCompare(b, undefined, { sensitivity: 'base', numeric: true })));
    await shot('ws-sidebar.png');
    await js(`(document.querySelector('.folder-head .more').click(), 1)`);
    await until(`document.getElementById('row-menu').matches(':popover-open')`);
    await menuClick('Rename');
    await nameDialog('Clients');
    await until(`document.querySelector('.folder .fname').textContent === 'Clients'`);
    await js(`(document.querySelector('.folder-head .more').click(), 1)`);
    await until(`document.getElementById('row-menu').matches(':popover-open')`);
    await menuClick('Delete folder');
    await until(`!document.querySelector('.folder')`);
    await until(`window.api.bootstrap().then((b) => b.conversations.every((c) => !c.folder))`);
    assert.deepStrictEqual(settingsFile().chatFolders, []);
    assert(convsFile().every((c) => !c.folder), 'chats moved to Unfiled');
  });

  await step('the original files and folder are unchanged', async () => {
    assert.deepStrictEqual(originals(), before);
  });

  await step('delete all data removes the managed copies', async () => {
    assert.strictEqual(await invoke('data_delete_all'), true);
    assert(!fs.existsSync(path.join(dir, 'files')));
  });
  assert.deepStrictEqual(problems, [], 'page errors');
  console.log(`WORKSPACE E2E OK (${results.length} checks)`);
} catch (e) {
  console.error('FAIL', e.message);
  if (problems.length) console.error('page errors:', problems);
  console.error('passed before the failure:', results.join(' | '));
  try { console.error('page state:', JSON.stringify(await js(`({ error: document.getElementById('error').textContent, turns: [...document.querySelectorAll('.turn')].map((t) => t.className + ': ' + t.textContent.slice(0, 80)) })`))); } catch {}
  try { await shot('ws-failure.png'); } catch {}
  try { await invoke('data_delete_all'); } catch {}
  code = 1;
}
try { ws.close(); } catch {}
await stopApp(app);
server.close();
fs.rmSync(dir, { recursive: true, force: true });
fs.rmSync(tmp, { recursive: true, force: true });
fs.rmSync(web, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
console.log(code ? 'WORKSPACE E2E FAILED' : 'WORKSPACE E2E PASSED');
process.exit(code);
