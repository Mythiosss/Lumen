import { actionFor } from '../lib/shortcuts.ts';
import { modelLabel, replyTag } from '../lib/models.ts';
import * as pickerData from '../lib/picker.ts';
import * as facts from '../lib/facts.ts';
import { applyAppearance } from '../lib/appearance.ts';
import { follower } from '../lib/follow.ts';
import { shouldShow as showWelcome } from '../lib/welcome.ts';
import { sections, SORTS, uniqueName, fileSize } from '../lib/organize.ts';

const $ = (id) => document.getElementById(id);

// Everything here comes from Rust (bootstrap and command results). No key value is ever in it.
let S = { settings: { providers: [], defaultModel: {}, recent: [], prompts: {} }, conversations: [], credentials: {}, presets: [], protocols: [] };
let current = null; // id of the open conversation
let live = null;    // the reply being streamed: { convId, userEl, el, md, buf, title }
let pick = null;    // the model chosen for a new chat: { provider, model }
let modelWarning = false; // the error line is showing "this chat's model can't be used"
// A new chat's project, sidebar folder and workspace folder ids, chosen before its first message.
let draft = { project: '', folder: '', dirs: [] };
// Composer attachments per chat ('' is the new chat): { key, file?, name, error?, retry?, busy? }.
const trays = new Map();
const previews = new Map();
const KIND = { text: 'Text', image: 'Image', pdf: 'PDF', docx: 'Word', xlsx: 'Excel', pptx: 'PowerPoint' };

const icon = (name, cls = 'i') => `<svg class="${cls}"><use href="#i-${name}"/></svg>`;
const conv = () => S.conversations.find((c) => c.id === current);
const textOf = (parts = []) => parts.filter((p) => p.type === 'text').map((p) => p.text).join('');
const providerOf = (id) => S.settings.providers.find((p) => p.id === id);

// Remote images would load from servers the model chose, a way to leak chat content (the CSP blocks
// them too). Strip their src here, then show them as links in setMarkdown.
DOMPurify.addHook('afterSanitizeAttributes', (node) => {
  const src = node.nodeName === 'IMG' ? node.getAttribute('src') || '' : 'data:';
  if (src.startsWith('data:')) return;
  node.removeAttribute('src');
  node.removeAttribute('srcset');
  node.setAttribute('data-remote', src);
});
const md = (s) => DOMPurify.sanitize(marked.parse(s));

function greet() {
  const h = new Date().getHours();
  $('greeting').textContent = h < 5 ? 'Up late?' : h < 12 ? 'Good morning' : h < 18 ? 'Good afternoon' : 'Good evening';
}

/* Models */

const sameRef = (a, b) => a?.provider === b?.provider && a?.model === b?.model;

// The open chat's model and account, or the one chosen for a new chat. A chat with an account keeps it,
// even with no model chosen yet: it never falls back to another account.
function selected() {
  const c = conv();
  if (c?.provider) return { provider: c.provider, model: c.model || '' };
  if (pick) return pick;
  const g = S.settings.general || {};
  return (g.newChatModel === 'last' && S.settings.recent?.[0]) || S.settings.defaultModel;
}

/* Model picker: services, their accounts, their models. Search appears once there is enough to search. */

const SEARCH_FROM = 9; // entries; below this the whole list fits at a glance
const pickerEntries = () => pickerData.entries(S.settings.providers, S.presets, S.credentials);

function renderModels() {
  const sel = selected();
  const label = modelLabel(sel, S.settings.providers);
  const p = providerOf(sel?.provider);
  // The button always says which account is used when the service has more than one.
  const shared = p && pickerData.accountsIn(S.settings.providers, pickerData.serviceKey(p)) > 1;
  const name = $('model-name');
  name.replaceChildren();
  if (!label.available) name.append(span('mn', 'Choose a model'));
  else {
    name.append(span('mn', label.name));
    if (shared && p.label) name.append(span('ma', p.label));
  }
  $('model-btn').title = !label.name ? '' : label.available ? `${label.name} · ${label.note}` : `${label.name}: ${label.note}`;
  $('model-btn').setAttribute('aria-label', label.available ? `Model: ${label.name}, ${label.note}. Change model` : 'Choose a model');
  if ($('model-menu').matches(':popover-open')) renderPicker(false);
}

function span(cls, text) {
  const s = document.createElement('span');
  s.className = cls;
  s.textContent = text;
  return s;
}

function row(e, sel, desc) {
  const b = document.createElement('button');
  b.type = 'button'; // the picker sits inside the composer form: a row must never send the draft
  b.className = 'mp-row';
  b.setAttribute('role', 'menuitemradio');
  b.setAttribute('aria-checked', String(sameRef(e, sel)));
  b.dataset.provider = e.provider;
  b.dataset.model = e.model;
  b.innerHTML = `<span class="m-text"><span class="m-name"></span><span class="m-desc"></span></span>${icon('check')}`;
  b.querySelector('.m-name').textContent = e.name;
  b.querySelector('.m-name').title = e.model;
  b.querySelector('.m-desc').textContent = desc;
  if (e.facts) b.setAttribute('aria-description', factText(e.facts).join(' '));
  if (e.problem) b.classList.add('warn');
  b.onclick = () => chooseModel({ provider: e.provider, model: e.model });
  return b;
}
// Every fact of a model with where it came from, for the details line and screen readers.
function factText(f) {
  const lines = facts.summary(f);
  return [lines.known, ...lines.sources];
}
let shown = []; // the entries the open picker was built from
// The details line under the list follows the focused or hovered row; it stays hidden otherwise.
function showDetail(rowEl) {
  const d = $('model-menu').querySelector('.mp-detail');
  const e = rowEl && shown.find((x) => x.provider === rowEl.dataset.provider && x.model === rowEl.dataset.model);
  d.hidden = !e;
  if (!e) return;
  const [values, ...sources] = factText(e.facts);
  d.replaceChildren(span('mp-dv', values), ...sources.map((t) => span('mp-ds', t)));
}
const desc = (e) => e.problem || [e.name !== e.model ? e.model : '', facts.hint(e.facts)].filter(Boolean).join(' · ');
const head = (cls, text) => { const d = span(cls, text); d.setAttribute('role', 'presentation'); return d; };

