<script lang="ts">
  import { app, save, took, failed } from './store.svelte.ts';
  import { api, message } from '../lib/api.ts';
  import type { Provider } from '../lib/bindings/Provider';
  import type { ModelInfo } from '../lib/bindings/ModelInfo';
  import { effective, refresh, sourceText, today, FLAGS, type Flag } from '../lib/facts.ts';

  const providers = $derived(app.settings!.providers);
  const def = $derived(app.settings!.defaultModel);

  let adding = $state<Record<string, string>>({});
  let found = $state<Record<string, { busy: boolean; error: string; list: ModelInfo[]; pick: string[]; updated: number }>>({});
  let open = $state<Record<string, boolean>>({});
  type Model = Provider['models'][number];

  async function store(p: Provider, models: Provider['models'], defaultModel = p.defaultModel) {
    try {
      took(await api.providerSave({ ...$state.snapshot(p), models, defaultModel } as Provider, {}));
    } catch (e) {
      failed(e);
    }
  }

  const add = (p: Provider, ids: string[]) => {
    const fresh = ids.map((s) => s.trim()).filter((id) => id && !p.models.some((m) => m.id === id));
    // Facts come only from this account's own list; a model typed by hand starts with none.
    const listed = (id: string) => refresh(undefined, found[p.id]?.list.find((x) => x.id === id)?.facts, today());
    if (fresh.length) store(p, [...p.models, ...fresh.map((id) => ({ id, alias: '', facts: listed(id), own: {}, params: {} }))]);
  };

  const patch = (p: Provider, id: string, change: Partial<Provider['models'][number]>) =>
    store(p, p.models.map((m) => (m.id === id ? { ...m, ...change } : m)));

  async function discover(p: Provider) {
    found[p.id] = { busy: true, error: '', list: [], pick: [], updated: 0 };
    try {
      const list = await api.modelsFetch($state.snapshot(p) as Provider, {});
      // Models already added get this list's facts too; the user's own values are kept apart.
      const known = p.models.filter((m) => list.some((x) => x.id === m.id));
      const d = today();
      const next = p.models.map((m) => { const x = list.find((y) => y.id === m.id); return x ? { ...m, facts: refresh(m.facts, x.facts, d) } : m; });
      if (JSON.stringify(next) !== JSON.stringify(p.models)) await store(p, next);
      found[p.id] = { busy: false, error: list.length ? '' : 'The provider returned no models.', list, pick: [], updated: known.length };
    } catch (e) {
      found[p.id] = { busy: false, error: message(e), list: [], pick: [], updated: 0 };
    }
  }

  /** Sets or clears (value === undefined) the user's own value; the reported one is never changed. */
  function setOwn(p: Provider, m: Model, key: 'context' | Flag, value: number | boolean | undefined) {
    const own: Model['own'] = { ...m.own };
    if (value === undefined) delete own[key];
    else (own as Record<string, unknown>)[key] = { value, source: 'user', checked: today() };
    patch(p, m.id, { own });
  }

  function setDefault(value: string) {
    const i = value.indexOf('|');
    save({ defaultModel: { provider: value.slice(0, i), model: value.slice(i + 1) } });
  }
</script>

{#if !providers.length}
  <div class="s-note"><p>Add a provider in <strong>Connections</strong> first. Its models appear here.</p></div>
{:else}
  <div class="s-group">
    <div class="s-row">
      <div class="s-text"><label for="m-default">Default model</label><span class="s-help">Used by new chats, unless General is set to reuse the last model.</span></div>
      <select id="m-default" value={`${def.provider}|${def.model}`} onchange={(e) => setDefault(e.currentTarget.value)}>
        {#if !def.model}<option value={'|'}>Choose a model</option>{/if}
        {#each providers.filter((p) => p.enabled) as p (p.id)}
          <optgroup label={p.label ? `${p.name} · ${p.label}` : p.name}>
            {#each p.models as m (m.id)}<option value={`${p.id}|${m.id}`}>{m.alias || m.id}</option>{/each}
          </optgroup>
        {/each}
      </select>
    </div>
  </div>

  {#each providers as p (p.id)}
    {@const f = found[p.id]}
    <section class="s-group" aria-labelledby="m-{p.id}">
      <h4 id="m-{p.id}">{p.name}{p.label ? ` · ${p.label}` : ''}{p.enabled ? '' : ' (turned off)'}</h4>
      {#if p.models.length}
        <table class="s-table">
          <thead><tr><th>Model ID</th><th>Display name</th><th>Context (tokens)</th><th class="shrink"><span class="sr">Actions</span></th></tr></thead>
          <tbody>
            {#each p.models as m (m.id)}
              {@const f = effective(m)}
              {@const key = `${p.id}|${m.id}`}
              <tr>
                <td class="mono">{m.id}{m.id === p.defaultModel ? ' · default' : ''}</td>
                <td><input value={m.alias} placeholder={m.id} aria-label="Display name for {m.id}" onchange={(e) => patch(p, m.id, { alias: e.currentTarget.value.trim() })} /></td>
                <td>
                  <input class="num" type="number" min="1" max="100000000" value={f.context?.value ?? ''} placeholder="Not known" aria-label="Context window for {m.id}" aria-describedby="ctx-{key}"
                    onchange={(e) => { const n = Math.round(Number(e.currentTarget.value)); setOwn(p, m, 'context', e.currentTarget.value && n >= 1 ? n : undefined); }} />
                  <span class="s-help" id="ctx-{key}">{f.context ? sourceText(f.context) : ''}{#if m.own?.context && m.facts?.context} · list says {m.facts.context.value.toLocaleString('en-US')}{/if}</span>
                </td>
                <td class="shrink">
                  <button type="button" class="s-link" aria-expanded={!!open[key]} aria-controls="caps-{key}" onclick={() => (open[key] = !open[key])}>Capabilities</button>
                  {#if m.id !== p.defaultModel}
                    <button type="button" class="s-link" onclick={() => store(p, p.models, m.id)} aria-label="Make {m.id} this provider's default">Make default</button>
                  {/if}
                  <button type="button" class="s-link" onclick={() => store(p, p.models.filter((x) => x.id !== m.id))} aria-label="Remove {m.id}">Remove</button>
                </td>
              </tr>
              {#if open[key]}
                <tr id="caps-{key}" class="s-caps">
                  <td colspan="4">
                    <div class="s-capgrid" role="group" aria-label="Capabilities of {m.id}">
                      {#each FLAGS as [k, label] (k)}
                        {@const reported = m.facts?.[k]}
                        {@const mine = m.own?.[k]}
                        <label for="cap-{key}-{k}">{label}</label>
                        <select id="cap-{key}-{k}" value={mine ? (mine.value ? 'yes' : 'no') : ''}
                          onchange={(e) => setOwn(p, m, k, e.currentTarget.value ? e.currentTarget.value === 'yes' : undefined)}>
                          <option value="">{reported ? `${reported.value ? 'Yes' : 'No'}, from ${sourceText(reported)}` : 'Not known'}</option>
                          <option value="yes">Yes, set by me</option>
                          <option value="no">No, set by me</option>
                        </select>
                      {/each}
                    </div>
                    <p class="s-help">Your settings apply to this account only and never replace what the provider reported. Choose the first option to go back to it.</p>
                  </td>
                </tr>
              {/if}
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
          <p>{f.list.length} models available, {fresh.length} not added yet.{#if f.updated} Details updated for {f.updated} added {f.updated === 1 ? 'model' : 'models'}.{/if}</p>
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
