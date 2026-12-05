// Entry point. The chat view is still plain JS (moves to Svelte in a later phase); Settings is Svelte.
import { mount } from 'svelte';
import './lib/appearance.ts';
import './settings/settings.css';
import './lib/confirm-dialog.css';
import Settings from './settings/Settings.svelte';
import './chat/api.js';

const settings = mount(Settings, { target: document.getElementById('settings-root')! });
(window as unknown as { lumenSettings: typeof settings }).lumenSettings = settings;

await import('./chat/renderer.js');
