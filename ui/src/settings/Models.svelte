<script lang="ts">
  import { app, save, took, failed } from './store.svelte.ts';
  import { api, message } from '../lib/api.ts';
  import type { Provider } from '../lib/bindings/Provider';
  import type { ModelInfo } from '../lib/bindings/ModelInfo';

  const providers = $derived(app.settings!.providers);
  const def = $derived(app.settings!.defaultModel);
  const caps = { text: true, vision: false, imageInput: false, tools: false, structured: false, reasoning: false, audioInput: false, audioOutput: false, fileInput: false };

  let adding = $state<Record<string, string>>({});
  let found = $state<Record<string, { busy: boolean; error: string; list: ModelInfo[]; pick: string[] }>>({});

  async function store(p: Provider, models: Provider['models'], defaultModel = p.defaultModel) {
    try {
      took(await api.providerSave({ ...$state.snapshot(p), models, defaultModel } as Provider, {}));
    } catch (e) {
      failed(e);
    }
  }

  const add = (p: Provider, ids: string[]) => {
    const fresh = ids.map((s) => s.trim()).filter((id) => id && !p.models.some((m) => m.id === id));
    if (fresh.length) store(p, [...p.models, ...fresh.map((id) => ({ id, alias: '', caps, params: {}, context: found[p.id]?.list.find((x) => x.id === id)?.context ?? undefined }))]);
  };

  const patch = (p: Provider, id: string, change: Partial<Provider['models'][number]>) =>
    store(p, p.models.map((m) => (m.id === id ? { ...m, ...change } : m)));

  async function discover(p: Provider) {
    found[p.id] = { busy: true, error: '', list: [], pick: [] };
    try {
      const list = await api.modelsFetch($state.snapshot(p) as Provider, {});
      found[p.id] = { busy: false, error: list.length ? '' : 'The provider returned no models.', list, pick: [] };
    } catch (e) {
      found[p.id] = { busy: false, error: message(e), list: [], pick: [] };
    }
  }

  function setDefault(value: string) {
    const i = value.indexOf('|');
    save({ defaultModel: { provider: value.slice(0, i), model: value.slice(i + 1) } });
  }
</script>

{#if !providers.length}
  <div class="s-note"><p>Add a provider in <strong>Providers & API</strong> first. Its models appear here.</p></div>
{:else}
  <div class="s-group">
    <div class="s-row">
      <div class="s-text"><label for="m-default">Default model</label><span class="s-help">Used by new chats, unless General is set to reuse the last model.</span></div>
      <select id="m-default" value={`${def.provider}|${def.model}`} onchange={(e) => setDefault(e.currentTarget.value)}>
        {#if !def.model}<option value={'|'}>Choose a model</option>{/if}
        {#each providers.filter((p) => p.enabled) as p (p.id)}
          <optgroup label={p.name}>
            {#each p.models as m (m.id)}<option value={`${p.id}|${m.id}`}>{m.alias || m.id}</option>{/each}
          </optgroup>
        {/each}
      </select>
    </div>
  </div>

  {#each providers as p (p.id)}
    {@const f = found[p.id]}
    <section class="s-group" aria-labelledby="m-{p.id}">
      <h4 id="m-{p.id}">{p.name}{p.enabled ? '' : ' (turned off)'}</h4>
      {#if p.models.length}
        <table class="s-table">
          <thead><tr><th>Model ID</th><th>Display name</th><th>Context (tokens)</th><th class="shrink"><span class="sr">Actions</span></th></tr></thead>
          <tbody>
            {#each p.models as m (m.id)}
              <tr>
                <td class="mono">{m.id}{m.id === p.defaultModel ? ' · default' : ''}</td>
                <td><input value={m.alias} placeholder={m.id} aria-label="Display name for {m.id}" onchange={(e) => patch(p, m.id, { alias: e.currentTarget.value.trim() })} /></td>
                <td><input class="num" type="number" min="1" value={m.context ?? ''} placeholder="Unknown" aria-label="Context window for {m.id}"
                  onchange={(e) => patch(p, m.id, { context: e.currentTarget.value ? Number(e.currentTarget.value) : undefined })} /></td>
                <td class="shrink">
                  {#if m.id !== p.defaultModel}
                    <button type="button" class="s-link" onclick={() => store(p, p.models, m.id)} aria-label="Make {m.id} this provider's default">Make default</button>
                  {/if}
                  <button type="button" class="s-link" onclick={() => store(p, p.models.filter((x) => x.id !== m.id))} aria-label="Remove {m.id}">Remove</button>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {:else}
        <p class="s-intro">No models yet.</p>
      {/if}

      <form class="s-actions" onsubmit={(e) => { e.preventDefault(); add(p, [adding[p.id] ?? '']); adding[p.id] = ''; }}>
        <input class="mono" bind:value={adding[p.id]} placeholder="Model ID" aria-label="Model ID to add to {p.name}" autocomplete="off" spellcheck="false" />
        <button type="submit" class="s-btn" disabled={!adding[p.id]?.trim()}>Add</button>
        {#if app.protocols.find((x) => x.id === p.protocol)?.supports.modelDiscovery}
          <button type="button" class="s-btn push" disabled={f?.busy} onclick={() => discover(p)}>{f?.busy ? 'Looking…' : 'Find available models'}</button>
        {/if}
      </form>

      {#if f?.error}<div class="error s-gap" role="alert">{f.error}</div>{/if}
      {#if f?.list.length}
        {@const fresh = f.list.filter((x) => !p.models.some((m) => m.id === x.id))}
        <div class="s-note">
          <p>{f.list.length} models available, {fresh.length} not added yet.</p>
          {#if fresh.length}
            <div class="s-scroll">
              {#each fresh as x (x.id)}
                <label class="pick"><input type="checkbox" value={x.id} bind:group={f.pick} /> <span class="mono">{x.id}</span>{#if x.name && x.name !== x.id} <span class="s-help">{x.name}</span>{/if}</label>
              {/each}
            </div>
            <div class="s-actions">
              <button type="button" class="s-btn primary" disabled={!f.pick.length} onclick={() => { add(p, f.pick); f.pick = []; }}>Add {f.pick.length || ''} selected</button>
              <button type="button" class="s-link" onclick={() => (found[p.id] = undefined!)}>Close</button>
            </div>
          {/if}
        </div>
      {/if}
    </section>
  {/each}
{/if}
