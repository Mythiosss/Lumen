// How a chat's model is shown. A chat keeps its model after its provider is deleted or turned
// off, so the label must say why that model can no longer be used instead of showing a bare ID.

type ProviderLike = { id: string; name: string; label?: string; enabled: boolean; models: { id: string; alias: string }[] };
type Ref = { provider?: string | null; model?: string | null } | null | undefined;

export type ModelLabel = {
  /** Display name: the alias when set, else the model ID. */
  name: string;
  /** Why the model can't be used, or the service and account ("OpenAI · Work") when it can. */
  note: string;
  available: boolean;
};

export function modelLabel(ref: Ref, providers: ProviderLike[]): ModelLabel {
  const model = ref?.model ?? '';
  if (!model) return { name: '', note: '', available: false };
  const p = providers.find((x) => x.id === ref?.provider);
  if (!p) return { name: model, note: 'provider removed', available: false };
  const name = p.models.find((m) => m.id === model)?.alias || model;
  if (!p.enabled) return { name, note: `${p.label ? `${p.name} · ${p.label}` : p.name} is turned off`, available: false };
  return { name, note: p.label ? `${p.name} · ${p.label}` : p.name, available: true };
}

/** One line for a reply's footer, such as "gpt-4o · provider removed". */
export function replyTag(ref: Ref, providers: ProviderLike[]): string {
  const l = modelLabel(ref, providers);
  if (!l.name) return '';
  return l.available ? l.name : `${l.name} · ${l.note}`;
}
