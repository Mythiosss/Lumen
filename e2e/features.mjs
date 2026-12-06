// End-to-end test for chat scrolling while a reply streams, sticky code-block headers and copy,
// experimental Memory and experimental Sub-agents: the real app (debug build) against the mock server's
// keyless local route. Windows only. Usage: node e2e/features.mjs <path to debug lumen.exe> [screenshot folder]
// Like run.mjs it refuses to run if Lumen data already exists, and deletes its own data when done.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import assert from 'node:assert';
import { spawn, spawnSync } from 'node:child_process';
import { startMock } from './mock.mjs';

const exe = process.argv[2];
const shots = process.argv[3];
assert(exe && fs.existsSync(exe), 'usage: node e2e/features.mjs <path to debug lumen.exe> [screenshot folder]');
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'lumen-e2e-data-'));
assert(!fs.existsSync(path.join(dir, 'settings.json')), `refusing to run: ${dir} already has Lumen settings`);

const { server, base, calls, release } = await startMock();
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const portOpen = () => fetch('http://127.0.0.1:9223/json/version').then(() => true, () => false);
const stopApp = async (child) => {
  spawnSync('taskkill', ['/PID', String(child.pid), '/T', '/F']);
  for (let t = 0; t < 100 && (await portOpen()); t++) await wait(100);
};
assert(!(await portOpen()), 'port 9223 is already in use; close other debug sessions first');
// Its own WebView2 profile too: a Lumen the person has open would otherwise absorb this window and its debug port.
const web = fs.mkdtempSync(path.join(os.tmpdir(), 'lumen-e2e-webview-'));
const app = spawn(exe, [], { env: { ...process.env, LUMEN_E2E_CONFIRM: 'yes', LUMEN_E2E_DATA_DIR: dir, WEBVIEW2_USER_DATA_FOLDER: web }, stdio: 'ignore' });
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
const typeChat = (text) => js(`(document.getElementById('input').value=${JSON.stringify(text)}, document.getElementById('input').dispatchEvent(new Event('input')), document.getElementById('composer').requestSubmit(), 1)`);
const idle = () => until(`!document.getElementById('send').classList.contains('stop') && !document.querySelector('.turn.pending')`, 20000);
const streaming = () => js(`document.getElementById('send').classList.contains('stop')`);
const gap = () => js(`(() => { const s = document.getElementById('scroll'); return s.scrollHeight - s.scrollTop - s.clientHeight; })()`);
const top = () => js(`document.getElementById('scroll').scrollTop`);
const jumpShown = () => js(`!document.getElementById('jump').hidden && getComputedStyle(document.getElementById('jump')).display !== 'none'`);
// A real mouse-wheel event over the chat, as a person scrolls.
const wheel = async (deltaY) => {
  const [x, y] = await js(`(() => { const r = document.getElementById('scroll').getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; })()`);
  await cdp('Input.dispatchMouseEvent', { type: 'mouseWheel', x, y, deltaX: 0, deltaY });
};
const lastBody = () => calls.filter((c) => c.path.startsWith('/lo/') && c.body?.messages).at(-1)?.body;
const settingsFile = () => JSON.parse(fs.readFileSync(path.join(dir, 'settings.json'), 'utf8'));
const convsFile = () => JSON.parse(fs.readFileSync(path.join(dir, 'conversations.json'), 'utf8')).conversations;

