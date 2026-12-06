// First-run welcome: when it shows and what a connection needs. The view is settings/Welcome.svelte.
import type { Step } from './bindings/Step';

type Like = { general: { onboarding: 'new' | 'skipped' | 'done' }; providers: unknown[] };

/** Only a fresh install that has neither finished nor skipped the welcome, and has no connection yet. */
export const shouldShow = (s: Like) => s.general.onboarding === 'new' && s.providers.length === 0;

/** Services shown first; the rest sit behind "More services". Ollama covers the no-key local case. */
export const FEATURED = ['openai', 'anthropic', 'gemini', 'openrouter', 'ollama'];

export function ordered<T extends { id: string }>(presets: T[]): { featured: T[]; more: T[] } {
  const featured = FEATURED.map((id) => presets.find((p) => p.id === id)).filter((p): p is T => !!p);
  return { featured, more: presets.filter((p) => !FEATURED.includes(p.id)) };
}

/** "Keys: platform.openai.com." in a preset description, as a host to point people to. */
export function keyHost(description: string): string {
  return description.match(/Keys:\s*([\w.-]+\.[a-z]{2,})/i)?.[1] ?? '';
}

export type Problems = { key?: string; baseUrl?: string; model?: string };

/** What the form is missing, said as what to do. Empty when it can be tried. */
export function check(d: { baseUrl: string; defaultModel: string; auth: { kind: string } }, key: string, opts: { needsBase: boolean; needsModel: boolean }): Problems {
  const p: Problems = {};
  if (d.auth.kind !== 'none' && !key.trim()) p.key = 'Paste the API key for this account.';
  if (opts.needsBase && !d.baseUrl.trim()) p.baseUrl = 'Enter the server address, such as http://localhost:11434/v1.';
  else if (d.baseUrl.trim() && !/^https?:\/\/\S+$/i.test(d.baseUrl.trim())) p.baseUrl = 'Start the address with http:// or https://.';
  if (opts.needsModel && !d.defaultModel.trim()) p.model = 'Enter a model ID, such as gpt-4o-mini.';
  return p;
}

/** The step that stopped the connection test, if any. Warnings and skips don't block saving. */
export const firstFailure = (steps: Step[]) => steps.find((s) => s.status === 'fail');
