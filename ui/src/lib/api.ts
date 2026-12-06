// Typed wrappers for the commands the Settings UI uses. Types come from Rust (bindings/).
// API keys only ever travel UI -> Rust inside SecretInput; nothing here returns one.
import type { About } from './bindings/About';
import type { Bootstrap } from './bindings/Bootstrap';
import type { DataInfo } from './bindings/DataInfo';
import type { LogEntry } from './bindings/LogEntry';
import type { ModelInfo } from './bindings/ModelInfo';
import type { Provider } from './bindings/Provider';
import type { ProviderSaved } from './bindings/ProviderSaved';
import type { ProvidersChanged } from './bindings/ProvidersChanged';
import type { SecretInput } from './bindings/SecretInput';
import type { SettingsView } from './bindings/SettingsView';
import type { Step } from './bindings/Step';
import type { Project } from './bindings/Project';
import type { Status } from './bindings/Status';
import type { Memory } from './bindings/Memory';
import type { Scope } from './bindings/Scope';

type Tauri = {
  core: { invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> };
  event: { listen(name: string, fn: (e: { payload: any }) => void): Promise<() => void> };
  window: { getCurrentWindow(): { label: string } };
};
// Looked up on each call (not cached) so the end-to-end test can simulate failures.
const tauri = () => (window as unknown as { __TAURI__: Tauri }).__TAURI__;
const invoke = <T>(cmd: string, args?: Record<string, unknown>) => tauri().core.invoke<T>(cmd, args);
const label = tauri().window.getCurrentWindow().label;

export type Section = 'general' | 'appearance' | 'shortcuts' | 'behavior' | 'prompts' | 'privacy';

export const api = {
  bootstrap: () => invoke<Bootstrap>('bootstrap'),
  updateSettings: (patch: Record<string, unknown>) => invoke<SettingsView>('settings_update', { patch }),
  resetSettings: (section: Section) => invoke<SettingsView>('settings_reset', { section }),
  presetGet: (id: string) => invoke<Provider>('preset_get', { id }),
  providerSave: (provider: Provider, secret: SecretInput) => invoke<ProviderSaved>('provider_save', { provider, secret }),
  providerDelete: (id: string) => invoke<ProvidersChanged | null>('provider_delete', { id }),
  providerDuplicate: (id: string) => invoke<ProviderSaved>('provider_duplicate', { id }),
  providerTest: (provider: Provider, secret: SecretInput, model: string) => invoke<Step[]>('provider_test', { provider, secret, model }),
  modelsFetch: (provider: Provider, secret: SecretInput) => invoke<ModelInfo[]>('models_fetch', { provider, secret }),
  dataInfo: () => invoke<DataInfo>('data_info'),
  dataExport: (format: 'json' | 'markdown') => invoke<string | null>('data_export', { format }),
  dataImport: () => invoke<number | null>('data_import'),
  dataBackup: () => invoke<string | null>('data_backup'),
  dataRestore: () => invoke<{ conversations: number; providers: number } | null>('data_restore'),
  clearHistory: () => invoke<boolean>('data_clear_history'),
  clearCache: () => invoke<void>('data_clear_cache'),
  credentialsClear: () => invoke<ProvidersChanged | null>('credentials_clear'),
  deleteAll: () => invoke<boolean>('data_delete_all'),
  openFolder: () => invoke<void>('data_open_folder'),
  netlog: () => invoke<LogEntry[]>('netlog_get'),
  netlogClear: () => invoke<void>('netlog_clear'),
  about: () => invoke<About>('about'),
  projectSave: (project: Project) => invoke<[SettingsView, string]>('project_save', { project }),
  /** Rust asks first; false when the person cancels. */
  projectDelete: (id: string) => invoke<boolean>('project_delete', { id }),
  /** Rust opens the folder picker; null when the person cancels. */
  projectAddFolder: (id: string) => invoke<SettingsView | null>('project_add_folder', { id }),
  projectRemoveFolder: (id: string, folderId: string) => invoke<SettingsView>('project_remove_folder', { id, folderId }),
  folderStatus: (path: string, refresh = false) => invoke<Status>('folder_status', { path, refresh }),
  folderOpen: (path: string) => invoke<void>('folder_open', { path }),
  memoryList: () => invoke<Memory[]>('memory_list'),
  memorySave: (memory: Memory) => invoke<Memory>('memory_save', { memory }),
  memoryDelete: (id: string) => invoke<void>('memory_delete', { id }),
  memoryClear: (scope: Scope, project: string) => invoke<number>('memory_clear', { scope, project }),
  /** Changes made in another window. */
  onChanged: (fn: () => void) =>
    tauri().event.listen('lumen:changed', (e) => e.payload.source !== label && fn()),
};

/** Rejections are user-facing strings from Rust; anything else is turned into one. */
export const message = (e: unknown) => (typeof e === 'string' ? e : e instanceof Error ? e.message : String(e));