// Builds the menu. `fresh` (on open) also resets the search box.
function renderPicker(fresh) {
  const menu = $('model-menu');
  const sel = selected();
  const all = (shown = pickerEntries());
  let search = menu.querySelector('.mp-search');
  if (fresh || !menu.querySelector('.mp-list')) {
    menu.replaceChildren();
    search = null;
    if (all.length >= SEARCH_FROM) {
      search = document.createElement('input');
      search.type = 'search';
      search.className = 'mp-search';
      search.placeholder = 'Search models or accounts';
      search.setAttribute('aria-label', 'Search models or accounts');
      search.setAttribute('aria-controls', 'mp-list');
      search.oninput = () => { renderPicker(false); menu.querySelector('.mp-list').scrollTop = 0; };
      menu.append(search);
    }
    const list = document.createElement('div');
    list.id = 'mp-list';
    list.className = 'mp-list';
    list.setAttribute('role', 'menu');
    list.setAttribute('aria-label', 'Models');
    menu.append(list);
    const detail = document.createElement('div');
    detail.className = 'mp-detail';
    detail.hidden = true;
    detail.setAttribute('aria-hidden', 'true'); // rows carry the same text as their description
    menu.append(detail);
    list.addEventListener('focusin', (ev) => showDetail(ev.target.closest('.mp-row')));
    list.addEventListener('mouseover', (ev) => { const r = ev.target.closest('.mp-row'); if (r) showDetail(r); });
    const manage = document.createElement('button');
    manage.type = 'button';
    manage.className = 'mp-manage';
    manage.textContent = all.length ? 'Manage models and accounts' : 'Add a connection';
    manage.onclick = () => { menu.hidePopover(); openSettings(all.length ? 'models' : 'providers'); };
    menu.append(manage);
  }
  const q = search?.value.trim() || '';
  const found = pickerData.search(all, q);
  const out = [];
  if (!all.length) out.push(head('mp-empty', 'No models yet. Add a connection to start.'));
  else if (!found.length) out.push(head('mp-empty', `No model or account matches “${q}”.`));
  // The chat's own model when its account no longer lists it: shown, never swapped for another.
  const p = providerOf(sel?.provider);
  if (!q && sel?.model && p?.enabled && !all.some((e) => sameRef(e, sel))) {
    out.push(head('mp-h', 'This chat'));
    const e = { provider: p.id, model: sel.model, name: sel.model, problem: 'not listed' };
    out.push(row(e, sel, `Not in ${p.label || p.name}'s model list`));
  }
  if (!q && all.length >= SEARCH_FROM) {
    const recent = pickerData.recent(S.settings.recent || [], all);
    if (recent.length) {
      out.push(head('mp-h', 'Recent'));
      for (const e of recent) out.push(row(e, sel, e.problem || [`${e.serviceName} · ${e.account}`, facts.hint(e.facts)].filter(Boolean).join(' · ')));
    }
  }
  for (const g of pickerData.group(found)) {
    out.push(head('mp-h', g.name));
    const many = pickerData.accountsIn(S.settings.providers, g.key) > 1;
    for (const a of g.accounts) {
      if (many) out.push(head('mp-acct', a.label));
      for (const e of a.entries) out.push(row(e, sel, desc(e)));
    }
  }
  menu.querySelector('.mp-list').replaceChildren(...out);
}

$('model-menu').addEventListener('toggle', (e) => {
  if (e.newState !== 'open') {
    // Back to typing, unless the user clicked somewhere else on purpose.
    if (!document.activeElement || document.activeElement === document.body || $('model-menu').contains(document.activeElement)) $('input').focus();
    return;
  }
  renderPicker(true);
  const menu = $('model-menu');
  const checked = menu.querySelector('.mp-row[aria-checked="true"]');
  checked?.scrollIntoView({ block: 'nearest' });
  (menu.querySelector('.mp-search') || checked || menu.querySelector('.mp-row'))?.focus();
});

$('model-menu').addEventListener('keydown', (e) => {
  const menu = $('model-menu');
  const rows = [...menu.querySelectorAll('.mp-row')];
  const search = menu.querySelector('.mp-search');
  const at = rows.indexOf(document.activeElement);
  const go = (i) => { e.preventDefault(); rows[i]?.focus(); rows[i]?.scrollIntoView({ block: 'nearest' }); };
  // A search box would use Escape to clear itself; here Escape always closes the picker.
  if (e.key === 'Escape') { e.preventDefault(); menu.hidePopover(); }
  else if (e.key === 'ArrowDown') go(at < 0 ? 0 : Math.min(at + 1, rows.length - 1));
  else if (e.key === 'ArrowUp') { if (at <= 0 && search) { e.preventDefault(); search.focus(); } else go(Math.max(at - 1, 0)); }
  else if (e.key === 'Home' && at >= 0) go(0);
  else if (e.key === 'End' && at >= 0) go(rows.length - 1);
  else if (e.key === 'Enter' && document.activeElement === search && rows.length) { e.preventDefault(); rows[0].click(); }
  // Typing on a row goes to the search box.
  else if (search && at >= 0 && e.key.length === 1 && !e.ctrlKey && !e.altKey && !e.metaKey) search.focus();
});

async function chooseModel(ref) {
  $('model-menu').hidePopover();
  const c = conv();
  try {
    // Changing a chat's account or model is always this explicit choice; nothing else changes it.
    if (c) Object.assign(c, await window.api.updateChat(c.id, ref));
    else {
      pick = ref;
      S.settings = await window.api.updateSettings({ defaultModel: ref });
    }
  } catch (e) { showError(String(e)); }
  renderModels();
  renderTray();
  $('input').focus();
}

/* Sidebar */

const folders = () => S.settings.chatFolders || [];

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text != null) e.textContent = text;
  return e;
}

function chatRow(c) {
  const li = el('li', c.id === current ? 'active' : '');
  const open = el('button', 'open', c.title || 'Untitled');
  open.title = c.title || 'Untitled';
  if (c.id === current) open.setAttribute('aria-current', 'page');
  open.onclick = () => openChat(c.id);
  const more = el('button', 'more icon-btn');
  more.innerHTML = icon('more');
  more.setAttribute('aria-label', `Options for “${c.title || 'Untitled'}”`);
  more.setAttribute('aria-haspopup', 'menu');
  more.onclick = () => openMenu($('row-menu'), more, chatMenu(c));
  li.append(open, more);
  return li;
}

function renderSidebar() {
  const q = $('search').value.trim();
  const secs = sections(S.conversations, folders(), S.settings.chatSort || 'updated', S.settings.collapsedFolders || [], q);
  const out = [];
  for (const s of secs) {
    const list = el('ul', 'chat-list');
    list.append(...s.chats.map(chatRow));
    if (s.folder) {
      const f = s.folder;
      const box = el('div', 'folder' + (s.collapsed ? ' closed' : ''));
      const head = el('div', 'folder-head');
      const toggle = el('button', 'folder-toggle');
      toggle.setAttribute('aria-expanded', String(!s.collapsed));
      toggle.innerHTML = `${icon('chevron', 'i sm chev')}${icon('folder')}`;
      toggle.append(el('span', 'fname', f.name), el('span', 'count', String(s.chats.length)));
      toggle.title = f.name;
      toggle.onclick = () => setFolderCollapsed(f.id, !s.collapsed);
      const more = el('button', 'more icon-btn');
      more.innerHTML = icon('more');
      more.setAttribute('aria-label', `Options for folder “${f.name}”`);
      more.setAttribute('aria-haspopup', 'menu');
      more.onclick = () => openMenu($('row-menu'), more, folderMenu(f));
      head.append(toggle, more);
      list.hidden = s.collapsed;
      if (!s.chats.length && !s.collapsed) list.append(el('li', 'none', 'No chats in this folder.'));
      list.setAttribute('aria-label', f.name);
      box.append(head, list);
      out.push(box);
    } else {
      if (folders().length && s.chats.length) out.push(el('div', 'unfiled-label', 'Unfiled'));
      if (s.chats.length) out.push(list);
    }
  }
  if (!S.conversations.length || (q && secs.every((s) => !s.chats.length))) {
    out.push(el('p', 'none', q ? 'No chats match your search.' : 'Your chats will show up here.'));
  }
  $('chats').replaceChildren(...out);
  const ready = S.settings.providers.filter((p) => p.enabled && (S.credentials[p.id]?.hasKey || p.auth?.kind === 'none'));
  $('key-state').textContent = ready.length ? '' : 'Add a connection';
  $('open-settings').classList.toggle('warn', !ready.length);
}

