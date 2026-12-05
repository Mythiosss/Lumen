<script lang="ts">
  import { app, protocolOf } from './store.svelte.ts';
  import { editor, saveDraft, test, remove, duplicate, showList, keyState } from './editor.svelte.ts';
  import Switch from './Switch.svelte';

  const d = $derived(editor.draft!);
  const proto = $derived(protocolOf(d.protocol));
  const cred = $derived(editor.isNew ? undefined : keyState(d.id));
  const needsBase = $derived(!proto?.defaultBase && !d.endpoint.trim());

  const keyHelp = $derived(
    editor.clearKey ? 'The saved key will be removed when you save.'
    : cred?.needsReentry ? "This provider's address changed after its key was saved, so that key is no longer sent. Enter it again."
    : cred?.hasKey ? 'A key is saved in your system credential store. Leave this empty to keep it.'
    : d.auth.kind === 'none' ? 'This provider is set to send no key.'
    : 'Stored in your system credential store, never in Lumen’s files.');

  const authNames: Record<string, string> = { default: 'Protocol default', bearer: 'Bearer token', header: 'Custom header', query: 'Query parameter', none: 'No key' };
  const defaultAuth = $derived(proto ? `${proto.defaultAuth.header}${proto.defaultAuth.prefix ? `: ${proto.defaultAuth.prefix} <key>` : ''}` : '');
</script>

<div class="s-actions"><button type="button" class="s-link" onclick={showList}>← All connections</button></div>

