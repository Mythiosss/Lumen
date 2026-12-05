// Key combinations are stored as "Mod+Shift+K": Mod is Ctrl (Windows, Linux) or Cmd (macOS).

type KeyEventLike = { key: string; code: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean };

const MODIFIERS = new Set(['Control', 'Shift', 'Alt', 'Meta', 'AltGraph', 'OS']);

/** The combination a key press makes, or null while only modifiers are held. */
export function comboFromEvent(e: KeyEventLike): string | null {
  if (MODIFIERS.has(e.key)) return null;
  // Use the physical key for letters and digits, so Shift+1 is "Shift+1", not "Shift+!".
  let key = e.code.startsWith('Key') ? e.code.slice(3) : e.code.startsWith('Digit') ? e.code.slice(5) : e.key;
  if (key === ' ') key = 'Space';
  if (key.length === 1) key = key.toUpperCase();
  const parts = [];
  if (e.ctrlKey || e.metaKey) parts.push('Mod');
  if (e.altKey) parts.push('Alt');
  if (e.shiftKey) parts.push('Shift');
  return [...parts, key].join('+');
}

export const sameCombo = (a: string, b: string) => !!a && a.toLowerCase() === b.toLowerCase();

/** The action bound to this key press, if any. */
export function actionFor(e: KeyEventLike, map: Record<string, string>): string | null {
  const combo = comboFromEvent(e);
  if (!combo) return null;
  return Object.keys(map).find((action) => sameCombo(map[action], combo)) ?? null;
}

export function formatCombo(combo: string, os: string): string {
  if (!combo) return 'Off';
  return combo.split('+').map((k) => (k === 'Mod' ? (os === 'macos' ? '⌘' : 'Ctrl') : k === 'Alt' && os === 'macos' ? '⌥' : k)).join(' + ');
}

export const ACTIONS: { id: string; label: string }[] = [
  { id: 'newChat', label: 'New chat' },
  { id: 'search', label: 'Search chats' },
  { id: 'settings', label: 'Open settings' },
  { id: 'newWindow', label: 'New window' },
  { id: 'send', label: 'Send message' },
  { id: 'stop', label: 'Stop reply' },
  { id: 'copyLast', label: 'Copy last reply' },
  { id: 'toggleSidebar', label: 'Show or hide sidebar' },
];
