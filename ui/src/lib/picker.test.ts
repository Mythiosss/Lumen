import { test } from 'node:test';
import assert from 'node:assert/strict';
import { entries, search, group, recent, accountsIn } from './picker.ts';

const m = (id: string, alias = '') => ({ id, alias });
const providers = [
  { id: 'o1', service: 'openai', name: 'OpenAI', label: 'Personal', enabled: true, defaultModel: 'gpt-5', models: [m('gpt-5', 'GPT-5'), m('gpt-5-mini')] },
  { id: 'o2', service: 'openai', name: 'OpenAI', label: 'Work', enabled: true, defaultModel: 'gpt-5', models: [m('gpt-5')] },
  { id: 'g1', service: 'gemini', name: 'Google Gemini', label: 'School', enabled: true, defaultModel: 'gemini-3-pro', models: [] },
  { id: 'r1', service: 'openrouter', name: 'OpenRouter', label: 'Main', enabled: true, defaultModel: 'openai/gpt-5', models: [m('openai/gpt-5')] },
  { id: 'x1', service: 'custom', name: 'Home box', label: 'Main', enabled: false, defaultModel: 'llama', models: [] },
  { id: 'l1', service: 'ollama', name: 'Ollama', label: 'Main', enabled: true, defaultModel: 'llama3', models: [], auth: { kind: 'none' } },
];
const presets = [{ id: 'openai', name: 'OpenAI' }, { id: 'gemini', name: 'Google Gemini' }, { id: 'openrouter', name: 'OpenRouter' }, { id: 'ollama', name: 'Ollama' }];
const creds = { o1: { hasKey: true }, o2: { hasKey: true, needsReentry: true }, g1: { hasKey: true }, r1: {} };
const all = entries(providers, presets, creds);

test('one entry per account and exact model id; turned-off accounts are left out', () => {
  assert.deepEqual(all.map((e) => `${e.provider}/${e.model}`), ['o1/gpt-5', 'o1/gpt-5-mini', 'o2/gpt-5', 'g1/gemini-3-pro', 'r1/openai/gpt-5', 'l1/llama3']);
  assert.equal(all[0].name, 'GPT-5', 'alias for display');
  assert.equal(all[0].model, 'gpt-5', 'the id stays exact');
});

test('account problems are reported, never hidden', () => {
  const p = Object.fromEntries(all.map((e) => [e.provider, e.problem]));
  assert.deepEqual(p, { o1: '', o2: 'Enter key again', g1: '', r1: 'No key', l1: '' });
});

test('search: model, service, account, partial and case-insensitive, all words must match', () => {
  const ids = (q: string) => search(all, q).map((e) => `${e.provider}/${e.model}`);
  assert.deepEqual(ids('school'), ['g1/gemini-3-pro']);
  assert.deepEqual(ids('OPENAI'), ['o1/gpt-5', 'o1/gpt-5-mini', 'o2/gpt-5', 'r1/openai/gpt-5'], 'service, and the upstream id on OpenRouter');
  assert.deepEqual(ids('gpt'), ['o1/gpt-5', 'o1/gpt-5-mini', 'o2/gpt-5', 'r1/openai/gpt-5']);
  assert.deepEqual(ids('gpt work'), ['o2/gpt-5']);
  assert.deepEqual(ids('5-mi'), ['o1/gpt-5-mini']);
  assert.deepEqual(ids('mini'), ['o1/gpt-5-mini', 'g1/gemini-3-pro'], 'substring match: "gemini" contains "mini"');
  assert.deepEqual(ids('nothing like this'), []);
  assert.equal(search(all, '   ').length, all.length);
});

test('grouped by service in name order, accounts kept apart', () => {
  const g = group(all);
  assert.deepEqual(g.map((x) => x.name), ['Google Gemini', 'Ollama', 'OpenAI', 'OpenRouter']);
  assert.deepEqual(g[2].accounts.map((a) => [a.label, a.entries.length]), [['Personal', 2], ['Work', 1]]);
});

test('recent keeps the account: the same model on another account is a different pick', () => {
  const r = recent([{ provider: 'o2', model: 'gpt-5' }, { provider: 'gone', model: 'x' }, { provider: 'o2', model: 'gpt-5' }, { provider: 'o1', model: 'gpt-5' }], all);
  assert.deepEqual(r.map((e) => `${e.provider}/${e.model}`), ['o2/gpt-5', 'o1/gpt-5'], 'stale and duplicate picks are dropped');
});

test('facts belong to the account: the same model id on two accounts keeps its own facts', () => {
  const ctx = (n: number) => ({ context: { value: n, source: 'provider' as const } });
  const two = [
    { ...providers[0], models: [{ id: 'gpt-5', alias: '', facts: ctx(400000) }] },
    { ...providers[1], models: [{ id: 'gpt-5', alias: '', facts: ctx(128000), own: { imageInput: { value: true, source: 'user' as const } } }] },
  ];
  const [a, b] = entries(two, presets, creds);
  assert.deepEqual([a.facts.context?.value, b.facts.context?.value], [400000, 128000]);
  assert.equal(a.facts.imageInput, undefined, "another account's value never leaks in");
  assert.equal(b.facts.imageInput?.source, 'user');
  assert.deepEqual(all.find((e) => e.provider === 'g1')!.facts, {}, 'a default model with no saved facts is unknown');
});

test('custom services group by name; account counts per service', () => {
  assert.equal(accountsIn(providers, 'openai'), 2);
  assert.equal(accountsIn(providers, 'custom:home box'), 1);
});

test('a 50-account catalog filters quickly', () => {
  const many = Array.from({ length: 50 }, (_, i) => ({ id: `p${i}`, service: `s${i % 12}`, name: `Service ${i % 12}`, label: `Account ${i}`, enabled: true, defaultModel: `model-${i}-0`, models: Array.from({ length: 6 }, (_, j) => m(`model-${i}-${j}`)) }));
  const list = entries(many, [], {});
  assert.equal(list.length, 300);
  const t = performance.now();
  for (let i = 0; i < 100; i++) search(list, `account ${i % 50} model`);
  assert.ok((performance.now() - t) / 100 < 5, 'under 5 ms per search');
});
