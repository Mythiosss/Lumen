// The provider being edited. It survives switching sections, so nothing typed is lost before Save.
// The typed key and header values stay here only until Save or Cancel, then they are cleared.
import { api, message } from '../lib/api.ts';
import type { Provider } from '../lib/bindings/Provider';
import type { SecretInput } from '../lib/bindings/SecretInput';
import type { Step } from '../lib/bindings/Step';
import { app, took } from './store.svelte.ts';

export const editor = $state({
  view: 'list' as 'list' | 'add' | 'edit',
  draft: null as Provider | null,
  isNew: false,
  key: '',
  clearKey: false,
  headerValues: {} as Record<string, string>,
  steps: [] as Step[],
  testing: false,
  saving: false,
  loading: false,
  error: '',
});

function wipe() {
  editor.key = '';
  editor.clearKey = false;
  editor.headerValues = {};
  editor.steps = [];
  editor.error = '';
}

export function showList() {
  editor.view = 'list';
  editor.draft = null;
  wipe();
}

export function edit(p: Provider) {
  wipe();
  editor.draft = structuredClone($state.snapshot(p)) as Provider;
  editor.isNew = false;
  editor.view = 'edit';
}

/** A new account for the same service: the connection settings are copied, the key and label are not. */
export function addAccount(of: Provider) {
  wipe();
  const p = structuredClone($state.snapshot(of)) as Provider;
  p.id = '';
  p.label = '';
  p.enabled = true;
  editor.draft = p;
  editor.isNew = true;
  editor.view = 'edit';
}

export async function fromPreset(id: string) {
  wipe();
  editor.loading = true;
  try {
    editor.draft = await api.presetGet(id);
    editor.isNew = true;
    editor.view = 'edit';
  } catch (e) {
    editor.error = message(e);
  } finally {
    editor.loading = false;
  }
}

/** The provider as it would be saved: the default model is always in the model list. */
export function prepared(): Provider {
  const p = $state.snapshot(editor.draft!) as Provider;
  const model = p.defaultModel.trim();
  p.defaultModel = model;
  if (model && !p.models.some((m) => m.id === model)) p.models = [...p.models, { id: model, alias: '', facts: {}, own: {}, params: {} }];
  p.headers = p.headers.map((h) => h.trim()).filter(Boolean);
  p.query = p.query.filter((q) => q.name.trim());
  return p;
}

export function secret(): SecretInput {
  const headers: Record<string, string> = {};
  for (const [k, v] of Object.entries(editor.headerValues)) if (v.trim()) headers[k.trim()] = v;
  const s: SecretInput = { headers };
  if (editor.clearKey) s.clearKey = true;
  else if (editor.key.trim()) s.key = editor.key.trim();
  return s;
}

export async function saveDraft() {
  if (!editor.draft) return;
  editor.saving = true;
  editor.error = '';
  try {
    const res = await api.providerSave(prepared(), secret());
    took(res);
    showList();
  } catch (e) {
    editor.error = message(e);
  } finally {
    editor.saving = false;
  }
}

export async function test() {
  if (!editor.draft) return;
  editor.testing = true;
  editor.steps = [];
  editor.error = '';
  try {
    const p = prepared();
    editor.steps = await api.providerTest(p, secret(), p.defaultModel);
  } catch (e) {
    editor.error = message(e);
  } finally {
    editor.testing = false;
  }
}

export async function remove() {
  if (!editor.draft) return;
  try {
    const res = await api.providerDelete(editor.draft.id); // Rust asks in a native dialog
    if (!res) return;
    took(res);
    showList();
  } catch (e) {
    editor.error = message(e);
  }
}

export async function duplicate() {
  if (!editor.draft) return;
  try {
    const res = await api.providerDuplicate(editor.draft.id);
    took(res);
    edit(res.provider);
  } catch (e) {
    editor.error = message(e);
  }
}

export const keyState = (id: string) => app.credentials[id];
