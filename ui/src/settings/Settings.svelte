<script lang="ts">
  import type { Component } from 'svelte';
  import { app, load } from './store.svelte.ts';
  import { api } from '../lib/api.ts';
  import General from './General.svelte';
  import Appearance from './Appearance.svelte';
  import Shortcuts from './Shortcuts.svelte';
  import Providers from './Providers.svelte';
  import Models from './Models.svelte';
  import Behavior from './Behavior.svelte';
  import Prompts from './Prompts.svelte';
  import Projects from './Projects.svelte';
  import Tools from './Tools.svelte';
  import Experimental from './Experimental.svelte';
  import Data from './Data.svelte';
  import Privacy from './Privacy.svelte';
  import About from './About.svelte';

  const sections: { id: string; label: string; view: Component }[] = [
    { id: 'general', label: 'General', view: General },
    { id: 'appearance', label: 'Appearance', view: Appearance },
    { id: 'shortcuts', label: 'Shortcuts', view: Shortcuts },
    { id: 'providers', label: 'Connections', view: Providers },
    { id: 'models', label: 'Models', view: Models },
    { id: 'behavior', label: 'AI Behavior', view: Behavior },
    { id: 'prompts', label: 'Instructions & Prompts', view: Prompts },
    { id: 'projects', label: 'Projects', view: Projects },
    { id: 'tools', label: 'Tools & Integrations', view: Tools },
    { id: 'experimental', label: 'Experimental', view: Experimental },
    { id: 'data', label: 'Data & Storage', view: Data },
    { id: 'privacy', label: 'Privacy & Security', view: Privacy },
    { id: 'about', label: 'About Lumen', view: About },
  ];

  let dialog: HTMLDialogElement;
  let current = $state('general');
  const active = $derived(sections.find((s) => s.id === current) ?? sections[0]);

  export function open(section?: string) {
    if (section && sections.some((s) => s.id === section)) current = section;
    app.save = { state: 'idle', message: '' };
    load();
    if (!dialog.open) dialog.showModal();
    queueMicrotask(() => (dialog.querySelector('[aria-current="page"]') as HTMLElement | null)?.focus());
  }

  export const isOpen = () => dialog?.open ?? false;

  // Another window changed something: refresh while open.
  api.onChanged(() => dialog?.open && load());

  function navKeys(e: KeyboardEvent) {
    const i = sections.findIndex((s) => s.id === current);
    const next = e.key === 'ArrowDown' ? i + 1 : e.key === 'ArrowUp' ? i - 1 : e.key === 'Home' ? 0 : e.key === 'End' ? sections.length - 1 : -2;
    if (next === -2) return;
    e.preventDefault();
    current = sections[(next + sections.length) % sections.length].id;
    queueMicrotask(() => (dialog.querySelector('[aria-current="page"]') as HTMLElement | null)?.focus());
  }
</script>

<dialog class="settings" bind:this={dialog} aria-labelledby="s-title">
  <div class="s-shell">
    <nav class="s-nav" aria-label="Settings sections">
      <h2 id="s-title">Settings</h2>
      {#each sections as s (s.id)}
        <button type="button" data-section={s.id} aria-current={current === s.id ? 'page' : undefined}
          tabindex={current === s.id ? 0 : -1} onclick={() => (current = s.id)} onkeydown={navKeys}>{s.label}</button>
      {/each}
    </nav>
    <section class="s-pane" aria-labelledby="s-pane-title">
      <header class="s-head">
        <h3 id="s-pane-title">{active.label}</h3>
        <span class="s-status" role="status" aria-live="polite">
          {app.save.state === 'saving' ? 'Saving…' : app.save.state === 'saved' ? 'Saved' : ''}
        </span>
        <button type="button" class="icon-btn" aria-label="Close settings" onclick={() => dialog.close()}>
          <svg class="i"><use href="#i-x" /></svg>
        </button>
      </header>
      <div class="s-body">
        {#if app.save.state === 'error'}
          <div class="error" role="alert">{app.save.message}</div>
        {/if}
        {#if app.status === 'error'}
          <div class="error s-load-error" role="alert">
            <span>Settings could not be loaded: {app.loadError}</span>
            <button type="button" class="s-btn" onclick={load}>Try again</button>
          </div>
        {/if}
        {#if app.settings}
          {#key `${current}:${app.rev}`}
            <active.view />
          {/key}
        {:else if app.status === 'loading'}
          <div class="s-state" aria-busy="true">Loading settings…</div>
        {/if}
      </div>
    </section>
  </div>
</dialog>
