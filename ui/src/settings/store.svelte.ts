// Settings state. Rust owns every value and validates every change; this only mirrors what Rust
// returned last. No API key is ever in here: credentials are presence flags only.
import { api, message } from '../lib/api.ts';
import { applyAppearance } from '../lib/appearance.ts';
import type { CredentialState } from '../lib/bindings/CredentialState';
import type { PresetInfo } from '../lib/bindings/PresetInfo';
import type { ProtocolInfo } from '../lib/bindings/ProtocolInfo';
import type { SettingsView } from '../lib/bindings/SettingsView';

export type Credentials = { [id: string]: CredentialState };

export const app = $state({
  status: 'loading' as 'loading' | 'ready' | 'error',
  loadError: '',
  settings: null as SettingsView | null,
  credentials: {} as Credentials,
  presets: [] as PresetInfo[],
  protocols: [] as ProtocolInfo[],
  os: '',
  save: { state: 'idle' as 'idle' | 'saving' | 'saved' | 'error', message: '' },
  /** Bumped when a change is rejected, so controls re-render from the saved values. */
  rev: 0,
});

/** Tells the chat view (same window) that settings changed. */
export const announce = () => window.dispatchEvent(new CustomEvent('lumen:settings-changed'));

export async function load() {
  if (!app.settings) app.status = 'loading';
  try {
    const b = await api.bootstrap();
    app.settings = b.settings;
    app.credentials = b.credentials as Credentials;
    app.presets = b.presets;
    app.protocols = b.protocols;
    app.os = b.os;
    app.status = 'ready';
  } catch (e) {
    app.loadError = message(e);
    app.status = 'error';
  }
}

let clear = 0;
function status(state: typeof app.save.state, msg = '') {
  app.save = { state, message: msg };
  clearTimeout(clear);
  if (state === 'saved') clear = window.setTimeout(() => (app.save = { state: 'idle', message: '' }), 1600);
}

export function failed(e: unknown) {
  status('error', message(e));
  app.rev++;
}

/** Auto-save for everything except providers. Returns false if Rust rejected the change. */
export async function save(patch: Record<string, unknown>): Promise<boolean> {
  status('saving');
  try {
    app.settings = await api.updateSettings(patch);
    applyAppearance(app.settings.appearance);
    status('saved');
    announce();
    return true;
  } catch (e) {
    failed(e);
    return false;
  }
}

export async function reset(section: Parameters<typeof api.resetSettings>[0]) {
  status('saving');
  try {
    app.settings = await api.resetSettings(section);
    applyAppearance(app.settings.appearance);
    app.rev++;
    status('saved');
    announce();
    return true;
  } catch (e) {
    failed(e);
    return false;
  }
}

/** After a provider command: take Rust's new settings and credential flags. */
export function took(res: { settings: SettingsView; credentials: Credentials | { [k: string]: CredentialState | undefined } }) {
  app.settings = res.settings;
  app.credentials = res.credentials as Credentials;
  status('saved');
  announce();
}

export const providerName = (id: string) => app.settings?.providers.find((p) => p.id === id)?.name ?? '';
export const protocolOf = (id: string) => app.protocols.find((p) => p.id === id);