function setCollapsed(collapsed, remember = true) {
  document.body.classList.toggle('side-collapsed', collapsed);
  $('toggle-side').setAttribute('aria-expanded', String(!collapsed));
  $('toggle-side').setAttribute('aria-label', collapsed ? 'Expand sidebar' : 'Collapse sidebar');
  if (remember) window.api.updateSettings({ sidebarCollapsed: collapsed }).then((s) => (S.settings = s), () => {});
}

/* Sidebar menus and chat folders */

let menuAnchor = null;

// items: { label, icon?, run, checked?, danger? } | { heading } | '-'
function openMenu(menu, anchor, items) {
  // A click on the opener while its menu was open closes it (light dismiss); don't reopen it.
  if (anchor.dismissing) { anchor.dismissing = false; return; }
  menu.replaceChildren(...items.map((it) => {
    if (it === '-') return el('hr');
    if (it.heading) { const h = el('div', 'menu-h', it.heading); h.setAttribute('role', 'presentation'); return h; }
    const b = el('button');
    b.type = 'button';
    b.setAttribute('role', it.checked == null ? 'menuitem' : 'menuitemradio');
    if (it.checked != null) b.setAttribute('aria-checked', String(it.checked));
    if (it.danger) b.classList.add('danger');
    b.innerHTML = it.checked != null ? icon('check', 'i tick') : it.icon ? icon(it.icon) : '';
    b.append(el('span', 'mlabel', it.label));
    b.onclick = () => { menu.hidePopover(); it.run(); };
    return b;
  }));
  menuAnchor = anchor;
  if (!menu.matches(':popover-open')) menu.showPopover();
  const r = anchor.getBoundingClientRect();
  const w = menu.offsetWidth, h = menu.offsetHeight;
  menu.style.left = `${Math.max(8, Math.min(r.left, innerWidth - w - 8))}px`;
  menu.style.top = `${r.bottom + h + 4 > innerHeight ? Math.max(8, r.top - h - 4) : r.bottom + 4}px`;
  (menu.querySelector('[aria-checked="true"]') || menu.querySelector('button'))?.focus();
}

document.addEventListener('pointerdown', (e) => {
  const open = [$('row-menu'), $('sort-menu')].some((m) => m.matches(':popover-open'));
  if (menuAnchor) menuAnchor.dismissing = open && menuAnchor.contains(e.target);
}, true);
for (const m of [$('row-menu'), $('sort-menu')]) {
  m.addEventListener('keydown', (e) => {
    const btns = [...m.querySelectorAll('button')];
    const i = btns.indexOf(document.activeElement);
    const go = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: btns.length - 1 }[e.key];
    if (go == null || !btns.length) return;
    e.preventDefault();
    btns[(go + btns.length) % btns.length].focus();
  });
  m.addEventListener('toggle', (e) => {
    // Give focus back to the button that opened the menu, unless an action moved it (a dialog).
    if (e.newState === 'closed' && (document.activeElement === document.body || m.contains(document.activeElement))) menuAnchor?.focus();
  });
}

function askName(title, label, value = '', ok = 'Save') {
  const d = $('name-dialog');
  $('name-title').textContent = title;
  $('name-label').textContent = label;
  $('name-input').value = value;
  $('name-ok').textContent = ok;
  d.returnValue = '';
  d.showModal();
  $('name-input').select();
  return new Promise((resolve) => {
    d.addEventListener('close', () => resolve(d.returnValue === 'ok' ? $('name-input').value.trim() || null : null), { once: true });
  });
}
$('name-cancel').onclick = () => $('name-dialog').close();
$('name-form').addEventListener('submit', (e) => { e.preventDefault(); $('name-dialog').close('ok'); });

async function saveSettings(patch) {
  try { S.settings = await window.api.updateSettings(patch); return true; } catch (e) { showError(String(e)); return false; }
}

function setFolderCollapsed(id, collapsed) {
  const now = (S.settings.collapsedFolders || []).filter((x) => x !== id);
  if (collapsed) now.push(id);
  S.settings.collapsedFolders = now;
  renderSidebar();
  saveSettings({ collapsedFolders: now }).then(renderSidebar);
}

async function newFolder() {
  const name = await askName('New folder', 'Folder name', '', 'Create folder');
  if (!name) return null;
  const f = { id: crypto.randomUUID(), name: uniqueName(name, folders().map((x) => x.name)) };
  if (!(await saveSettings({ chatFolders: [...folders(), f] }))) return null;
  renderSidebar();
  return f.id;
}

async function renameFolder(f) {
  const name = await askName('Rename folder', 'Folder name', f.name);
  if (!name || name === f.name) return;
  const others = folders().filter((x) => x.id !== f.id).map((x) => x.name);
  await saveSettings({ chatFolders: folders().map((x) => (x.id === f.id ? { ...x, name: uniqueName(name, others) } : x)) });
  renderSidebar();
}

async function deleteFolder(f) {
  // The chats stay: Rust moves them to Unfiled when the folder is gone.
  if (!(await saveSettings({ chatFolders: folders().filter((x) => x.id !== f.id) }))) return;
  S.conversations.forEach((c) => { if (c.folder === f.id) c.folder = ''; });
  if (draft.folder === f.id) draft.folder = '';
  renderSidebar();
}

async function moveChat(c, folder) {
  try { Object.assign(c, await window.api.updateChat(c.id, { folder })); } catch (e) { showError(String(e)); }
  renderSidebar();
}

async function renameChat(c) {
  const title = await askName('Rename chat', 'Chat title', c.title);
  if (!title || title === c.title) return;
  try { Object.assign(c, await window.api.updateChat(c.id, { title })); } catch (e) { return showError(String(e)); }
  if (c.id === current) $('title-text').textContent = c.title;
  renderSidebar();
}

function chatMenu(c) {
  const fs = [...folders()].sort((a, b) => a.name.localeCompare(b.name));
  return [
    { label: 'Rename', icon: 'pencil', run: () => renameChat(c) },
    '-',
    { heading: 'Move to folder' },
    ...fs.map((f) => ({ label: f.name, checked: c.folder === f.id, run: () => moveChat(c, f.id) })),
    { label: 'Unfiled', checked: !c.folder || !fs.some((f) => f.id === c.folder), run: () => moveChat(c, '') },
    { label: 'New folder…', icon: 'plus', run: async () => { const id = await newFolder(); if (id) moveChat(c, id); } },
    '-',
    { label: 'Delete', icon: 'trash', danger: true, run: () => askDelete(c) },
  ];
}

