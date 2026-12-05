const $ = (id) => document.getElementById(id);

// Everything here comes from Rust (bootstrap and command results). No key value is ever in it.
let S = { settings: { providers: [], defaultModel: {}, recent: [], prompts: {} }, conversations: [], credentials: {}, presets: [], protocols: [] };
let current = null; // id of the open conversation
let live = null;    // the reply being streamed: { convId, userEl, el, md, buf, title }
let pick = null;    // the model chosen for a new chat: { provider, model }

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

function models() {
  return S.settings.providers.filter((p) => p.enabled).flatMap((p) => {
    const ids = [...new Set([p.defaultModel, ...p.models.map((m) => m.id)].filter(Boolean))];
    return ids.map((id) => ({ provider: p.id, model: id, name: p.models.find((m) => m.id === id)?.alias || id, providerName: p.name }));
  });
}
const modelName = (ref) => models().find((m) => m.provider === ref?.provider && m.model === ref?.model)?.name || ref?.model || '';
const sameRef = (a, b) => a?.provider === b?.provider && a?.model === b?.model;

// The open chat's model, or the one chosen for a new chat.
function selected() {
  const c = conv();
  if (c?.provider && c?.model) return { provider: c.provider, model: c.model };
  if (pick) return pick;
  const g = S.settings.general || {};
  return (g.newChatModel === 'last' && S.settings.recent?.[0]) || S.settings.defaultModel;
}

function renderModels() {
  const sel = selected();
  const list = models();
  $('model-name').textContent = sel?.model ? modelName(sel) : 'Choose a model';
  const items = list.map((m) => {
    const b = document.createElement('button');
    b.setAttribute('role', 'menuitemradio');
    b.setAttribute('aria-checked', String(sameRef(m, sel)));
    b.innerHTML = `<span class="m-text"><span class="m-name"></span><span class="m-desc"></span></span>${icon('check')}`;
    b.querySelector('.m-name').textContent = m.name;
    b.querySelector('.m-desc').textContent = m.providerName;
    b.onclick = () => chooseModel({ provider: m.provider, model: m.model });
    return b;
  });
  if (!items.length) {
    const b = document.createElement('button');
    b.innerHTML = '<span class="m-text"><span class="m-name">Add a provider</span><span class="m-desc">No models yet</span></span>';
    b.onclick = () => { $('model-menu').hidePopover(); openSettings(); };
    items.push(b);
  }
  $('model-menu').replaceChildren(...items);
}

async function chooseModel(ref) {
  $('model-menu').hidePopover();
  const c = conv();
  try {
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
  $('key-state').textContent = ready.length ? `${ready.length} connected` : 'Not set — add a provider';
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
  actions.querySelector('.model-tag').textContent = ref?.model ? modelName(ref) : '';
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
    setMarkdown(live.md, live.buf);
    if (current === convId) scrollDown();
  });
});

async function send(text, retry = false) {
  if (!text || live) return;
  const ref = selected();
  if (!ref?.provider || !providerOf(ref.provider)) return openSettings();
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
  el.querySelector('.msg-actions').insertAdjacentHTML('beforebegin', `<svg class="loader" aria-hidden="true"><use href="#i-mark"/></svg>`);
  live = { convId, userEl, el, md: el.querySelector('.md'), buf: '', title: text.slice(0, 60) };
  if (!$('title-text').textContent) $('title-text').textContent = live.title;
  setBusy(true);
  scrollDown();

  let res;
  try { res = await window.api.send(convId, text, retry, ref.provider, ref.model); } catch (e) { res = { error: String(e) }; }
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

function askConfirm(title, text, ok) {
  $('confirm-title').textContent = title;
  $('confirm-text').textContent = text;
  $('confirm-ok').textContent = ok;
  $('confirm').returnValue = '';
  $('confirm').showModal();
  return new Promise((resolve) => $('confirm').addEventListener('close', () => resolve($('confirm').returnValue === 'ok'), { once: true }));
}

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
  if (!(await askConfirm('Delete chat?', `“${c.title}” will be deleted permanently.`, 'Delete'))) return;
  await window.api.deleteChat(c.id);
  S.conversations = S.conversations.filter((x) => x.id !== c.id);
  if (current === c.id) openChat(null); else renderSidebar();
}

/* Settings: providers and the global system prompt. The full Settings center comes in phase 2. */

let draft = null; // the provider being edited; its key is never part of it

function keyStatus(p) {
  const cred = S.credentials[p.id];
  if (cred?.needsReentry) return 'This provider’s address changed, so its saved key is no longer used. Enter the key again.';
  if (cred?.hasKey) return 'A key is saved in your system’s credential store. Leave blank to keep it.';
  return p.auth?.kind === 'none' ? 'This provider needs no key.' : 'No key saved yet.';
}

