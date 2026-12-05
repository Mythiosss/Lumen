// The chat view's command wrappers; see docs/contract.md. Settings uses the typed ui/src/lib/api.ts.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const win = window.__TAURI__.window.getCurrentWindow();

window.api = {
  label: win.label,
  bootstrap: () => invoke('bootstrap'),
  updateSettings: (patch) => invoke('settings_update', { patch }),
  send: (convId, text, retry, provider, model) => invoke('chat_send', { convId, text, retry, provider, model }),
  stop: (convId) => invoke('chat_stop', { convId }),
  updateChat: (id, patch) => invoke('chat_update', { id, patch }),
  /** Rust asks first; false when the person cancels. */
  deleteChat: (id) => invoke('chat_delete', { id }),
  newWindow: () => invoke('window_new'),
  copy: (text) => navigator.clipboard.writeText(text),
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