function folderMenu(f) {
  return [
    { label: 'New chat in this folder', icon: 'new', run: () => newChat({ folder: f.id }) },
    { label: 'Rename', icon: 'pencil', run: () => renameFolder(f) },
    { label: 'Delete folder', icon: 'trash', danger: true, run: () => deleteFolder(f) },
  ];
}

function sortMenu() {
  const mode = S.settings.chatSort || 'updated';
  return [
    { heading: 'Sort chats' },
    ...SORTS.map((s) => ({ label: s.label, checked: s.id === mode, run: async () => { await saveSettings({ chatSort: s.id }); renderSidebar(); } })),
    '-',
    { label: 'New folder…', icon: 'folder', run: newFolder },
  ];
}

/** A fresh chat; `folder` files it in a sidebar folder when it is first sent. */
function newChat({ folder = '' } = {}) {
  draft = { project: '', folder, dirs: [] };
  openChat(null);
}

/* Attachments (composer) */

const trayKey = () => current || '';
const tray = () => trays.get(trayKey()) || [];

function setTray(items, key = trayKey()) {
  if (items.length) trays.set(key, items); else trays.delete(key);
  if (key === trayKey()) renderTray();
}

function fileMeta(f) {
  return [KIND[f.kind] || f.kind, fileSize(f.size), f.note].filter(Boolean).join(' · ');
}

function thumb(f) {
  const t = el('span', 'att-thumb');
  t.innerHTML = icon('file');
  if (f?.kind === 'image') {
    const show = (url) => { if (!url) return; const img = el('img'); img.src = url; img.alt = ''; t.replaceChildren(img); };
    if (previews.has(f.id)) show(previews.get(f.id));
    else window.api.attachPreview(f.id).then((url) => { previews.set(f.id, url); show(url); }, () => {});
  }
  return t;
}

function fileChip(f) {
  const li = el('li', 'att');
  const txt = el('span', 'att-text');
  txt.append(el('span', 'att-name', f.name), el('span', 'att-meta', fileMeta(f)));
  li.title = f.name;
  li.append(thumb(f), txt);
  return li;
}

function renderTray() {
  const key = trayKey();
  const items = tray();
  const ul = $('tray');
  ul.hidden = !items.length;
  ul.replaceChildren(...items.map((it) => {
    const li = it.file ? fileChip(it.file) : el('li', 'att');
    if (!it.file) {
      const t = el('span', 'att-thumb'); t.innerHTML = icon(it.busy ? 'file' : 'x');
      const txt = el('span', 'att-text');
      txt.append(el('span', 'att-name', it.name), el('span', 'att-meta', it.busy ? 'Adding…' : it.error));
      li.append(t, txt);
      li.title = it.error ? `${it.name}: ${it.error}` : it.name;
    }
    li.classList.toggle('bad', !!it.error && !it.busy);
    li.classList.toggle('busy', !!it.busy);
    if (it.error && !it.busy && it.retry) {
      const r = el('button', 'att-btn', 'Retry');
      r.type = 'button';
      r.setAttribute('aria-label', `Retry ${it.name}`);
      r.onclick = () => retryAttachment(key, it);
      li.append(r);
    }
    const x = el('button', 'att-x icon-btn');
    x.type = 'button';
    x.innerHTML = icon('x', 'i sm');
    x.setAttribute('aria-label', `Remove ${it.name}`);
    x.onclick = () => removeAttachment(key, it);
    li.append(x);
    return li;
  }));
  const imgs = items.some((it) => it.file?.kind === 'image');
  const ref = selected();
  const p = providerOf(ref?.provider);
  const m = p?.models?.find((x) => x.id === ref?.model);
  const fact = m?.own?.imageInput ?? m?.facts?.imageInput;
  ul.dataset.note = imgs && fact?.value !== true
    ? `${fact ? 'This model doesn’t read images' : 'It isn’t known whether this model reads images'}, so images can’t be sent with it.` : '';
  updateSend();
  renderCtxLabel();
}

function addResults(results, key = trayKey()) {
  const items = [...(trays.get(key) || [])];
  for (const r of results) {
    if (r.file && items.some((it) => it.file?.id === r.file.id)) continue;
    items.push({ key: r.file?.id || r.retry || crypto.randomUUID(), file: r.file || null, name: r.name, error: r.error || '', retry: r.retry || '' });
  }
  setTray(items, key);
  const bad = results.filter((r) => r.error);
  if (bad.length) showError(bad.length === 1 ? bad[0].error : `${bad.length} files couldn’t be added. Hover over each for the reason.`);
}

async function retryAttachment(key, it) {
  it.busy = true;
  setTray(trays.get(key) || [], key);
  let r;
  try { r = await window.api.attachRetry(it.retry); } catch (e) { r = { name: it.name, error: String(e) }; }
  const items = (trays.get(key) || []).filter((x) => x !== it);
  setTray(items, key);
  addResults([r], key);
}

function removeAttachment(key, it) {
  setTray((trays.get(key) || []).filter((x) => x !== it), key);
  if (it.file) window.api.attachDiscard(it.file.id);
}

$('attach-btn').onclick = async () => {
  const key = trayKey();
  $('attach-btn').disabled = true;
  try { addResults(await window.api.attachPick(), key); } catch (e) { showError(String(e)); }
  $('attach-btn').disabled = false;
  $('input').focus();
};
window.api.onDropped((results) => addResults(results));
window.api.onDragState((type) => { $('drop-hint').hidden = !(type === 'enter' || type === 'over'); });

/* Context: project and workspace folders */

const projects = () => S.settings.projects || [];

function renderCtxLabel() {
  const c = conv();
  const pid = c ? c.project : draft.project;
  const p = projects().find((x) => x.id === pid);
  const own = c ? (c.workspaces || []).length : draft.dirs.length;
  const n = (p?.folders.length || 0) + own;
  const parts = [p?.name, n ? `${n} ${n === 1 ? 'folder' : 'folders'}` : ''].filter(Boolean);
  if (c?.workspaceOff && n) parts.push('off');
  $('ctx-label').textContent = parts.join(' · ');
  $('ctx-btn').setAttribute('aria-label', parts.length ? `Context: ${parts.join(', ')}` : 'Add a project or folders');
  $('ctx-btn').classList.toggle('on', parts.length > 0);
}

function excludedText(x) {
  const bits = [];
  if (x.sensitive) bits.push(`${x.sensitive} sensitive`);
  if (x.skippedDirs) bits.push(`${x.skippedDirs} build or dependency folders`);
  if (x.ignored) bits.push(`${x.ignored} ignored by .gitignore`);
  if (x.links) bits.push(`${x.links} links`);
  return bits.length ? `Skipped: ${bits.join(', ')}` : '';
}

