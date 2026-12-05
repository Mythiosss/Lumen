import { test } from 'node:test';
import assert from 'node:assert/strict';
import { modelLabel, replyTag } from './models.ts';

const providers = [
  { id: 'p1', name: 'OpenAI', enabled: true, models: [{ id: 'gpt-x', alias: 'GPT X' }, { id: 'raw', alias: '' }] },
  { id: 'p2', name: 'Local', enabled: false, models: [{ id: 'llama', alias: '' }] },
];

test('an available model shows its alias and provider', () => {
  assert.deepEqual(modelLabel({ provider: 'p1', model: 'gpt-x' }, providers), { name: 'GPT X', note: 'OpenAI', available: true });
  assert.equal(replyTag({ provider: 'p1', model: 'raw' }, providers), 'raw');
});

test('a deleted provider is explained, never a bare model ID (regression)', () => {
  const l = modelLabel({ provider: 'gone', model: 'gpt-x' }, providers);
  assert.equal(l.available, false);
  assert.equal(l.note, 'provider removed');
  assert.equal(replyTag({ provider: 'gone', model: 'gpt-x' }, providers), 'gpt-x · provider removed');
  assert.equal(replyTag({ model: 'old-model' }, providers), 'old-model · provider removed');
});

test('a turned-off provider is explained', () => {
  assert.equal(replyTag({ provider: 'p2', model: 'llama' }, providers), 'llama · Local is turned off');
});

test('no model gives an empty label', () => {
  assert.equal(replyTag(null, providers), '');
  assert.equal(modelLabel({ provider: 'p1', model: '' }, providers).name, '');
});

test('names the account when one is set', () => {
  const ps = [{ id: 'a', name: 'OpenAI', label: 'Work', enabled: true, models: [] }, { id: 'b', name: 'OpenAI', label: 'Home', enabled: false, models: [] }];
  assert.equal(modelLabel({ provider: 'a', model: 'm' }, ps).note, 'OpenAI · Work');
  assert.equal(modelLabel({ provider: 'b', model: 'm' }, ps).note, 'OpenAI · Home is turned off');
});
