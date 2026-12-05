import { test } from 'node:test';
import assert from 'node:assert/strict';
import { actionFor, comboFromEvent, formatCombo } from './shortcuts.ts';

const ev = (key: string, code: string, mods: Partial<{ ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean }> = {}) =>
  ({ key, code, ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, ...mods });

test('builds combinations in a fixed order from the physical key', () => {
  assert.equal(comboFromEvent(ev('k', 'KeyK', { ctrlKey: true })), 'Mod+K');
  assert.equal(comboFromEvent(ev('K', 'KeyK', { metaKey: true, shiftKey: true, altKey: true })), 'Mod+Alt+Shift+K');
  assert.equal(comboFromEvent(ev('!', 'Digit1', { ctrlKey: true, shiftKey: true })), 'Mod+Shift+1');
  assert.equal(comboFromEvent(ev(',', 'Comma', { ctrlKey: true })), 'Mod+,');
  assert.equal(comboFromEvent(ev('Escape', 'Escape')), 'Escape');
  assert.equal(comboFromEvent(ev('Enter', 'Enter', { ctrlKey: true })), 'Mod+Enter');
});

test('a bare modifier is not a combination yet', () => {
  assert.equal(comboFromEvent(ev('Control', 'ControlLeft', { ctrlKey: true })), null);
  assert.equal(comboFromEvent(ev('Shift', 'ShiftLeft', { shiftKey: true })), null);
});

test('finds the bound action, ignoring case, and skips disabled ones', () => {
  const map = { newChat: 'Mod+N', search: 'mod+k', send: '' };
  assert.equal(actionFor(ev('n', 'KeyN', { ctrlKey: true }), map), 'newChat');
  assert.equal(actionFor(ev('k', 'KeyK', { ctrlKey: true }), map), 'search');
  assert.equal(actionFor(ev('Enter', 'Enter', { ctrlKey: true }), map), null);
  assert.equal(actionFor(ev('n', 'KeyN'), map), null);
});

test('formats for the platform', () => {
  assert.equal(formatCombo('Mod+Shift+N', 'windows'), 'Ctrl + Shift + N');
  assert.equal(formatCombo('Mod+Alt+K', 'macos'), '⌘ + ⌥ + K');
  assert.equal(formatCombo('', 'windows'), 'Off');
});
