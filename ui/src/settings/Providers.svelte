<script lang="ts">
  import { app } from './store.svelte.ts';
  import { editor, edit, fromPreset, showList, addAccount } from './editor.svelte.ts';
  import ProviderEditor from './ProviderEditor.svelte';
  import type { Provider } from '../lib/bindings/Provider';

  function status(p: Provider): { text: string; warn: boolean } {
    const c = app.credentials[p.id];
    if (!p.enabled) return { text: 'Off', warn: false };
    if (c?.needsReentry) return { text: 'Enter key again', warn: true };
    if (c?.hasKey || p.auth.kind === 'none') return { text: 'Ready', warn: false };
    return { text: 'No key', warn: true };
  }

  // Custom services are told apart by name, preset services by id (as in config.rs same_service).
  const keyOf = (p: Provider) => (p.service === 'custom' ? `custom:${p.name.toLowerCase()}` : p.service);
  const serviceName = (p: Provider) => (p.service === 'custom' ? p.name : app.presets.find((s) => s.id === p.service)?.name ?? p.name);

  let query = $state('');
  let open = $state<Record<string, boolean>>({});

  const groups = $derived.by(() => {
    const m = new Map<string, { key: string; name: string; accounts: Provider[] }>();
    for (const p of app.settings!.providers) {
      const k = keyOf(p);
      if (!m.has(k)) m.set(k, { key: k, name: serviceName(p), accounts: [] });
      m.get(k)!.accounts.push(p);
    }
    const q = query.trim().toLowerCase();
    return [...m.values()]
      .map((g) => ({ ...g, shown: q && !g.name.toLowerCase().includes(q) ? g.accounts.filter((p) => p.label.toLowerCase().includes(q)) : g.accounts }))
      .filter((g) => g.shown.length)
      .sort((a, b) => a.name.localeCompare(b.name));
  });

  function summary(accounts: Provider[]): { text: string; warn: boolean } {
    const warn = accounts.filter((p) => status(p).warn).length;
    if (warn) return { text: `${warn} need${warn === 1 ? 's' : ''} attention`, warn: true };
    return { text: accounts.some((p) => p.enabled) ? 'Ready' : 'Off', warn: false };
  }
</script>

{#if editor.view === 'edit' && editor.draft}
  <ProviderEditor />
{:else if editor.view === 'add'}
  <div class="s-actions"><button type="button" class="s-link" onclick={showList}>← All connections</button></div>
  <p class="s-intro">Pick a service. To add another account for a service you already use, open it in the list and choose “Add account”.</p>
  {#if editor.error}<div class="error" role="alert">{editor.error}</div>{/if}
  <div class="s-grid" aria-busy={editor.loading}>
    {#each app.presets as p (p.id)}
      <button type="button" disabled={editor.loading} onclick={() => fromPreset(p.id)}><b>{p.name}</b><span>{p.description}</span></button>
    {/each}
  </div>
{:else}
  {#if app.settings!.providers.length}
    {#if app.settings!.providers.length > 6}
      <input type="search" class="s-search" bind:value={query} placeholder="Search services and accounts" aria-label="Search services and accounts" autocomplete="off" />
    {/if}
    <ul class="s-list" aria-label="Services">
      {#each groups as g (g.key)}
        {@const one = g.accounts.length === 1}
        {@const expanded = !one && (open[g.key] || !!query.trim())}
        <li class="s-service">
          {#if one}
            {@const p = g.accounts[0]}
            {@const st = status(p)}
            <button type="button" onclick={() => edit(p)}>
              <span class="s-text"><b>{g.name}</b><span class="s-help">{p.label}</span></span>
              <span class="s-pill" class:warn={st.warn}>{st.text}</span>
            </button>
          {:else}
            {@const st = summary(g.accounts)}
            <button type="button" aria-expanded={expanded} onclick={() => (open[g.key] = !open[g.key])}>
              <span class="s-text"><b>{g.name}</b><span class="s-help">{g.accounts.length} accounts</span></span>
              <span class="s-pill" class:warn={st.warn}>{st.text}</span>
              <span class="s-chev" aria-hidden="true">{expanded ? '−' : '+'}</span>
            </button>
          {/if}
          {#if expanded}
            <ul class="s-accounts" aria-label="{g.name} accounts">
              {#each g.shown as p (p.id)}
                {@const st = status(p)}
                <li><button type="button" onclick={() => edit(p)}>
                  <span class="s-text"><b>{p.label}</b></span>
                  <span class="s-pill" class:warn={st.warn}>{st.text}</span>
                </button></li>
              {/each}
            </ul>
          {/if}
          {#if expanded || one}
            <button type="button" class="s-link s-add-account" onclick={() => addAccount(g.accounts[0])}>Add {g.name} account</button>
          {/if}
        </li>
      {:else}
        <li class="s-help">Nothing matches “{query}”.</li>
      {/each}
    </ul>
  {:else}
    <div class="s-note"><p><strong>No connections yet.</strong> Add one to start chatting. Your API key is stored in your system's credential store, never in Lumen's files.</p></div>
  {/if}
  <div class="s-actions"><button type="button" class="s-btn primary" onclick={() => { editor.error = ''; editor.view = 'add'; }}>Add service</button></div>
{/if}
