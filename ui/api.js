// The only file that talks to Rust. One function per command; see docs/contract.md.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const win = window.__TAURI__.window.getCurrentWindow();

window.api = {
  label: win.label,
  bootstrap: () => invoke('bootstrap'),
  updateSettings: (patch) => invoke('settings_update', { patch }),
  presetGet: (id) => invoke('preset_get', { id }),
  providerSave: (provider, secret) => invoke('provider_save', { provider, secret }),
  providerDelete: (id) => invoke('provider_delete', { id }),
  providerTest: (provider, secret, model) => invoke('provider_test', { provider, secret, model }),
  send: (convId, text, retry, provider, model) => invoke('chat_send', { convId, text, retry, provider, model }),
  stop: (convId) => invoke('chat_stop', { convId }),
  updateChat: (id, patch) => invoke('chat_update', { id, patch }),
  deleteChat: (id) => invoke('chat_delete', { id }),
  quit: () => invoke('app_quit'),
  copy: (text) => navigator.clipboard.writeText(text),
  onDelta: (fn) => listen('chat:delta', (e) => fn(e.payload.convId, e.payload.delta)),
  // Changes made in another window; this window's own changes are already applied.
  onChanged: (fn) => listen('lumen:changed', (e) => e.payload.source !== win.label && fn(e.payload.what)),
  onConfirmQuit: (fn) => listen('app:confirm-quit', fn),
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
