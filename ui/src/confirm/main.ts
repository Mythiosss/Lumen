// The isolated confirmation window (see src-tauri/src/confirm.rs). It reads the request from Rust and
// answers it; Rust accepts answers only from this window.
import { mount } from 'svelte';
import { applyAppearance } from '../lib/appearance.ts';
import ConfirmDialog from '../lib/ConfirmDialog.svelte';
import '../lib/confirm-dialog.css';
import type { ConfirmRequest } from '../lib/bindings/ConfirmRequest';

type Invoke = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
const invoke = (window as unknown as { __TAURI__: { core: { invoke: Invoke } } }).__TAURI__.core.invoke;

const req = await invoke<ConfirmRequest>('confirm_request');
applyAppearance(req.appearance);
document.title = req.title;
mount(ConfirmDialog, {
  target: document.getElementById('root')!,
  props: {
    title: req.title,
    message: req.message,
    ok: req.ok,
    tone: req.tone,
    wide: req.wide,
    // Resolves once the action is done (Rust then closes this window) or rejects with its error.
    accept: () => invoke('confirm_answer', { id: req.id, accept: true }),
    cancel: () => void invoke('confirm_answer', { id: req.id, accept: false }),
  },
});