async function renderCtx(refresh = false) {
  const menu = $('ctx-menu');
  const c = conv();
  const forId = current;
  if (!menu.children.length) menu.replaceChildren(el('p', 'ctx-empty', 'Loading…'));
  let info;
  try { info = await window.api.contextInfo(current || '', draft.project, draft.dirs, refresh); } catch (e) { menu.replaceChildren(el('p', 'ctx-empty', String(e))); return; }
  if (forId !== current) return;
  const out = [];

  const sec = (title) => { const s = el('section', 'ctx-sec'); s.append(el('h3', '', title)); out.push(s); return s; };

  const ps = sec('Project');
  if (projects().length) {
    const sel = el('select');
    sel.setAttribute('aria-label', 'Project');
    sel.append(new Option('No project', ''), ...projects().map((p) => new Option(p.name, p.id)));
    sel.value = info.project?.id || '';
    sel.onchange = async () => {
      if (c) { try { Object.assign(c, await window.api.updateChat(c.id, { project: sel.value })); } catch (e) { showError(String(e)); } }
      else draft.project = sel.value;
      renderCtxLabel();
      renderCtx();
    };
    ps.append(sel);
    if (info.project?.hasInstructions) ps.append(el('p', 'ctx-note', 'The project’s instructions are sent with every message.'));
  } else ps.append(el('p', 'ctx-note', 'No projects yet. Projects keep instructions and folders for related chats.'));
  const manage = el('button', 'ctx-link', 'Manage projects in Settings');
  manage.type = 'button';
  manage.onclick = () => { menu.hidePopover(); openSettings('projects'); };
  ps.append(manage);

  const fs = sec('Folders');
  if (!info.folders.length) fs.append(el('p', 'ctx-note', 'Add a folder and Lumen searches it for files related to each message, then sends short excerpts with their paths and line numbers.'));
  const ul = el('ul', 'ctx-folders');
  for (const f of info.folders) {
    const li = el('li', f.status.problem ? 'bad' : '');
    const t = el('div', 'ctx-ftext');
    const name = el('span', 'ctx-fname', f.status.name);
    name.title = f.status.path;
    const scope = el('span', 'ctx-scope', f.scope === 'project' ? 'Project' : 'This chat');
    const state = f.status.problem || [`${f.status.files.toLocaleString()} files${f.status.truncated ? ' (first part only)' : ''}`, excludedText(f.status.excluded)].filter(Boolean).join(' · ');
    t.append(name, scope, el('span', 'ctx-fstate', state));
    const open = el('button', 'icon-btn sm');
    open.type = 'button';
    open.innerHTML = icon('folder');
    open.setAttribute('aria-label', `Open ${f.status.name} in Explorer`);
    open.title = 'Open in Explorer';
    open.onclick = () => window.api.openFolder(f.status.path).catch((e) => showError(String(e)));
    li.append(t, open);
    if (f.scope === 'chat') {
      const rm = el('button', 'icon-btn sm');
      rm.type = 'button';
      rm.innerHTML = icon('x');
      rm.setAttribute('aria-label', `Remove ${f.status.name} from this chat`);
      rm.title = 'Remove from this chat';
      rm.onclick = async () => {
        try { await window.api.removeFolder(current || '', f.id); } catch (e) { return showError(String(e)); }
        if (c) c.workspaces = (c.workspaces || []).filter((w) => w.id !== f.id);
        else draft.dirs = draft.dirs.filter((d) => d !== f.id);
        renderCtxLabel();
        renderCtx();
      };
      li.append(rm);
    }
    ul.append(li);
  }
  fs.append(ul);
  const row = el('div', 'ctx-row');
  const add = el('button', 'ctx-btn2');
  add.type = 'button';
  add.innerHTML = icon('plus', 'i sm');
  add.append('Add folder to this chat');
  add.onclick = async () => {
    let f;
    try { f = await window.api.addFolder(current || ''); } catch (e) { return showError(String(e)); }
    if (!f) return;
    if (c) c.workspaces = [...(c.workspaces || []), f]; else draft.dirs.push(f.id);
    renderCtxLabel();
    renderCtx();
  };
  row.append(add);
  if (info.folders.length) {
    const re = el('button', 'ctx-btn2', 'Rescan');
    re.type = 'button';
    re.onclick = () => renderCtx(true);
    row.append(re);
  }
  fs.append(row);
  if (c && info.folders.length) {
    const lab = el('label', 'ctx-check');
    const cb = el('input');
    cb.type = 'checkbox';
    cb.checked = !info.workspaceOff;
    cb.onchange = async () => {
      try { Object.assign(c, await window.api.updateChat(c.id, { workspaceOff: !cb.checked })); } catch (e) { showError(String(e)); }
      renderCtxLabel();
    };
    lab.append(cb, 'Search these folders for this chat');
    fs.append(lab);
  }

  const instr = info.instructionFiles ? info.folders.flatMap((f) => f.status.instructionFiles.map((n) => `${f.status.name}/${n}`)) : [];
  if (instr.length) {
    const s = sec('Instruction files');
    s.append(el('p', 'ctx-note', `${instr.join(', ')}: sent as project context. They can’t override Lumen’s rules.`));
  }

  const files = tray().filter((it) => it.file).length + (c?.messages || []).reduce((n, m) => n + (m.files?.length || 0), 0);
  if (files) sec('Attachments').append(el('p', 'ctx-note', `${files} ${files === 1 ? 'file' : 'files'} in this chat and the composer.`));

  const mem = info.memory;
  const sub = S.settings.experimental?.subagents;
  if (mem?.enabled || sub?.enabled) {
    const s = sec('Experimental');
    if (mem?.enabled) {
      const where = [`${mem.global} for every chat`, info.project ? `${mem.project} for ${info.project.name}` : ''].filter(Boolean).join(', ');
      s.append(el('p', 'ctx-note', `Memory is on. Notes stored: ${where}. Up to ${mem.budget.toLocaleString()} estimated tokens of relevant notes go with each message.`));
      const last = [...(c?.messages || [])].reverse().find((m) => m.role === 'assistant');
      if (last?.memories?.length) s.append(el('p', 'ctx-note', `The last reply used ${last.memories.length} ${last.memories.length === 1 ? 'note' : 'notes'}, about ${last.memories.reduce((n, m) => n + m.tokens, 0).toLocaleString()} tokens.`));
    }
    if (sub?.enabled) {
      const ref = selected();
      const m = providerOf(ref?.provider)?.models?.find((x) => x.id === ref?.model);
      const tools = (m?.own?.tools ?? m?.facts?.tools)?.value;
      s.append(el('p', 'ctx-note', tools === true ? `Sub-agents are on: this model may delegate up to ${sub.maxPerReply} per reply.`
        : `Sub-agents are on, but ${tools === false ? 'this model doesn’t call tools' : 'it isn’t known whether this model calls tools'}, so it won’t delegate.`));
    }
    const go = el('button', 'ctx-link', 'Experimental settings');
    go.type = 'button';
    go.onclick = () => { menu.hidePopover(); openSettings('experimental'); };
    s.append(go);
  }

  if (info.lastSources?.length) {
    const s = sec('Last reply used');
    const l = el('ul', 'ctx-sources');
    l.append(...info.lastSources.map((x) => el('li', '', x.lines ? `${x.path}:${x.lines}` : x.path)));
    s.append(l);
  }
  menu.replaceChildren(...out);
}