const results = [];
const step = async (name, fn) => { await fn(); results.push(name); console.log('  ok', name); };
let code = 0;
try {
  await until(`document.readyState === 'complete' && !!window.api && !!window.lumenSettings`, 20000);
  await wait(800);
  // A fresh install opens the first-run welcome; this test sets up its account directly instead.
  await invoke('settings_update', { patch: { general: { onboarding: 'skipped' } } });
  await js(`(document.querySelectorAll('dialog[open]').forEach((d) => d.close()), 1)`);

  await step('a keyless local account', async () => {
    const p = await invoke('preset_get', { id: 'ollama' });
    const m = (mid, own = {}) => ({ id: mid, alias: '', facts: {}, own, params: {} });
    Object.assign(p, { name: 'Local', label: 'Main', baseUrl: `${base}/lo/v1`, defaultModel: 'text-test',
      models: [m('text-test'), m('vision-test')] });
    await invoke('provider_save', { provider: p, secret: {} });
    await js(`(window.dispatchEvent(new Event('lumen:settings-changed')), 1)`);
    await until(`document.getElementById('model-name').textContent.includes('text-test')`);
  });

  // ---- Stage B: scrolling ----

  await step('a short reply is followed to the end and shows no jump control', async () => {
    await typeChat('hello');
    await idle();
    assert((await gap()) <= 1, `gap ${await gap()}`);
    assert(!(await jumpShown()));
  });

  await step('a long streamed reply is followed while the reader stays at the end', async () => {
    await typeChat('long please');
    await until(`document.getElementById('scroll').scrollHeight > document.getElementById('scroll').clientHeight * 1.5`, 10000);
    assert(await streaming(), 'still streaming');
    for (let i = 0; i < 5; i++) { await wait(150); assert((await gap()) <= 40, `fell behind: gap ${await gap()}`); }
  });

  await step('scrolling up during the stream keeps the reading position and offers Jump to latest', async () => {
    await wheel(-600);
    await wait(400);
    const at = await top();
    const h = await js(`document.getElementById('scroll').scrollHeight`);
    await wait(1200);
    assert(await streaming(), 'still streaming');
    assert(await js(`document.getElementById('scroll').scrollHeight`) > h, 'content kept growing');
    assert(Math.abs((await top()) - at) <= 1, `moved from ${at} to ${await top()}`);
    assert(await jumpShown(), 'jump control shown');
    await shot('f-scrolled-up.png');
  });

  await step('scrolling back to the end resumes following and hides the control', async () => {
    await wheel(100000);
    await wait(500);
    assert(await streaming(), 'still streaming');
    for (let i = 0; i < 4; i++) { await wait(200); assert((await gap()) <= 40, `not following: gap ${await gap()}`); }
    assert(!(await jumpShown()));
  });

  await step('Jump to latest returns to the newest line', async () => {
    await wheel(-800);
    await until(`!document.getElementById('jump').hidden`);
    await js(`(document.getElementById('jump').click(), 1)`);
    await wait(300);
    assert((await gap()) <= 40);
    assert(!(await jumpShown()));
    await idle();
    assert((await gap()) <= 1, 'ends at the bottom');
  });

  await step('the code block header sticks inside its own block and leaves with it', async () => {
    const fig = `document.querySelector('.turn.assistant:last-child figure.code')`;
    // Put the middle of the block at the top of the chat.
    await js(`(() => { const s = document.getElementById('scroll'); const f = ${fig}; s.scrollTop += f.getBoundingClientRect().top - s.getBoundingClientRect().top + f.offsetHeight / 2; return 1; })()`);
    await wait(200);
    const r = await js(`(() => { const s = document.getElementById('scroll').getBoundingClientRect(); const f = ${fig}; const h = f.querySelector('.code-head').getBoundingClientRect(); const b = f.querySelector('.copy-code').getBoundingClientRect(); const hit = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2); return { headTop: h.top, boxTop: s.top, figTop: f.getBoundingClientRect().top, hit: !!hit?.closest('.copy-code') }; })()`);
    assert(r.figTop < r.boxTop - 100, 'block starts above the view');
    assert(Math.abs(r.headTop - r.boxTop) <= 1, `header at ${r.headTop}, view top ${r.boxTop}`);
    assert(r.hit, 'Copy button is on top and clickable');
    await shot('f-sticky.png');
    // Past the block: the header stays inside it.
    await js(`(() => { const s = document.getElementById('scroll'); const f = ${fig}; s.scrollTop += f.getBoundingClientRect().bottom - s.getBoundingClientRect().top - 10; return 1; })()`);
    await wait(200);
    const r2 = await js(`(() => { const f = ${fig}.getBoundingClientRect(); const h = ${fig}.querySelector('.code-head').getBoundingClientRect(); return { hb: h.bottom, fb: f.bottom, ht: h.top, ft: f.top }; })()`);
    assert(r2.hb <= r2.fb + 0.5 && r2.ht >= r2.ft - 0.5, JSON.stringify(r2));
  });

  await step('Copy takes the whole block with its whitespace, and a failure is reported', async () => {
    await js(`(window.__copied = null, navigator.clipboard.writeText = async (t) => { window.__copied = t; }, 1)`);
    await js(`(document.querySelector('.turn.assistant:last-child .copy-code').click(), 1)`);
    await until(`window.__copied !== null`);
    const t = await js(`window.__copied`);
    const lines = t.split('\n');
    assert(lines[0] === 'def main():' && lines.length >= 121, `${lines.length} lines`);
    assert(lines.includes('    line_119 = compute(119)  # keep   spacing'), 'last line with spacing');
    assert(await js(`document.querySelector('.turn.assistant:last-child .copy-code').textContent.trim() === 'Copied'`));
    assert(await js(`document.getElementById('announce').textContent === 'Copied to clipboard'`));
    await js(`(navigator.clipboard.writeText = async () => { throw new Error('denied'); }, 1)`);
    await wait(1700);
    await js(`(document.querySelector('.turn.assistant:last-child .copy-code').click(), 1)`);
    await until(`document.querySelector('.turn.assistant:last-child .copy-code').textContent.trim() === 'Copy failed'`);
  });

  await step('a narrow window keeps the sticky header and the jump control usable', async () => {
    await cdp('Emulation.setDeviceMetricsOverride', { width: 640, height: 600, deviceScaleFactor: 1, mobile: false });
    await wait(300);
    await wheel(-1500);
    await until(`!document.getElementById('jump').hidden`);
    const j = await js(`(() => { const r = document.getElementById('jump').getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth; })()`);
    assert(j, 'jump control inside the window');
    await shot('f-narrow.png');
    await cdp('Emulation.clearDeviceMetricsOverride');
    await js(`(document.getElementById('jump').click(), 1)`);
  });

  await step('sending a new message jumps to it even when scrolled up', async () => {
    await wheel(-2000);
    await until(`!document.getElementById('jump').hidden`);
    await typeChat('hello again');
    await wait(150);
    assert((await gap()) <= 40);
    await idle();
    assert((await gap()) <= 1);
  });

  // ---- Stage C: experimental Memory ----

  const chatBodies = () => calls.filter((c) => c.path.startsWith('/lo/') && c.body?.messages);
  const userText = (b) => JSON.stringify(b.messages.at(-1));
  const system = (b) => (b.messages[0]?.role === 'system' ? String(b.messages[0].content) : '');
  const fresh = async () => { await js(`(document.getElementById('new-chat').click(), 1)`); await until(`document.getElementById('main').classList.contains('empty')`); };
  const settings = (patch) => invoke('settings_update', { patch }).then(() => js(`(window.dispatchEvent(new Event('lumen:settings-changed')), 1)`));

  await step('Memory and Sub-agents are off by default, and a reply has no Save to memory action', async () => {
    const x = settingsFile().experimental;
    assert.strictEqual(x.memory.enabled, false);
    assert.strictEqual(x.subagents.enabled, false);
    assert(!(await js(`!!document.querySelector('.turn.assistant .remember')`)));
  });

  await step('Settings → Experimental turns Memory on and saves a note; a key is refused', async () => {
    await js(`(window.lumenSettings.open('experimental'), 1)`);
    await until(`!!document.getElementById('x-mem')`);
    await js(`(document.getElementById('x-mem').click(), 1)`);
    for (let t = 0; t < 50 && !settingsFile().experimental.memory.enabled; t++) await wait(100);
    assert(settingsFile().experimental.memory.enabled, 'saved');
    const note = async (text) => js(`(() => { const t = document.getElementById('x-new'); t.value = ${JSON.stringify(text)}; t.dispatchEvent(new Event('input')); t.closest('form').requestSubmit(); return 1; })()`);
    await note('Deployments go through the staging cluster named heron.');
    await until(`[...document.querySelectorAll('.x-text')].some((p) => p.textContent.includes('heron'))`);
    await note('password: hunter22');
    await until(`/never stores credentials/.test(document.querySelector('dialog.settings [role=alert]')?.textContent || '')`);
    assert(!JSON.stringify(await invoke('memory_list')).includes('hunter22'));
    await shot('f-experimental.png');
    await js(`(document.querySelector('dialog.settings').close(), 1)`);
  });

  let shopId;
  await step('a relevant note is sent as marked background; an unrelated message carries none', async () => {
    await fresh();
    await typeChat('How do deployments reach the heron cluster?');
    await idle();
    const b = lastBody();
    assert(userText(b).includes('<memory scope=\\"global\\">Deployments go through the staging cluster named heron.</memory>'), userText(b));
    assert(system(b).includes('notes the user saved earlier'), 'memory rule leads the system prompt');
    await until(`/Used 1 memory note/.test(document.querySelector('.turn.assistant:last-child .memories summary')?.textContent || '')`);
    await typeChat('Tell me a joke about cats');
    await idle();
    assert(!userText(lastBody()).includes('<memory'), 'nothing weakly related is sent');
    const list = await invoke('memory_list');
    assert.strictEqual(list.find((m) => m.text.includes('heron')).used, 1, 'use is counted once');
  });

  await step('a project note reaches only that project’s chats', async () => {
    const [, id] = await invoke('project_save', { project: { id: '', name: 'Shop', description: '', instructions: '', instructionFiles: true, folders: [] } });
    shopId = id;
    await invoke('memory_save', { memory: { id: '', scope: 'project', project: id, text: 'The shop database is Postgres 16.', always: false, created: 0, updated: 0, used: 0, lastUsed: 0 } });
    await fresh();
    await typeChat('Which database version does the shop use?');
    await idle();
    assert(!userText(lastBody()).includes('Postgres'), 'not in a chat outside the project');
    const conv = convsFile()[0].id;
    await invoke('chat_update', { id: conv, patch: { project: id } });
    await js(`(window.dispatchEvent(new Event('lumen:settings-changed')), 1)`);
    await typeChat('Which database version does the shop use?');
    await idle();
    assert(userText(lastBody()).includes('<memory scope=\\"project\\">The shop database is Postgres 16.</memory>'));
  });

  await step('Save to memory from a reply asks first, then stores the edited note', async () => {
    await until(`!!document.querySelector('.turn.assistant:last-child .remember')`);
    await js(`(document.querySelector('.turn.assistant:last-child .remember').click(), 1)`);
    await until(`document.getElementById('mem-dialog').open`);
    assert(await js(`[...document.getElementById('mem-scope').options].some((o) => o.textContent.includes('Shop'))`));
    await js(`(document.getElementById('mem-text').value = 'Shop releases happen on Fridays.', document.getElementById('mem-ok').click(), 1)`);
    await until(`!document.getElementById('mem-dialog').open`);
    const saved = (await invoke('memory_list')).find((m) => m.text === 'Shop releases happen on Fridays.');
    assert(saved && saved.scope === 'project' && saved.project === shopId);
  });

  await step('turning Memory off stops it at once; deleting the project deletes its notes', async () => {
    await settings({ experimental: { memory: { enabled: false } } });
    await typeChat('How do deployments reach the heron cluster?');
    await idle();
    assert(!userText(lastBody()).includes('<memory'));
    assert(!system(lastBody()).includes('notes the user saved earlier'));
    await invoke('project_delete', { id: shopId });
    assert(!(await invoke('memory_list')).some((m) => m.scope === 'project'), 'project notes removed');
  });

  // ---- Stage D: experimental Sub-agents ----

  const subCalls = () => chatBodies().filter((b) => system(b.body).startsWith('You are a sub-agent'));
  const toolsFact = (on) => js(`(async () => {
    const p = (await window.__TAURI__.core.invoke('bootstrap')).settings.providers[0];
    p.models = p.models.map((m) => m.id === 'text-test' ? { ...m, own: { ...m.own, tools: ${on ? "{ value: true, source: 'user' }" : 'undefined'} } } : m);
    await window.__TAURI__.core.invoke('provider_save', { provider: p, secret: {} });
    window.dispatchEvent(new Event('lumen:settings-changed'));
    return 1;
  })()`);

  await step('Sub-agents off: no tool is offered even to a model that calls tools', async () => {
    await toolsFact(true);
    await fresh();
    await typeChat('delegate please x1');
    await idle();
    assert.strictEqual(lastBody().tools, undefined);
    assert.strictEqual(subCalls().length, 0);
  });

  await step('Sub-agents on: one bounded, isolated delegation with visible status, result and reported usage', async () => {
    await settings({ experimental: { subagents: { enabled: true, maxPerReply: 2, maxConcurrent: 2 } } });
    await typeChat('delegate please x1');
    await idle();
    const subs = subCalls();
    assert.strictEqual(subs.length, 1);
    const s = subs[0].body;
    assert.strictEqual(s.tools, undefined, 'a sub-agent gets no tools, so it cannot delegate');
    assert.strictEqual(s.messages.length, 2, 'only its own system prompt and the task: no chat history');
    assert(!JSON.stringify(s).includes('delegate please'), 'the user message is not passed on');
    assert(JSON.stringify(s).includes('fn part_1() {}'), 'the context the primary model wrote is');
    assert.strictEqual(s.max_tokens, 1500, 'per-agent output cap');
    const final = lastBody();
    assert(final.tools?.length === 1 && final.messages.at(-1).role === 'tool');
    await until(`/Final answer using: Sub-agent finding/.test(document.querySelector('.turn.assistant:last-child .md')?.textContent || '')`);
    assert(await js(`document.querySelector('.turn.assistant:last-child .agent .a-state').textContent === 'Done'`));
    assert(await js(`/21 in, 6 out \\(reported/.test(document.querySelector('.turn.assistant:last-child .agent dl').textContent)`));
    const saved = convsFile()[0].messages.at(-1);
    assert.strictEqual(saved.agents[0].state, 'completed');
    assert(!saved.parts.some((p) => p.type !== 'text'), 'tool calls and results are not kept in the chat');
    await shot('f-subagents.png');
  });

  await step('the per-reply limit refuses the third task and tells the model', async () => {
    const before = subCalls().length;
    await typeChat('delegate please x3');
    await idle();
    assert.strictEqual(subCalls().length - before, 2);
    const runs = convsFile()[0].messages.at(-1).agents;
    assert.deepStrictEqual(runs.map((r) => r.state), ['completed', 'completed', 'refused']);
    assert(lastBody().messages.some((m) => m.role === 'tool' && /limit of 2/.test(m.content)));
  });

  await step('a model not known to call tools is not offered delegation', async () => {
    await toolsFact(false);
    await typeChat('delegate please x1');
    await idle();
    assert.strictEqual(lastBody().tools, undefined);
    await toolsFact(true);
  });

  await step('Stop cancels a running sub-agent and keeps the saved chat unchanged', async () => {
    const n = convsFile()[0].messages.length;
    await typeChat('delegate slow');
    await until(`document.querySelector('.turn.pending .agent .a-state')?.textContent === 'Running'`, 8000);
    await js(`(document.getElementById('composer').requestSubmit(), 1)`);
    await idle();
    assert.strictEqual(convsFile()[0].messages.length, n);
  });

  await step('a sub-agent account that is gone fails clearly and no other account is used', async () => {
    await settings({ experimental: { subagents: { model: { provider: 'gone', model: 'x' } } } });
    const before = subCalls().length;
    await typeChat('delegate please x1');
    await idle();
    assert.strictEqual(subCalls().length, before, 'no request to any other account');
    const run = convsFile()[0].messages.at(-1).agents[0];
    assert.strictEqual(run.state, 'failed');
    assert(/missing or turned off/.test(run.error));
  });

  assert.deepStrictEqual(problems, [], `page errors: ${problems.join('\n')}`);
  console.log(`\nfeatures e2e: ${results.length} checks passed`);
} catch (e) {
  code = 1;
  console.error('\nFAILED:', e.message);
  await shot('f-failure.png').catch(() => {});
} finally {
  ws.close();
  await stopApp(app);
  server.close();
  fs.rmSync(dir, { recursive: true, force: true });
  fs.rmSync(web, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
}
process.exit(code);
