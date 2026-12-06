<script lang="ts">
  // First-run welcome: connect one service, optionally set two preferences, then chat.
  // It never blocks the app: "Set up later" is always one click away and is remembered.
  import { app, load, save, took, protocolOf } from './store.svelte.ts';
  import { api, message } from '../lib/api.ts';
  import { ordered, keyHost, check, firstFailure, type Problems } from '../lib/welcome.ts';
  import type { Provider } from '../lib/bindings/Provider';
  import type { Step } from '../lib/bindings/Step';
  import Switch from './Switch.svelte';

  let dialog: HTMLDialogElement;
  let step = $state<'hello' | 'connect' | 'prefs'>('hello');
  let more = $state(false);
  let draft = $state<Provider | null>(null);
  let form = $state(false);
  let key = $state('');
  let problems = $state<Problems>({});
  let busy = $state<'' | 'loading' | 'checking' | 'saving' | 'restoring'>('');
  let failure = $state<Step | null>(null);
  let error = $state('');
  let models = $state<string[]>([]);
  let connected = $state('');

  const win = () => (window as unknown as { __TAURI__: { window: { getCurrentWindow: () => { minimize: () => void; close: () => void } } } }).__TAURI__.window.getCurrentWindow();
  const services = $derived(ordered(app.presets));
  const proto = $derived(draft ? protocolOf(draft.protocol) : undefined);
  // Decided when the service is picked, so the field does not vanish while it is being typed in.
  let needsBase = $state(false);
  const keyless = $derived(draft?.auth.kind === 'none');
  const host = $derived(draft ? keyHost(app.presets.find((p) => p.id === draft!.service)?.description ?? '') : '');
  const store = $derived(app.os === 'windows' ? 'Windows Credential Manager' : app.os === 'macos' ? 'the macOS Keychain' : 'your system’s credential store');

  export async function open() {
    if (!app.settings) await load();
    step = 'hello';
    if (!dialog.open) dialog.showModal();
    queueMicrotask(() => (dialog.querySelector('.w-primary') as HTMLElement | null)?.focus());
  }

  async function finish(state: 'done' | 'skipped') {
    // Someone revisiting the guide after setting up stays set up when they close it.
    if (!(state === 'skipped' && app.settings?.general.onboarding === 'done')) await save({ general: { onboarding: state } });
    dialog.close();
    key = '';
    (document.getElementById('input') as HTMLElement | null)?.focus();
  }

  async function pick(id: string) {
    error = '';
    failure = null;
    problems = {};
    // Going back and choosing the same service again keeps what was typed.
    if (draft?.service === id) { form = true; return; }
    busy = 'loading';
    try {
      draft = await api.presetGet(id);
      key = '';
      models = draft.models.map((m) => m.id);
      needsBase = !draft.baseUrl.trim() && !protocolOf(draft.protocol)?.defaultBase;
      form = true;
    } catch (e) {
      error = message(e);
    } finally {
      busy = '';
    }
    queueMicrotask(() => (dialog.querySelector('.w-form input') as HTMLElement | null)?.focus());
  }

  // The provider as it is saved: the chosen model is in its list.
  function ready(): Provider {
    const p = $state.snapshot(draft!) as Provider;
    p.defaultModel = p.defaultModel.trim();
    p.baseUrl = p.baseUrl.trim();
    const ids = new Set(p.models.map((m) => m.id));
    for (const id of [...models, p.defaultModel]) if (id && !ids.has(id)) { ids.add(id); p.models.push({ id, alias: '', facts: {}, own: {}, params: {} }); }
    return p;
  }
  const secret = () => (key.trim() ? { key: key.trim(), headers: {} } : { headers: {} });

  async function connect(skipCheck = false) {
    if (!draft || busy) return;
    const discover = !!proto?.supports.modelDiscovery;
    problems = check(draft, key, { needsBase, needsModel: !discover });
    if (Object.keys(problems).length) {
      (dialog.querySelector('[aria-invalid="true"]') as HTMLElement | null)?.focus();
      return;
    }
    error = '';
    failure = null;
    if (!skipCheck) {
      busy = 'checking';
      try {
        // Listing models proves the address and key, and fills the model choice when none is set.
        if (discover) {
          try {
            const list = await api.modelsFetch(ready(), secret());
            models = [...new Set([...models, ...list.map((m) => m.id)])];
            if (!draft.defaultModel && models.length) draft.defaultModel = models[0];
          } catch { /* the test below says what went wrong */ }
        }
        if (!draft.defaultModel.trim()) {
          problems = { model: 'This service didn’t list its models. Enter a model ID to use.' };
          busy = '';
          return;
        }
        const steps = await api.providerTest(ready(), secret(), draft.defaultModel);
        failure = firstFailure(steps) ?? null;
        if (failure) { busy = ''; return; }
      } catch (e) {
        error = message(e);
        busy = '';
        return;
      }
    }
    busy = 'saving';
    try {
      const res = await api.providerSave(ready(), secret());
      took(res);
      // Back and Connect again updates this account instead of adding a second one.
      draft.id = res.provider.id;
      await save({ defaultModel: { provider: res.provider.id, model: res.provider.defaultModel } });
      connected = `${res.provider.name} · ${res.provider.defaultModel}`;
      key = '';
      step = 'prefs';
    } catch (e) {
      error = message(e);
    } finally {
      busy = '';
    }
  }

  async function restore() {
    busy = 'restoring';
    error = '';
    try {
      const r = await api.dataRestore();
      if (!r) return;
      await load();
      window.dispatchEvent(new CustomEvent('lumen:settings-changed'));
      await finish('done');
    } catch (e) {
      error = message(e);
    } finally {
      busy = '';
    }
  }

  function back() {
    error = '';
    failure = null;
    if (step === 'prefs') step = 'connect';
    else if (form) { form = false; problems = {}; }
    else step = 'hello';
  }
