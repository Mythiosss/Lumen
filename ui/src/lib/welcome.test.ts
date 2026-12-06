import { test } from 'node:test';
import assert from 'node:assert/strict';
import { shouldShow, ordered, keyHost, check, firstFailure } from './welcome.ts';

const s = (onboarding: 'new' | 'skipped' | 'done', providers = 0) => ({ general: { onboarding }, providers: Array(providers).fill({}) });

test('shows only for a fresh install with no connection', () => {
  assert.equal(shouldShow(s('new')), true);
  assert.equal(shouldShow(s('new', 1)), false, 'a returning user with a connection');
  assert.equal(shouldShow(s('skipped')), false, 'skipped stays skipped');
  assert.equal(shouldShow(s('done')), false);
});

test('featured services come first, in order, and the rest stay reachable', () => {
  const presets = ['groq', 'ollama', 'openai', 'custom', 'anthropic'].map((id) => ({ id }));
  const o = ordered(presets);
  assert.deepEqual(o.featured.map((p) => p.id), ['openai', 'anthropic', 'ollama']);
  assert.deepEqual(o.more.map((p) => p.id), ['groq', 'custom']);
});

test('finds where to get a key from the preset description', () => {
  assert.equal(keyHost('Chat Completions at api.openai.com. Keys: platform.openai.com.'), 'platform.openai.com');
  assert.equal(keyHost('A local Ollama server. No key needed.'), '');
});

test('validation names what to do and skips what the service does not need', () => {
  const d = (over = {}) => ({ baseUrl: '', defaultModel: 'm', auth: { kind: 'default' }, ...over });
  assert.deepEqual(check(d(), 'sk-x', { needsBase: false, needsModel: true }), {});
  assert.match(check(d(), '  ', { needsBase: false, needsModel: true }).key!, /Paste/);
  assert.deepEqual(check(d({ auth: { kind: 'none' } }), '', { needsBase: false, needsModel: true }), {}, 'no key for a local server');
  assert.match(check(d(), 'k', { needsBase: true, needsModel: false }).baseUrl!, /server address/);
  assert.match(check(d({ baseUrl: 'localhost:1234' }), 'k', { needsBase: false, needsModel: false }).baseUrl!, /http/);
  assert.match(check(d({ defaultModel: '' }), 'k', { needsBase: false, needsModel: true }).model!, /model ID/);
});

test('only a failed step blocks saving', () => {
  const st = (status: 'ok' | 'warn' | 'fail' | 'skip') => ({ id: 'auth' as const, label: 'Key', status, detail: '' });
  assert.equal(firstFailure([st('ok'), st('warn'), st('skip')]), undefined);
  assert.equal(firstFailure([st('ok'), st('fail')])?.status, 'fail');
});
