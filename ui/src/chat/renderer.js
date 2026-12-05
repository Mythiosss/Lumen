import { actionFor } from '../lib/shortcuts.ts';
import { modelLabel, replyTag } from '../lib/models.ts';
import * as pickerData from '../lib/picker.ts';
import * as facts from '../lib/facts.ts';
import { applyAppearance } from '../lib/appearance.ts';

const $ = (id) => document.getElementById(id);

// Everything here comes from Rust (bootstrap and command results). No key value is ever in it.
let S = { settings: { providers: [], defaultModel: {}, recent: [], prompts: {} }, conversations: [], credentials: {}, presets: [], protocols: [] };
let current = null; // id of the open conversation
let live = null;    // the reply being streamed: { convId, userEl, el, md, buf, title }
let pick = null;    // the model chosen for a new chat: { provider, model }
let modelWarning = false; // the error line is showing "this chat's model can't be used"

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
  $('input').focus();
}

/* Sidebar */

function renderSidebar() {
  const q = $('search').value.trim().toLowerCase();
  const list = S.conversations.filter((c) => !q || (c.title || '').toLowerCase().includes(q));
  const items = list.map((c) => {
    const li = document.createElement('li');
    if (c.id === current) li.classList.add('active');
    const open = document.createElement('button');
    open.className = 'open';
    open.textContent = c.title || 'Untitled';
    open.title = c.title || 'Untitled';
    if (c.id === current) open.setAttribute('aria-current', 'page');
    open.onclick = () => openChat(c.id);
    const del = document.createElement('button');
    del.className = 'del icon-btn';
    del.innerHTML = icon('trash');
    del.setAttribute('aria-label', `Delete “${c.title}”`);
    del.onclick = () => askDelete(c);
    li.append(open, del);
    return li;
  });
  if (!items.length) {
    const li = document.createElement('li');
    li.className = 'none';
    li.textContent = q ? 'No chats match your search.' : 'Your chats will show up here.';
    items.push(li);
  }
  $('chats').replaceChildren(...items);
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

function userTurn(text) {
  const el = document.createElement('div');
  el.className = 'turn user';
  el.textContent = text;
  $('thread').append(el);
  return el;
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
    `<span class="model-tag"></span>`;
  const usage = S.settings.behavior?.showUsage && ref?.usage?.input != null
    ? ` · ${ref.usage.input.toLocaleString()} in, ${(ref.usage.output ?? 0).toLocaleString()} out` : '';
  actions.querySelector('.model-tag').textContent = replyTag(ref, S.settings.providers) + usage;
  el.append(body, actions);
  el.dataset.raw = text;
  $('thread').append(el);
  return el;
}

function openChat(id) {
  current = id;
  closeRename();
  const c = conv();
  $('thread').replaceChildren();
  (c?.messages || []).forEach((m) => (m.role === 'user' ? userTurn(textOf(m.parts)) : assistantTurn(textOf(m.parts), m)));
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
  renderSidebar();
  renderModels();
  scrollDown();
  $('input').focus();
}

function scrollDown() { $('scroll').scrollTop = $('scroll').scrollHeight; }

function setBusy(busy) {
  $('send').innerHTML = icon(busy ? 'stop' : 'arrow-up');
  $('send').setAttribute('aria-label', busy ? 'Stop' : 'Send');
  $('send').classList.toggle('stop', busy);
  $('thread').setAttribute('aria-busy', String(busy));
  updateSend();
}

function updateSend() {
  $('send').disabled = !$('send').classList.contains('stop') && !$('input').value.trim();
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
    if (current === convId) scrollDown();
  });
});

async function send(text, retry = false) {
  if (!text || live) return;
  const ref = selected();
  if (!S.settings.providers.length) return openSettings('providers');
  const l = modelLabel(ref, S.settings.providers);
  if (!l.available) return showError(l.name ? `${l.name} can't be used: ${l.note}. Choose another model.` : 'Choose a model first.');
  showError('');
  const convId = current || crypto.randomUUID();
  current = convId;
  $('main').classList.remove('empty');
  $('input').placeholder = 'Reply…';
  if (!retry) { $('input').value = ''; autosize(); }

  const userEl = retry ? $('thread').lastElementChild.previousElementSibling : userTurn(text);
  if (retry) $('thread').lastElementChild.remove();
  const el = assistantTurn('', null);
  el.classList.add('pending');
  el.querySelector('.msg-actions').insertAdjacentHTML('beforebegin', `<svg class="loader" aria-hidden="true"><use href="#i-logo"/></svg>`);
  live = { convId, userEl, el, md: el.querySelector('.md'), buf: '', title: text.slice(0, 60) };
  if (!$('title-text').textContent) $('title-text').textContent = live.title;
  setBusy(true);
  scrollDown();

  let res;
  try { res = await window.api.send(convId, text, retry, ref.provider, ref.model); } catch (e) { res = { error: String(e) }; }
  cancelAnimationFrame(frame);
  live = null;
  setBusy(false);

  if (res.conv) {
    S.conversations = [res.conv, ...S.conversations.filter((c) => c.id !== convId)];
    S.settings.recent = res.recent;
    pick = null;
    if (current === convId) openChat(convId); else renderSidebar();
    if (res.note) showError(res.note);
    return;
  }
  // Failed or stopped: nothing was saved, so put the chat back as it was and return the text.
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
  if (btn.classList.contains('copy-code')) await window.api.copy(btn.closest('figure').querySelector('pre').textContent);
  else if (btn.classList.contains('copy-msg')) await window.api.copy(btn.closest('.turn').dataset.raw);
  else if (btn.classList.contains('retry') && !live) {
    const users = conv()?.messages.filter((m) => m.role === 'user');
    if (users?.length) send(textOf(users.at(-1).parts), true);
    return;
  } else return;
  btn.classList.add('done');
  setTimeout(() => btn.classList.remove('done'), 1400);
});
$('chips').addEventListener('click', (e) => {
  const b = e.target.closest('button');
  if (!b) return;
  $('input').value = b.dataset.prompt;
  autosize();
  $('input').focus();
  $('input').setSelectionRange(9e9, 9e9);
});
$('new-chat').onclick = () => openChat(null);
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
  newChat: () => openChat(null),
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
  openChat(current);
});

const narrow = matchMedia('(max-width: 860px)');
narrow.addEventListener('change', () => setCollapsed(narrow.matches || S.settings.sidebarCollapsed, false));

(async () => {
  await load();
  setCollapsed(narrow.matches || S.settings.sidebarCollapsed, false);
  const g = S.settings.general || {};
  openChat(g.startPage === 'last' && S.conversations.some((c) => c.id === S.settings.lastConversation) ? S.settings.lastConversation : null);
  if (!S.settings.providers.length) openSettings('providers');
})();
