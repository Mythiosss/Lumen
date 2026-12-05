import { test } from 'node:test';
import assert from 'node:assert/strict';
import { effective, refresh, hint, details, summary, shortTokens, sourceText, today } from './facts.ts';

const docs = { value: true, source: 'docs' as const, checked: '2026-12-05' };

test('the user value wins without replacing the reported one', () => {
  const m = { facts: { context: { value: 1_000_000, source: 'docs' as const }, tools: docs }, own: { context: { value: 32000, source: 'user' as const } } };
  const f = effective(m);
  assert.equal(f.context?.value, 32000);
  assert.equal(f.tools?.source, 'docs');
  assert.equal(m.facts.context.value, 1_000_000, 'reported value kept for when the user clears theirs');
  assert.deepEqual(effective(undefined), {});
});

test('a fresh model list replaces listed facts, keeps docs it does not cover, never touches unknowns', () => {
  const saved = { context: { value: 8000, source: 'unrecorded' as const }, tools: docs };
  const f = refresh(saved, { context: { value: 131072, source: 'provider' as const }, imageInput: { value: false, source: 'provider' as const } }, '2026-12-06');
  assert.deepEqual(f.context, { value: 131072, source: 'provider', checked: '2026-12-06' });
  assert.deepEqual(f.tools, docs, 'docs stay where the list says nothing');
  assert.deepEqual(f.imageInput, { value: false, source: 'provider', checked: '2026-12-06' }, 'a reported "no" is kept as no');
  assert.equal(f.streaming, undefined, 'unknown stays unknown');
  assert.deepEqual(refresh(undefined, undefined, 'x'), {});
});

test('picker hint shows at most context and image input, only when known', () => {
  assert.equal(hint({}), '');
  assert.equal(hint({ context: { value: 128000, source: 'provider' }, imageInput: { value: true, source: 'docs' }, tools: docs }), '128K context · images');
  assert.equal(hint({ imageInput: { value: false, source: 'provider' } }), '', 'a "no" is not advertised in the row');
  assert.deepEqual([1_000_000, 1_048_576, 131072, 8192, 512].map(shortTokens), ['1M', '1M', '131K', '8K', '512']);
});

test('details list every fact with its source; unknown says so', () => {
  const d = details({ context: { value: 1_000_000, source: 'docs', checked: '2026-12-05' }, structured: { value: false, source: 'user' } });
  assert.deepEqual(d.map((x) => `${x.label}: ${x.value}`), ['Context: 1,000,000 tokens', 'Tool calling: Not known', 'Image input: Not known', 'Structured output (JSON schema): No', 'Streaming: Not known']);
  assert.equal(d[0].source, "the provider's documentation, 2026-12-05");
  assert.equal(d[3].source, 'set by you');
  assert.equal(d[1].source, '');
  assert.equal(sourceText({ source: 'unrecorded' }), 'saved earlier, source not recorded');
  assert.equal(today(new Date(2026, 11, 5)), '2026-12-05');
});

test('picker summary: known facts, then the unknown ones by name, then sources', () => {
  const s = summary({ context: { value: 131000, source: 'provider', checked: '2026-12-05' }, tools: docs, imageInput: { value: false, source: 'provider', checked: '2026-12-05' } });
  assert.equal(s.known, 'Context: 131,000 tokens · Tools: yes · Images: no. Not known: JSON schema, streaming.');
  assert.deepEqual(s.sources, ["The account's model list, 2026-12-05: context, images.", "The provider's documentation, 2026-12-05: tools."]);
  assert.deepEqual(summary({}), { known: 'Not known: context, tools, images, JSON schema, streaming.', sources: [] });
});
