import type { Appearance } from './bindings/Appearance';

// Applies the Appearance settings to the page. "System" follows the OS and changes with it.
const systemDark = matchMedia('(prefers-color-scheme: dark)');
let current: Appearance = { theme: 'system', font: 'geist', fontSize: 15, uiScale: 100 };

export function applyAppearance(a: Appearance = current) {
  current = a;
  const root = document.documentElement;
  root.dataset.theme = a.theme === 'system' ? (systemDark.matches ? 'dark' : 'light') : a.theme;
  root.dataset.font = a.font;
  root.style.setProperty('--reply-size', `${a.fontSize}px`);
  root.style.zoom = a.uiScale === 100 ? '' : String(a.uiScale / 100);
}

systemDark.addEventListener('change', () => applyAppearance());
applyAppearance();