<form onsubmit={(e) => { e.preventDefault(); saveDraft(); }} novalidate aria-label="{editor.isNew ? 'New' : 'Edit'} provider">
  {#if d.service === 'custom'}
    <label class="field">Service name
      <input bind:value={d.name} autocomplete="off" required />
      <small class="s-help">Accounts with the same service name are listed together.</small>
    </label>
  {/if}
  <label class="field">Account name
    <input bind:value={d.label} autocomplete="off" maxlength="60" placeholder={editor.isNew ? 'Such as Work or Personal' : ''} />
    <small class="s-help">Shown in the model menu so you can tell accounts apart. Leave empty for a default name.</small>
  </label>
  <label class="field">Base URL
    <input type="url" bind:value={d.baseUrl} placeholder={proto?.defaultBase || 'https://…'} autocomplete="off" spellcheck="false" class="mono" />
    <small class="s-help">{needsBase ? 'Required for this provider: the address of the API, such as http://localhost:11434/v1.' : `Leave empty for the official API. Set it for a proxy, gateway or local server.`}</small>
  </label>
  <label class="field">API key
    <input type="password" bind:value={editor.key} disabled={editor.clearKey} autocomplete="off" spellcheck="false"
      placeholder={cred?.hasKey && !cred.needsReentry ? '•••••••• saved' : ''} />
    <small class="s-help">{keyHelp}
      {#if cred?.hasKey && !editor.isNew}
        <button type="button" class="s-link" onclick={() => { editor.clearKey = !editor.clearKey; editor.key = ''; }}>{editor.clearKey ? 'Keep the saved key' : 'Remove saved key'}</button>
      {/if}
    </small>
  </label>
  <label class="field">Default model
    <input bind:value={d.defaultModel} list="pe-models" autocomplete="off" spellcheck="false" class="mono" placeholder="Model ID, such as gpt-4o-mini" />
    <datalist id="pe-models">{#each d.models as m (m.id)}<option value={m.id}></option>{/each}</datalist>
    <small class="s-help">More models, display names and discovery are in Models.</small>
  </label>
  <div class="s-row">
    <div class="s-text"><label for="pe-on">Enabled</label><span class="s-help">Turned-off providers keep their settings and key but don't appear in the model menu.</span></div>
    <Switch id="pe-on" checked={d.enabled} onchange={(v) => (d.enabled = v)} />
  </div>

  <details class="s-more">
    <summary>Advanced connection settings</summary>
    <label class="field">API format
      <select bind:value={d.protocol}>
        {#each app.protocols as p (p.id)}<option value={p.id}>{p.label}</option>{/each}
      </select>
      <small class="s-help">The request format the server expects. Presets set this for you.</small>
    </label>
    <label class="field">Endpoint URL
      <input type="url" bind:value={d.endpoint} autocomplete="off" spellcheck="false" class="mono" placeholder="Optional full chat URL; {'{model}'} is replaced" />
      <small class="s-help">Only for servers with a non-standard chat path. Replaces base URL + the format's path.</small>
    </label>
    <label class="field">Authentication
      <select bind:value={d.auth.kind}>
        {#each Object.entries(authNames) as [v, n] (v)}<option value={v}>{n}{v === 'default' && defaultAuth ? ` (${defaultAuth})` : ''}</option>{/each}
      </select>
    </label>
    {#if d.auth.kind === 'header' || d.auth.kind === 'bearer'}
      <label class="field">Header name <input bind:value={d.auth.header} class="mono" placeholder={d.auth.kind === 'bearer' ? 'Authorization' : 'X-API-Key'} autocomplete="off" spellcheck="false" /></label>
      <label class="field">Text before the key <input bind:value={d.auth.prefix} class="mono" placeholder={d.auth.kind === 'bearer' ? 'Bearer' : 'none'} autocomplete="off" spellcheck="false" /></label>
    {:else if d.auth.kind === 'query'}
      <label class="field">Query parameter name <input bind:value={d.auth.param} class="mono" placeholder="key" autocomplete="off" spellcheck="false" /></label>
    {/if}

    <div class="field-block">
      <span class="s-name">Custom headers</span>
      <small class="s-help">Values are kept in the credential store with the key. Leave a value empty to keep the saved one.</small>
      <div class="s-pairs">
        {#each d.headers as _, i (i)}
          <div>
            <input bind:value={d.headers[i]} class="mono" placeholder="Header name" aria-label="Header name" autocomplete="off" spellcheck="false" />
            <input type="password" bind:value={editor.headerValues[d.headers[i]]} aria-label="Value for {d.headers[i] || 'header'}" autocomplete="off"
              placeholder={cred?.headers.includes(d.headers[i]) ? '•••••••• saved' : 'Value'} />
            <button type="button" class="s-btn" aria-label="Remove header {d.headers[i]}" onclick={() => d.headers.splice(i, 1)}>Remove</button>
          </div>
        {/each}
      </div>
      <button type="button" class="s-link" onclick={() => d.headers.push('')}>Add header</button>
    </div>

    <div class="field-block">
      <span class="s-name">Query parameters</span>
      <small class="s-help">Added to every request and saved as plain text. Never put a key here; use Authentication instead.</small>
      <div class="s-pairs">
        {#each d.query as q, i (i)}
          <div>
            <input bind:value={q.name} class="mono" placeholder="Name" aria-label="Parameter name" autocomplete="off" spellcheck="false" />
            <input bind:value={q.value} class="mono" placeholder="Value" aria-label="Value for {q.name || 'parameter'}" autocomplete="off" spellcheck="false" />
            <button type="button" class="s-btn" aria-label="Remove parameter {q.name}" onclick={() => d.query.splice(i, 1)}>Remove</button>
          </div>
        {/each}
      </div>
      <button type="button" class="s-link" onclick={() => d.query.push({ name: '', value: '' })}>Add parameter</button>
    </div>

    <label class="field">Proxy
      <input bind:value={d.proxy} class="mono" placeholder="http://127.0.0.1:8080" autocomplete="off" spellcheck="false" />
    </label>
    <div class="s-row">
      <div class="s-text"><label for="pe-tls">Verify TLS certificates</label>
        <span class="s-help">Turn off only for a local server with a self-signed certificate. Anyone on the network path could then read your key.</span></div>
      <Switch id="pe-tls" checked={d.verifyTls} onchange={(v) => (d.verifyTls = v)} />
    </div>
  </details>

  {#if editor.error}<div class="error s-gap" role="alert">{editor.error}</div>{/if}

  {#if editor.testing || editor.steps.length}
    <section aria-label="Connection test" aria-busy={editor.testing}>
      {#if editor.testing}<p class="s-intro">Testing the connection…</p>{/if}
      <ul class="s-steps">
        {#each editor.steps as s (s.id)}
          <li class={s.status}><span class="mark">{s.status}</span><span><b>{s.label}</b> <span class="d">{s.detail}{s.http ? ` (HTTP ${s.http})` : ''}{s.ms ? ` · ${s.ms} ms` : ''}</span></span></li>
        {/each}
      </ul>
    </section>
  {/if}

  <div class="s-actions">
    <button type="submit" class="s-btn primary" disabled={editor.saving}>{editor.saving ? 'Saving…' : 'Save'}</button>
    <button type="button" class="s-btn" onclick={test} disabled={editor.testing}>Test connection</button>
    <button type="button" class="s-btn" onclick={showList}>Cancel</button>
    {#if !editor.isNew}
      <button type="button" class="s-btn push" onclick={duplicate}>Duplicate</button>
      <button type="button" class="s-btn danger" onclick={remove}>Delete</button>
    {/if}
  </div>
</form>