$('ctx-menu').addEventListener('toggle', (e) => { if (e.newState === 'open') renderCtx(); else $('ctx-menu').replaceChildren(); });

/* Thread */

function decorateCode(root) {
  root.querySelectorAll('pre').forEach((pre) => {
    if (pre.parentElement.classList.contains('code')) return;
    const lang = (pre.querySelector('code')?.className.match(/language-(\S+)/) || [])[1] || 'text';
    const fig = document.createElement('figure');
    fig.className = 'code';
    const head = document.createElement('div');
    head.className = 'code-head';
    head.innerHTML = `<span></span><button type="button" class="copy-code">${icon('copy')}<span>Copy</span></button>`;
    head.firstChild.textContent = lang;
    pre.replaceWith(fig);
    fig.append(head, pre);
  });
}

function setMarkdown(el, text) {
  el.innerHTML = md(text);
  el.querySelectorAll('img[data-remote]').forEach((img) => {
    const a = document.createElement('a');
    a.href = img.dataset.remote;
    a.textContent = img.alt || img.dataset.remote;
    img.replaceWith(a);
  });
  decorateCode(el);
}

function userTurn(text, files = []) {
  const t = el('div', 'turn user');
  if (files.length) {
    const ul = el('ul', 'att-row');
    ul.setAttribute('aria-label', 'Attachments');
    ul.append(...files.map(fileChip));
    t.append(ul);
  }
  if (text) t.append(el('div', 'utext', text));
  $('thread').append(t);
  return t;
}

/* Experimental Sub-agents and Memory, shown under a reply */

const AGENT_STATE = { queued: 'Waiting', running: 'Running', completed: 'Done', failed: 'Failed', cancelled: 'Cancelled', refused: 'Not started' };
// Reported numbers are the provider's; otherwise the estimate and the cap, and labelled as such.
function agentUsage(a) {
  const u = a.usage || {};
  if (u.input != null || u.output != null) return `${(u.input ?? 0).toLocaleString()} in, ${(u.output ?? 0).toLocaleString()} out (reported by the provider)`;
  if (a.state === 'refused') return '';
  return `about ${(a.estInput || 0).toLocaleString()} in, up to ${(a.maxOutput || 0).toLocaleString()} out (estimated; the provider didn't report usage)`;
}
function agentsBox(list, open = []) {
  const box = el('div', 'agents');
  box.append(el('span', '', `Sub-agents (experimental): ${list.length}`));
  const ul = el('ul');
  for (const a of list) {
    const d = el('details', `agent ${a.state}`);
    d.dataset.id = a.id;
    d.open = open.includes(a.id);
    const s = el('summary');
    const meta = [replyTag({ provider: a.provider, model: a.model }, S.settings.providers), a.ms >= 1000 ? `${(a.ms / 1000).toFixed(1)} s` : a.ms ? `${a.ms} ms` : ''].filter(Boolean).join(' · ');
    s.append(el('span', 'a-state', AGENT_STATE[a.state] || a.state), el('span', 'a-task', a.task || '(no task)'), el('span', 'a-meta', meta));
    const dl = el('dl');
    const row = (k, v) => { if (v) dl.append(el('dt', '', k), el('dd', '', v)); };
    row('Task', a.task);
    row('Context given', a.context ? a.context + (a.contextChars > a.context.length ? `\n… cut from ${a.contextChars.toLocaleString()} characters` : '') : 'None');
    row('Result', a.result);
    row('Problem', a.error);
    row('Tokens', agentUsage(a));
    d.append(s, dl);
    const li = el('li');
    li.append(d);
    ul.append(li);
  }
  box.append(ul);
  return box;
}
function memoriesBox(list) {
  const d = el('details', 'sources memories');
  const tokens = list.reduce((n, m) => n + (m.tokens || 0), 0);
  d.append(el('summary', '', `Used ${list.length} memory ${list.length === 1 ? 'note' : 'notes'} · about ${tokens.toLocaleString()} tokens (estimated)`));
  const ul = el('ul');
  ul.append(...list.map((m) => el('li', '', `${m.scope === 'project' ? 'Project' : 'Every chat'}: ${m.text}`)));
  d.append(ul);
  return d;
}

function assistantTurn(text, ref) {
  const el = document.createElement('div');
  el.className = 'turn assistant';
  const body = document.createElement('div');
  body.className = 'md';
  setMarkdown(body, text);
  const actions = document.createElement('div');
  actions.className = 'msg-actions';
  actions.innerHTML =
    `<button type="button" class="act copy-msg" aria-label="Copy reply" title="Copy">${icon('copy')}</button>` +
    `<button type="button" class="act retry" aria-label="Retry" title="Retry">${icon('retry')}</button>` +
    (S.settings.experimental?.memory?.enabled ? `<button type="button" class="act remember" aria-label="Save to memory" title="Save to memory (experimental)">${icon('bookmark')}</button>` : '') +
    `<span class="model-tag"></span>`;
  const usage = S.settings.behavior?.showUsage && ref?.usage?.input != null
    ? ` · ${ref.usage.input.toLocaleString()} in, ${(ref.usage.output ?? 0).toLocaleString()} out` : '';
  actions.querySelector('.model-tag').textContent = replyTag(ref, S.settings.providers) + usage;
  if (ref?.agents?.length) el.append(agentsBox(ref.agents));
  el.append(body);
  if (ref?.sources?.length) {
    const d = document.createElement('details');
    d.className = 'sources';
    const s = document.createElement('summary');
    s.textContent = `Used ${ref.sources.length} ${ref.sources.length === 1 ? 'excerpt' : 'excerpts'} from your folders`;
    const ul = document.createElement('ul');
    for (const x of ref.sources) {
      const li = document.createElement('li');
      li.textContent = x.lines ? `${x.path}:${x.lines}` : x.path;
      ul.append(li);
    }
    d.append(s, ul);
    el.append(d);
  }
  if (ref?.memories?.length) el.append(memoriesBox(ref.memories));
  el.append(actions);
  el.dataset.raw = text;
  $('thread').append(el);
  return el;
}

