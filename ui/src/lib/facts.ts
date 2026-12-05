// Model facts for one account: what each model can do and where Lumen learned it. A fact that is
// missing is unknown; it is shown as "not known", never as "no". Pure data, tested in facts.test.ts.

type Source = 'provider' | 'docs' | 'user' | 'unrecorded';
type Fact = { value: boolean; source: Source; checked?: string };
type Tokens = { value: number; source: Source; checked?: string };
export type Facts = { context?: Tokens; streaming?: Fact; tools?: Fact; imageInput?: Fact; structured?: Fact };
type Model = { facts?: Facts; own?: Facts };

/** The switches, in display order. */
export const FLAGS = [
  ['tools', 'Tool calling'],
  ['imageInput', 'Image input'],
  ['structured', 'Structured output (JSON schema)'],
  ['streaming', 'Streaming'],
] as const;
export type Flag = (typeof FLAGS)[number][0];

/** The facts Lumen uses: the user's own values first, then the reported ones. */
export function effective(m: Model | undefined): Facts {
  const out: Facts = { ...m?.facts };
  for (const [k, v] of Object.entries(m?.own ?? {})) if (v) (out as Record<string, unknown>)[k] = v;
  return out;
}

/**
 * Applies a fresh model list to a saved model of the same account. The list replaces what an
 * earlier list or an unrecorded value said; documentation facts stay where the list says nothing.
 * The user's own values live apart and are never touched.
 */
export function refresh(saved: Facts | undefined, found: Facts | undefined, today: string): Facts {
  const out: Facts = { ...saved };
  for (const [k, v] of Object.entries(found ?? {})) if (v) (out as Record<string, unknown>)[k] = { ...v, source: 'provider', checked: today };
  return out;
}

/** 1000000 → "1M", 131072 → "131K", 8192 → "8K". */
export function shortTokens(n: number): string {
  if (n >= 1_000_000) return `${+(n / 1_000_000).toFixed(n % 1_000_000 ? 1 : 0)}M`;
  if (n >= 1000) return `${Math.round(n / 1000)}K`;
  return String(n);
}

/** At most two short hints for a picker row, only from known facts: "128K context · images". */
export function hint(f: Facts): string {
  return [f.context && `${shortTokens(f.context.value)} context`, f.imageInput?.value && 'images'].filter(Boolean).join(' · ');
}

export function sourceText(s: { source: Source; checked?: string }): string {
  const text = { provider: "the account's model list", docs: "the provider's documentation", user: 'set by you', unrecorded: 'saved earlier, source not recorded' }[s.source];
  return s.checked && s.source !== 'user' ? `${text}, ${s.checked}` : text;
}

/** Every fact as a line for the detail view, unknown ones included. */
export function details(f: Facts): { label: string; value: string; source: string }[] {
  const ctx = f.context;
  return [
    { label: 'Context', value: ctx ? `${ctx.value.toLocaleString('en-US')} tokens` : 'Not known', source: ctx ? sourceText(ctx) : '' },
    ...FLAGS.map(([k, label]) => {
      const x = f[k];
      return { label, value: x ? (x.value ? 'Yes' : 'No') : 'Not known', source: x ? sourceText(x) : '' };
    }),
  ];
}

const SHORT: Record<string, string> = { Context: 'Context', 'Tool calling': 'Tools', 'Image input': 'Images', 'Structured output (JSON schema)': 'JSON schema', Streaming: 'Streaming' };

/**
 * The picker's compact form: known facts, then what is not known, then one line per source.
 * "Context: 131,000 tokens · Tools: yes. Not known: JSON schema, streaming." / "Set by you: context."
 */
export function summary(f: Facts): { known: string; sources: string[] } {
  const d = details(f);
  const known = d.filter((x) => x.source).map((x) => `${SHORT[x.label]}: ${x.value.toLowerCase()}`);
  const low = (label: string) => (SHORT[label].startsWith('JSON') ? SHORT[label] : SHORT[label].toLowerCase());
  const unknown = d.filter((x) => !x.source).map((x) => low(x.label));
  const text = [known.length && `${known.join(' · ')}.`, unknown.length && `Not known: ${unknown.join(', ')}.`].filter(Boolean).join(' ');
  const by = new Map<string, string[]>();
  for (const x of d) if (x.source) by.set(x.source, [...(by.get(x.source) ?? []), low(x.label)]);
  const cap = (s: string) => s[0].toUpperCase() + s.slice(1);
  return { known: text, sources: [...by].map(([src, labels]) => `${cap(src)}: ${labels.join(', ')}.`) };
}

/** Today as YYYY-MM-DD in local time, the format facts are stamped with. */
export const today = (d = new Date()) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