</script>

<dialog class="welcome" bind:this={dialog} aria-labelledby="w-title" oncancel={(e) => { e.preventDefault(); finish('skipped'); }}>
  <div class="w-bar" data-tauri-drag-region>
    <button type="button" class="icon-btn" aria-label="Minimize" onclick={() => win().minimize()}><svg class="i"><use href="#i-min" /></svg></button>
    <button type="button" class="icon-btn" aria-label="Close Lumen" onclick={() => win().close()}><svg class="i"><use href="#i-x" /></svg></button>
  </div>

  <div class="w-col">
    {#if step === 'hello'}
      <svg class="w-mark" aria-hidden="true"><use href="#i-logo" /></svg>
      <h1 id="w-title">Welcome to Lumen</h1>
      <p class="w-lead">Chat with the AI models you already pay for, using your own API keys. Connect one service to start. Everything else can wait.</p>
      <div class="w-actions">
        <button type="button" class="s-btn primary w-primary" onclick={() => (step = 'connect')}>Connect a service</button>
        <button type="button" class="s-btn" onclick={restore} disabled={busy === 'restoring'}>{busy === 'restoring' ? 'Restoring…' : 'Restore a backup'}</button>
      </div>
      {#if error}<p class="w-error" role="alert">{error}</p>{/if}
      <p class="w-fine">Keys are kept in {store}. Chats stay on this computer.</p>
      <button type="button" class="s-link w-later" onclick={() => finish('skipped')}>Set up later</button>

    {:else if step === 'connect'}
      <nav class="w-steps" aria-label="Setup progress"><span aria-current="step">1 Connect</span><span>2 Preferences</span></nav>
      {#if !form || !draft}
        <h1 id="w-title">Connect a service</h1>
        <p class="w-lead">Pick where your models come from. You can add more accounts later in Settings.</p>
        <ul class="w-services" aria-label="Services" aria-busy={busy === 'loading'}>
          {#each [...services.featured, ...(more ? services.more : [])] as p (p.id)}
            <li><button type="button" onclick={() => pick(p.id)} disabled={busy === 'loading'}>
              <b>{p.name}</b><span>{p.description}</span>
              <svg class="i sm" aria-hidden="true"><use href="#i-chevron" /></svg>
            </button></li>
          {/each}
        </ul>
        {#if !more && services.more.length}
          <button type="button" class="s-link w-more" onclick={() => (more = true)}>More services ({services.more.length})</button>
        {/if}
        {#if error}<p class="w-error" role="alert">{error}</p>{/if}
      {:else}
        <h1 id="w-title">{app.presets.find((p) => p.id === draft!.service)?.name ?? draft.name}</h1>
        <p class="w-lead">{keyless ? 'This runs on your computer, so no key is needed. Make sure the server is running.' : `Paste an API key${host ? ` from ${host}` : ''}. It is checked once, then stored in ${store}.`}</p>
        <form class="w-form" novalidate onsubmit={(e) => { e.preventDefault(); connect(); }}>
          {#if !keyless}
            <label class="field">API key
              <input type="password" bind:value={key} autocomplete="off" spellcheck="false" aria-invalid={!!problems.key}
                aria-describedby={problems.key ? 'w-key-err' : undefined} oninput={() => (problems.key = undefined)} />
              {#if problems.key}<small id="w-key-err" class="w-field-err">{problems.key}</small>{/if}
            </label>
          {/if}
          {#if needsBase || keyless}
            <label class="field">Server address
              <input type="url" bind:value={draft.baseUrl} class="mono" placeholder={proto?.defaultBase || 'https://…'} autocomplete="off" spellcheck="false"
                aria-invalid={!!problems.baseUrl} aria-describedby={problems.baseUrl ? 'w-base-err' : undefined} oninput={() => (problems.baseUrl = undefined)} />
              {#if problems.baseUrl}<small id="w-base-err" class="w-field-err">{problems.baseUrl}</small>{:else}<small class="s-help">{keyless ? 'Leave as is unless you changed the port.' : 'Required for this service.'}</small>{/if}
            </label>
          {/if}
          <label class="field">Model
            {#if models.length}
              <select bind:value={draft.defaultModel}>
                {#if !draft.defaultModel}<option value="">Chosen after the check</option>{/if}
                {#each models as m (m)}<option value={m}>{m}</option>{/each}
              </select>
            {:else}
              <input bind:value={draft.defaultModel} class="mono" autocomplete="off" spellcheck="false" placeholder={proto?.supports.modelDiscovery ? 'Found when you connect' : 'Model ID'}
                aria-invalid={!!problems.model} aria-describedby={problems.model ? 'w-model-err' : undefined} oninput={() => (problems.model = undefined)} />
            {/if}
            {#if problems.model}<small id="w-model-err" class="w-field-err">{problems.model}</small>{:else}<small class="s-help">The model new chats start with. You can switch per chat.</small>{/if}
          </label>
          <label class="field">Account name <span class="w-opt">Optional</span>
            <input bind:value={draft.label} maxlength="60" autocomplete="off" placeholder="Such as Work or Personal" />
          </label>

          {#if failure}
            <div class="w-problem" role="alert">
              <b>{failure.label}: couldn’t connect</b>
              <span>{failure.detail}{failure.http ? ` (HTTP ${failure.http})` : ''}</span>
              <span class="w-problem-actions">
                <button type="submit" class="s-btn">Try again</button>
                <button type="button" class="s-link" onclick={() => connect(true)}>Save without checking</button>
              </span>
            </div>
          {/if}
          {#if error}<p class="w-error" role="alert">{error}</p>{/if}

          <div class="w-actions">
            <button type="submit" class="s-btn primary" disabled={!!busy}>{busy === 'checking' ? 'Checking…' : busy === 'saving' ? 'Saving…' : 'Connect'}</button>
          </div>
        </form>
      {/if}
      <div class="w-foot">
        <button type="button" class="s-link" onclick={back}>Back</button>
        <button type="button" class="s-link" onclick={() => finish('skipped')}>Set up later</button>
      </div>

    {:else}
      <nav class="w-steps" aria-label="Setup progress"><span>1 Connect</span><span aria-current="step">2 Preferences</span></nav>
      <h1 id="w-title">You’re connected</h1>
      <p class="w-lead">New chats will use <span class="mono">{connected}</span>. These two choices are optional and live in Settings too.</p>
      <div class="w-prefs">
        <div class="s-row">
          <div class="s-text"><span class="s-name" id="w-theme-l">Theme</span></div>
          <div class="w-seg" role="radiogroup" aria-labelledby="w-theme-l">
            {#each [['system', 'System'], ['light', 'Light'], ['dark', 'Dark']] as [v, l] (v)}
              <button type="button" role="radio" aria-checked={app.settings?.appearance.theme === v} onclick={() => save({ appearance: { theme: v } })}>{l}</button>
            {/each}
          </div>
        </div>
        <div class="s-row">
          <div class="s-text"><label for="w-enter">Enter sends a message</label><span class="s-help">Off: Enter adds a line and {app.os === 'macos' ? '⌘' : 'Ctrl+'}Enter sends.</span></div>
          <Switch id="w-enter" checked={app.settings?.general.enterSends ?? true} onchange={(v) => save({ general: { enterSends: v } })} />
        </div>
      </div>
      <div class="w-actions">
        <button type="button" class="s-btn primary w-primary" onclick={() => finish('done')}>Start chatting</button>
      </div>
      <div class="w-foot"><button type="button" class="s-link" onclick={back}>Back</button></div>
    {/if}
  </div>
</dialog>