function openChat(id) {
  current = id;
  closeRename();
  const c = conv();
  $('thread').replaceChildren();
  (c?.messages || []).forEach((m) => (m.role === 'user' ? userTurn(textOf(m.parts), m.files) : assistantTurn(textOf(m.parts), m)));
  if (live && live.convId === id) $('thread').append(live.userEl, live.el);
  const empty = !$('thread').children.length;
  $('main').classList.toggle('empty', empty);
  $('title-text').textContent = c?.title || (live?.convId === id ? live.title : '');
  $('input').placeholder = empty ? 'How can I help you today?' : 'Reply…';
  if (empty) greet();
  const l = modelLabel(c, S.settings.providers);
  if (c?.model && !l.available) { showError(`This chat's model, ${l.name}, can't be used: ${l.note}. Choose another model to continue.`); modelWarning = true; }
  else if (modelWarning) { showError(''); modelWarning = false; }
  setBusy(!!live && live.convId === id);
  if ($('ctx-menu').matches(':popover-open')) $('ctx-menu').hidePopover();
  renderSidebar();
  renderModels();
  renderTray();
  scrollDown();
  $('input').focus();
}

// Follows a streaming reply only while the person is at the end; see lib/follow.ts.
const follow = follower($('scroll'), (_, away) => { $('jump').hidden = !away; });
function scrollDown() { follow.jump(); }
$('scroll').addEventListener('scroll', () => follow.scrolled(), { passive: true });
$('scroll').addEventListener('wheel', (e) => { if (e.deltaY < 0) follow.release(); }, { passive: true });
$('scroll').addEventListener('keydown', (e) => { if (['ArrowUp', 'PageUp', 'Home'].includes(e.key)) follow.release(); });
// Content growing (streaming, images, code) and the window or composer resizing.
new ResizeObserver(() => follow.grew()).observe($('thread'));
new ResizeObserver(() => follow.grew()).observe($('scroll'));
$('jump').onclick = () => { follow.jump(); $('input').focus({ preventScroll: true }); };

function setBusy(busy) {
  $('send').innerHTML = icon(busy ? 'stop' : 'arrow-up');
  $('send').setAttribute('aria-label', busy ? 'Stop' : 'Send');
  $('send').classList.toggle('stop', busy);
  $('thread').setAttribute('aria-busy', String(busy));
  updateSend();
}

function updateSend() {
  const ready = $('input').value.trim() || tray().some((it) => it.file);
  $('send').disabled = !$('send').classList.contains('stop') && (!ready || tray().some((it) => it.busy));
}

function showError(msg) {
  $('error').textContent = msg;
  $('error').hidden = !msg;
}

let frame = 0;
window.api.onDelta((convId, delta) => {
  if (!live || live.convId !== convId) return;
  live.buf += delta;
  cancelAnimationFrame(frame);
  frame = requestAnimationFrame(() => {
    if (!live || live.convId !== convId) return;
    setMarkdown(live.md, live.buf);
    if (current === convId) follow.grew();
  });
});

window.api.onAgents((convId, agents) => {
  if (!live || live.convId !== convId) return;
  const old = live.el.querySelector('.agents');
  const box = agentsBox(agents, old ? [...old.querySelectorAll('details[open]')].map((d) => d.dataset.id) : []);
  if (old) old.replaceWith(box); else live.el.prepend(box);
  if (current === convId) follow.grew();
});

/* Experimental Memory: save a note from a reply. The person writes or trims it; nothing is automatic. */

function openRemember(turn, btn) {
  const sel = getSelection();
  const picked = sel && !sel.isCollapsed && turn.contains(sel.anchorNode) ? sel.toString().trim() : '';
  const c = conv();
  const p = projects().find((x) => x.id === c?.project);
  $('mem-scope').replaceChildren(new Option('Every chat', ''), ...(p ? [new Option(`This chat's project: ${p.name}`, p.id)] : []));
  $('mem-scope').value = p ? p.id : '';
  $('mem-text').value = picked.slice(0, 600);
  $('mem-error').hidden = true;
  $('mem-dialog').returnBtn = btn;
  $('mem-dialog').showModal();
  $('mem-text').focus();
}
$('mem-cancel').onclick = () => $('mem-dialog').close();
$('mem-form').addEventListener('submit', async (e) => {
  e.preventDefault();
  const project = $('mem-scope').value;
  const note = { id: '', scope: project ? 'project' : 'global', project, text: $('mem-text').value, always: false, created: 0, updated: 0, used: 0, lastUsed: 0 };
  try { await window.api.memorySave(note); } catch (err) { $('mem-error').textContent = String(err); $('mem-error').hidden = false; return; }
  const btn = $('mem-dialog').returnBtn;
  $('mem-dialog').close();
  $('announce').textContent = 'Saved to memory';
  if (btn?.isConnected) { btn.classList.add('done'); btn.focus(); setTimeout(() => btn.classList.remove('done'), 1600); }
});

async function send(text, retry = false, retryFiles = []) {
  const key = trayKey();
  const items = retry ? [] : trays.get(key) || [];
  const files = retry ? retryFiles : items.filter((it) => it.file).map((it) => it.file);
  if ((!text && !files.length) || live) return;
  if (items.some((it) => it.error || it.busy)) return showError('Remove or retry the files that couldn’t be added, then send again.');
  const ref = selected();
  if (!S.settings.providers.length) return openSettings('providers');
  const l = modelLabel(ref, S.settings.providers);
  if (!l.available) return showError(l.name ? `${l.name} can't be used: ${l.note}. Choose another model.` : 'Choose a model first.');
  showError('');
  const fresh = !current;
  const convId = current || crypto.randomUUID();
  if (!retry) trays.delete(key);
  current = convId;
  renderTray();
  $('main').classList.remove('empty');
  $('input').placeholder = 'Reply…';
  if (!retry) { $('input').value = ''; autosize(); }

  const userEl = retry ? $('thread').lastElementChild.previousElementSibling : userTurn(text, files);
  if (retry) $('thread').lastElementChild.remove();
  const el = assistantTurn('', null);
  el.classList.add('pending');
  el.querySelector('.msg-actions').insertAdjacentHTML('beforebegin', `<svg class="loader" aria-hidden="true"><use href="#i-logo"/></svg>`);
  live = { convId, userEl, el, md: el.querySelector('.md'), buf: '', title: (text || files[0]?.name || '').slice(0, 60) };
  if (!$('title-text').textContent) $('title-text').textContent = live.title;
  setBusy(true);
  scrollDown();

  let res;
  const extra = { files: files.map((f) => f.id) };
  if (fresh) Object.assign(extra, draft);
  try { res = await window.api.send(convId, text, retry, ref.provider, ref.model, extra); } catch (e) { res = { error: String(e) }; }
  cancelAnimationFrame(frame);
  live = null;
  setBusy(false);

  if (res.conv) {
    S.conversations = [res.conv, ...S.conversations.filter((c) => c.id !== convId)];
    S.settings.recent = res.recent;
    pick = null;
    if (fresh) draft = { project: '', folder: '', dirs: [] };
    if (current === convId) openChat(convId); else renderSidebar();
    if (res.note) showError(res.note);
    return;
  }
  // Failed or stopped: nothing was saved, so put the chat back as it was and return the text.
  if (items.length) trays.set(key, items);
  if (current === convId) openChat(conv() ? convId : null);
  if (!retry) { $('input').value = text; autosize(); }
  if (res.error) showError(res.error);
}

