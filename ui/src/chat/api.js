// The chat view's command wrappers; see docs/architecture/contract.md. Settings uses the typed ui/src/lib/api.ts.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const win = window.__TAURI__.window.getCurrentWindow();

window.api = {
  label: win.label,
  bootstrap: () => invoke('bootstrap'),
  updateSettings: (patch) => invoke('settings_update', { patch }),
  send: (convId, text, retry, provider, model, extra = {}) => invoke('chat_send', { convId, text, retry, provider, model, ...extra }),
  // Files and folders: Rust opens the pickers and keeps the paths; the view only holds ids.
  attachPick: () => invoke('attach_pick'),
  attachRetry: (retry) => invoke('attach_retry', { retry }),
  attachDiscard: (id) => invoke('attach_discard', { id }),
  attachPreview: (id) => invoke('attach_preview', { id }),
  onDropped: (fn) => listen('files:dropped', (e) => fn(e.payload)),
  onDragState: (fn) => win.onDragDropEvent((e) => fn(e.payload.type)),
  contextInfo: (convId, project, dirs, refresh = false) => invoke('context_info', { convId, project, dirs, refresh }),
  addFolder: (convId) => invoke('chat_add_folder', { convId }),
  removeFolder: (convId, folderId) => invoke('chat_remove_folder', { convId, folderId }),
  openFolder: (path) => invoke('folder_open', { path }),
  stop: (convId) => invoke('chat_stop', { convId }),
  updateChat: (id, patch) => invoke('chat_update', { id, patch }),
  /** Rust asks first; false when the person cancels. */
  deleteChat: (id) => invoke('chat_delete', { id }),
  newWindow: () => invoke('window_new'),
  copy: (text) => navigator.clipboard.writeText(text),
  memorySave: (memory) => invoke('memory_save', { memory }),
  // Experimental Sub-agents: the runs of the reply being written, each time one changes.
  onAgents: (fn) => listen('chat:agents', (e) => fn(e.payload.convId, e.payload.agents)),
  onDelta: (fn) => listen('chat:delta', (e) => fn(e.payload.convId, e.payload.delta)),
  // Changes made in another window; this window's own changes are already applied.
  onChanged: (fn) => listen('lumen:changed', (e) => e.payload.source !== win.label && fn(e.payload.what)),
};

// Links in replies open in the system browser, never inside the app.
document.addEventListener('click', (e) => {
  const a = e.target.closest('a[href]');
  if (!a) return;
  e.preventDefault();
  if (/^https?:\/\//.test(a.href)) invoke('plugin:opener|open_url', { url: a.href });
});

document.getElementById('win-min').onclick = () => win.minimize();
document.getElementById('win-max').onclick = () => win.toggleMaximize();
document.getElementById('win-close').onclick = () => win.close();
