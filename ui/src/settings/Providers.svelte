<script lang="ts">
  import { app, protocolOf } from './store.svelte.ts';
  import { editor, edit, fromPreset, showList } from './editor.svelte.ts';
  import ProviderEditor from './ProviderEditor.svelte';
  import type { Provider } from '../lib/bindings/Provider';

  function status(p: Provider): { text: string; warn: boolean } {
    const c = app.credentials[p.id];
    if (!p.enabled) return { text: 'Off', warn: false };
    if (c?.needsReentry) return { text: 'Enter key again', warn: true };
    if (c?.hasKey || p.auth.kind === 'none') return { text: 'Ready', warn: false };
    return { text: 'No key', warn: true };
  }
</script>

{#if editor.view === 'edit' && editor.draft}
  <ProviderEditor />
{:else if editor.view === 'add'}
  <div class="s-actions"><button type="button" class="s-link" onclick={showList}>← All providers</button></div>
  <p class="s-intro">Pick a service. Anything that speaks the OpenAI, Anthropic or Gemini API works through “OpenAI-compatible” or by changing the base URL.</p>
  {#if editor.error}<div class="error" role="alert">{editor.error}</div>{/if}
  <div class="s-grid" aria-busy={editor.loading}>
    {#each app.presets as p (p.id)}
      <button type="button" disabled={editor.loading} onclick={() => fromPreset(p.id)}><b>{p.name}</b><span>{p.description}</span></button>
    {/each}
  </div>
{:else}
  {#if app.settings!.providers.length}
    <ul class="s-list" aria-label="Providers">
      {#each app.settings!.providers as p (p.id)}
        {@const st = status(p)}
        <li>
          <button type="button" onclick={() => edit(p)}>
            <span class="s-text"><b>{p.name}</b><span class="s-help">{protocolOf(p.protocol)?.label ?? p.protocol}{p.baseUrl ? ` · ${p.baseUrl}` : ''}</span></span>
            <span class="s-pill" class:warn={st.warn}>{st.text}</span>
          </button>
        </li>
      {/each}
    </ul>
  {:else}
    <div class="s-note"><p><strong>No providers yet.</strong> Add one to start chatting. Your API key is stored in your system's credential store, never in Lumen's files.</p></div>
  {/if}
  <div class="s-actions"><button type="button" class="s-btn primary" onclick={() => { editor.error = ''; editor.view = 'add'; }}>Add provider</button></div>
{/if}