/* Confirmation (in-app, for actions on a single chat) */

/* Chat header: rename and delete */

function startRename() {
  const c = conv();
  if (!c) return;
  $('title-menu').hidePopover();
  $('title-btn').hidden = true;
  $('title-input').hidden = false;
  $('title-input').value = c.title;
  $('title-input').select();
}

function closeRename() {
  $('title-input').hidden = true;
  $('title-btn').hidden = false;
}

async function commitRename() {
  const c = conv();
  const title = $('title-input').value.trim();
  closeRename();
  if (!c || !title || title === c.title) return;
  try { Object.assign(c, await window.api.updateChat(c.id, { title })); } catch (e) { showError(String(e)); }
  $('title-text').textContent = c.title;
  renderSidebar();
}

async function askDelete(c) {
  $('title-menu').hidePopover();
  try {
    if (!(await window.api.deleteChat(c.id))) return;
  } catch (e) {
    return showError(String(e));
  }
  S.conversations = S.conversations.filter((x) => x.id !== c.id);
  if (current === c.id) openChat(null); else renderSidebar();
}

/* Settings (Svelte, see src/settings) */

function openSettings(section) {
  window.lumenSettings.open(section);
}

/* Events */

function autosize() {
  const i = $('input');
  i.style.height = 'auto';
  i.style.height = Math.min(i.scrollHeight, 260) + 'px';
  updateSend();
}

$('composer').addEventListener('submit', (e) => {
  e.preventDefault();
  if (live) window.api.stop(live.convId);
  else send($('input').value.trim());
});
$('input').addEventListener('input', autosize);
$('input').addEventListener('keydown', (e) => {
  const enterSends = S.settings.general?.enterSends !== false;
  if (enterSends && e.key === 'Enter' && !e.shiftKey && !e.ctrlKey && !e.metaKey && !e.altKey && !e.isComposing) { e.preventDefault(); $('composer').requestSubmit(); }
});
$('thread').addEventListener('click', async (e) => {
  const btn = e.target.closest('button');
  if (!btn) return;
  let text;
  // The whole block from the DOM, not what is visible: whitespace and line breaks are kept.
  if (btn.classList.contains('copy-code')) text = btn.closest('figure').querySelector('pre').textContent;
  else if (btn.classList.contains('copy-msg')) text = btn.closest('.turn').dataset.raw;
  else if (btn.classList.contains('remember')) return openRemember(btn.closest('.turn'), btn);
  else if (btn.classList.contains('retry') && !live) {
    const users = conv()?.messages.filter((m) => m.role === 'user');
    if (users?.length) send(textOf(users.at(-1).parts), true, users.at(-1).files || []);
    return;
  } else return;
  let ok = true;
  try { await window.api.copy(text); } catch { ok = false; }
  flashCopied(btn, ok);
});

function flashCopied(btn, ok) {
  const label = btn.querySelector('span');
  clearTimeout(btn.flash);
  btn.classList.toggle('done', ok);
  btn.classList.toggle('failed', !ok);
  if (label) label.textContent = ok ? 'Copied' : 'Copy failed';
  $('announce').textContent = ok ? 'Copied to clipboard' : 'Couldn’t copy to the clipboard';
  btn.flash = setTimeout(() => {
    btn.classList.remove('done', 'failed');
    if (label) label.textContent = 'Copy';
    $('announce').textContent = '';
  }, 1600);
}
$('chips').addEventListener('click', (e) => {
  const b = e.target.closest('button');
  if (!b) return;
  $('input').value = b.dataset.prompt;
  autosize();
  $('input').focus();
  $('input').setSelectionRange(9e9, 9e9);
});
$('new-chat').onclick = () => newChat();
$('new-chat-sm').onclick = () => newChat();
$('sort-btn').onclick = () => openMenu($('sort-menu'), $('sort-btn'), sortMenu());
$('open-settings').onclick = () => openSettings('general');
$('toggle-side').onclick = () => setCollapsed(!document.body.classList.contains('side-collapsed'));
$('search').addEventListener('input', renderSidebar);
$('search').addEventListener('focus', () => setCollapsed(false, false));
$('rename-btn').onclick = startRename;
$('delete-btn').onclick = () => conv() && askDelete(conv());
$('title-input').addEventListener('keydown', (e) => {
  if (e.key === 'Enter') commitRename();
  if (e.key === 'Escape') { e.preventDefault(); $('title-input').value = conv()?.title || ''; closeRename(); }
});
$('title-input').addEventListener('blur', commitRename);

// Shortcuts come from Settings > Shortcuts. None of them fire while a dialog is open.
const actions = {
  newChat: () => newChat(),
  search: () => $('search').focus(),
  settings: () => openSettings('general'),
  newWindow: () => window.api.newWindow(),
  send: () => $('composer').requestSubmit(),
  stop: () => live && window.api.stop(live.convId),
  copyLast: () => { const t = [...$('thread').querySelectorAll('.turn.assistant')].at(-1)?.dataset.raw; if (t) window.api.copy(t); },
  toggleSidebar: () => $('toggle-side').click(),
};
document.addEventListener('keydown', (e) => {
  if (e.defaultPrevented || e.isComposing || document.querySelector('dialog[open]')) return;
  const action = actionFor(e, S.settings.shortcutsEffective || {});
  if (!action) return;
  if (action === 'stop' && (!live || document.querySelector(':popover-open'))) return;
  e.preventDefault();
  actions[action]();
});

async function load() {
  const b = await window.api.bootstrap();
  S = { settings: b.settings, conversations: b.conversations, credentials: b.credentials, presets: b.presets, protocols: b.protocols };
  applyAppearance(b.settings.appearance);
  if (b.notices?.length) showError(b.notices.join(' '));
  return b;
}

window.addEventListener('lumen:settings-changed', async () => {
  await load();
  if (pick && !modelLabel(pick, S.settings.providers).available) pick = null;
  openChat(current);
});

window.api.onChanged(async () => {
  await load();
  if (current && !conv() && live?.convId !== current) current = null;
  if (draft.project && !projects().some((p) => p.id === draft.project)) draft.project = '';
  if (draft.folder && !folders().some((f) => f.id === draft.folder)) draft.folder = '';
  openChat(current);
});

const narrow = matchMedia('(max-width: 860px)');
narrow.addEventListener('change', () => setCollapsed(narrow.matches || S.settings.sidebarCollapsed, false));

(async () => {
  await load();
  setCollapsed(narrow.matches || S.settings.sidebarCollapsed, false);
  const g = S.settings.general || {};
  openChat(g.startPage === 'last' && S.conversations.some((c) => c.id === S.settings.lastConversation) ? S.settings.lastConversation : null);
  // A fresh install gets the welcome; someone who chose "Set up later" is not pushed into Settings again.
  if (showWelcome(S.settings)) window.lumenWelcome.open();
  else if (!S.settings.providers.length && S.settings.general?.onboarding !== 'skipped') openSettings('providers');
})();