function fillForm(p) {
  draft = structuredClone(p);
  const proto = S.protocols.find((x) => x.id === p.protocol);
  $('prov-name').value = p.name;
  $('base-url').value = p.baseUrl;
  $('base-url').placeholder = proto?.defaultBase || 'https://…';
  $('api-key').value = '';
  $('key-status').textContent = keyStatus(p);
  $('prov-model').value = p.defaultModel || p.models[0]?.id || '';
  $('prov-models').replaceChildren(...p.models.map((m) => Object.assign(document.createElement('option'), { value: m.id })));
  $('prov-delete').hidden = !providerOf(p.id);
  showFormError('');
}

// Save stays off until the chosen provider has loaded, so a quick switch can't save the previous one.
async function pickProvider(value) {
  const [kind, id] = [value.slice(0, 2), value.slice(2)];
  $('settings-save').disabled = true;
  try {
    const p = kind === 'p:' ? providerOf(id) : await window.api.presetGet(id);
    if ($('prov-select').value === value) { fillForm(p); $('settings-save').disabled = false; }
  } catch (e) { showFormError(String(e)); }
}

function showFormError(msg) {
  $('settings-error').textContent = msg;
  $('settings-error').hidden = !msg;
}

async function openSettings() {
  const opts = S.settings.providers.map((p) => Object.assign(document.createElement('option'), { value: 'p:' + p.id, textContent: p.name }));
  const group = document.createElement('optgroup');
  group.label = 'Add a provider';
  group.append(...S.presets.map((p) => Object.assign(document.createElement('option'), { value: 'n:' + p.id, textContent: p.name })));
  $('prov-select').replaceChildren(...opts, group);
  const first = providerOf(selected()?.provider) || S.settings.providers[0];
  $('prov-select').value = first ? 'p:' + first.id : 'n:anthropic';
  $('system').value = S.settings.prompts.system || '';
  await pickProvider($('prov-select').value);
  $('settings').showModal();
}

$('prov-select').addEventListener('change', (e) => pickProvider(e.target.value));
$('settings-close').onclick = $('settings-cancel').onclick = () => $('settings').close();

$('settings-form').addEventListener('submit', async (e) => {
  e.preventDefault();
  if (!draft) return;
  const model = $('prov-model').value.trim();
  const p = { ...draft, name: $('prov-name').value.trim(), baseUrl: $('base-url').value.trim(), defaultModel: model };
  if (model && !p.models.some((m) => m.id === model)) p.models = [...p.models, { id: model }];
  const key = $('api-key').value.trim();
  $('settings-save').disabled = true;
  try {
    const res = await window.api.providerSave(p, key ? { key } : {});
    S.settings = res.settings;
    S.credentials = res.credentials;
    if ($('system').value !== (S.settings.prompts.system || '')) S.settings = await window.api.updateSettings({ prompts: { system: $('system').value } });
    if (!conv() && model && !selected()?.provider) pick = { provider: res.provider.id, model };
    $('settings').close();
    showError('');
    renderSidebar();
    renderModels();
  } catch (err) {
    showFormError(String(err));
  } finally {
    $('settings-save').disabled = false;
  }
});

$('prov-delete').onclick = async () => {
  if (!draft) return;
  try {
    const res = await window.api.providerDelete(draft.id); // Rust asks in a native dialog
    if (!res) return;
    S.settings = res.settings;
    S.credentials = res.credentials;
    if (pick?.provider === draft.id) pick = null;
    $('settings').close();
    renderSidebar();
    renderModels();
  } catch (err) { showFormError(String(err)); }
};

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
  if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); $('composer').requestSubmit(); }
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
$('open-settings').onclick = openSettings;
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

document.addEventListener('keydown', (e) => {
  const mod = e.ctrlKey || e.metaKey;
  if (mod && e.key.toLowerCase() === 'n') { e.preventDefault(); openChat(null); }
  else if (mod && e.key.toLowerCase() === 'b') { e.preventDefault(); $('toggle-side').click(); }
  else if (mod && e.key.toLowerCase() === 'k') { e.preventDefault(); $('search').focus(); }
  else if (e.key === 'Escape' && live && !document.querySelector('dialog[open], :popover-open')) window.api.stop(live.convId);
});

window.api.onConfirmQuit(async () => {
  if (await askConfirm('Quit Lumen?', 'A reply is still being written. Quitting stops it, and the unfinished reply is not saved.', 'Quit')) window.api.quit();
});

async function load() {
  const b = await window.api.bootstrap();
  S = { settings: b.settings, conversations: b.conversations, credentials: b.credentials, presets: b.presets, protocols: b.protocols };
  if (b.notices?.length) showError(b.notices.join(' '));
  return b;
}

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
  if (!S.settings.providers.length) openSettings();
})();
