import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sortChats, sections, uniqueName, fileSize } from './organize.ts';

const chats = [
  { id: 'a', title: 'beta', created: 1, updated: 50 },
  { id: 'b', title: 'Alpha', created: 3, updated: 10, folder: 'f1' },
  { id: 'c', title: 'chat 10', created: 2, updated: 30, folder: 'gone' },
  { id: 'd', title: 'chat 9', created: 2, updated: 30, folder: 'f2' },
];
const ids = (l: { id: string }[]) => l.map((c) => c.id).join('');

test('each sort mode, with a stable tie-break', () => {
  assert.equal(ids(sortChats(chats, 'updated')), 'acdb');
  assert.equal(ids(sortChats(chats, 'created')), 'bcda');
  assert.equal(ids(sortChats(chats, 'oldest')), 'acdb');
  assert.equal(ids(sortChats(chats, 'aToZ')), 'badc', 'case-insensitive, numbers in order');
  assert.equal(ids(sortChats(chats, 'zToA')), 'cdab');
  assert.equal(ids(sortChats(chats, 'bogus' as never)), 'acdb', 'unknown mode falls back');
});

test('folders A–Z, chats sorted inside, missing folder means Unfiled', () => {
  const folders = [{ id: 'f2', name: 'work' }, { id: 'f1', name: 'Home' }];
  const s = sections(chats, folders, 'updated', ['f2']);
  assert.deepEqual(s.map((x) => x.folder?.name ?? 'Unfiled'), ['Home', 'work', 'Unfiled']);
  assert.equal(ids(s[0].chats), 'b');
  assert.equal(s[1].collapsed, true);
  assert.equal(ids(s[2].chats), 'ac');
});

test('search shows only folders with matches and opens them', () => {
  const folders = [{ id: 'f2', name: 'work' }, { id: 'f1', name: 'Home' }];
  const s = sections(chats, folders, 'updated', ['f2'], 'CHAT 9');
  assert.deepEqual(s.map((x) => [x.folder?.id ?? '-', ids(x.chats), x.collapsed]), [['f2', 'd', false], ['-', '', false]]);
});

test('duplicate folder names stay distinct and ordered', () => {
  const s = sections([], [{ id: 'z', name: 'Same' }, { id: 'y', name: 'same' }], 'updated', []);
  assert.deepEqual(s.map((x) => x.folder?.id), ['y', 'z', undefined]);
  assert.equal(uniqueName('  Same  ', ['same', 'Same (2)']), 'Same (3)');
  assert.equal(uniqueName('x'.repeat(80), []).length, 60);
});

test('file sizes', () => {
  assert.equal(fileSize(900), '900 B');
  assert.equal(fileSize(2048), '2 KB');
  assert.equal(fileSize(3.5 * 1024 * 1024), '3.5 MB');
});
