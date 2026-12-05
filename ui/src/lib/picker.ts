// What the composer's model picker shows: every model of every turned-on account, grouped by service and
// account, with search and recent picks. Pure data, so it is tested without a window (picker.test.ts).
// An entry is always one account + one exact model id: a model listed by two accounts is two entries.

import { effective, type Facts } from './facts.ts';

type Model = { id: string; alias: string; facts?: Facts; own?: Facts };
type ProviderLike = { id: string; service: string; name: string; label: string; enabled: boolean; defaultModel: string; models: Model[]; auth?: { kind: string } };
type Cred = { hasKey?: boolean; needsReentry?: boolean };
type Ref = { provider?: string | null; model?: string | null } | null | undefined;

export type Entry = {
  provider: string;
  /** The exact provider model id sent with the request. */
  model: string;
  /** Display name: the alias when set, else the id. */
  name: string;
  serviceKey: string;
  serviceName: string;
  account: string;
  /** Why the account can't send now ("No key", "Enter key again"), or "" when it can. */
  problem: string;
  /** This account's facts for this model (the user's values first); empty when none are known. */
  facts: Facts;
};

export type Group = { key: string; name: string; accounts: { provider: string; label: string; entries: Entry[] }[] };

/** Custom services are told apart by name, preset services by id (as config.rs same_service does). */
export const serviceKey = (p: { service: string; name: string }) => (p.service === 'custom' ? `custom:${p.name.toLowerCase()}` : p.service);

export function entries(providers: ProviderLike[], presets: { id: string; name: string }[], creds: Record<string, Cred | undefined>): Entry[] {
  return providers.filter((p) => p.enabled).flatMap((p) => {
    const serviceName = p.service === 'custom' ? p.name : presets.find((s) => s.id === p.service)?.name ?? p.name;
    const c = creds[p.id];
    const problem = p.auth?.kind === 'none' ? '' : c?.needsReentry ? 'Enter key again' : c?.hasKey ? '' : 'No key';
    const ids = [...new Set([p.defaultModel, ...p.models.map((m) => m.id)].filter(Boolean))];
    return ids.map((id) => {
      const m = p.models.find((x) => x.id === id);
      return { provider: p.id, model: id, name: m?.alias || id, serviceKey: serviceKey(p), serviceName, account: p.label, problem, facts: effective(m) };
    });
  });
}

/** Every word of the query must appear in the model name or id, the service, or the account name. */
export function search(list: Entry[], query: string): Entry[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return list;
  return list.filter((e) => {
    const hay = `${e.name} ${e.model} ${e.serviceName} ${e.serviceKey} ${e.account}`.toLowerCase();
    return words.every((w) => hay.includes(w));
  });
}

/** Services in name order; accounts and models in the order they were added. */
export function group(list: Entry[]): Group[] {
  const by = new Map<string, Group>();
  for (const e of list) {
    let g = by.get(e.serviceKey);
    if (!g) by.set(e.serviceKey, (g = { key: e.serviceKey, name: e.serviceName, accounts: [] }));
    let a = g.accounts.find((x) => x.provider === e.provider);
    if (!a) g.accounts.push((a = { provider: e.provider, label: e.account, entries: [] }));
    a.entries.push(e);
  }
  return [...by.values()].sort((a, b) => a.name.localeCompare(b.name));
}

/** Recent picks that can still be chosen, newest first: the same account and model only. */
export function recent(refs: Ref[], list: Entry[], n = 3): Entry[] {
  const out: Entry[] = [];
  for (const r of refs) {
    const e = list.find((x) => x.provider === r?.provider && x.model === r?.model);
    if (e && !out.includes(e)) out.push(e);
    if (out.length === n) break;
  }
  return out;
}

/** How many accounts a service has, to decide whether account names need showing. */
export function accountsIn(providers: ProviderLike[], key: string): number {
  return providers.filter((p) => serviceKey(p) === key).length;
}
