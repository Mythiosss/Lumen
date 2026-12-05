<script lang="ts">
  import { app, save, took } from './store.svelte.ts';
  import { api, message } from '../lib/api.ts';
  import Switch from './Switch.svelte';
  import type { LogEntry } from '../lib/bindings/LogEntry';

  const pv = $derived(app.settings!.privacy);
  const saved = $derived(Object.values(app.credentials).filter((c) => c.hasKey || c.headers.length).length);
  const storeName = $derived(app.os === 'windows' ? 'Windows Credential Manager' : app.os === 'macos' ? 'macOS Keychain' : 'Secret Service (GNOME Keyring or KWallet)');
  let log = $state<LogEntry[] | null>(null);
  let error = $state('');

  const loadLog = () => api.netlog().then((l) => (log = l), (e) => (error = message(e)));
  $effect(() => {
    if (pv.networkLog) loadLog();
  });

  async function removeKeys() {
    error = '';
    try {
      const res = await api.credentialsClear(); // Rust asks in a native dialog
      if (res) took(res);
    } catch (e) {
      error = message(e);
    }
  }
</script>

{#if error}<div class="error s-gap" role="alert">{error}</div>{/if}

<div class="s-note">
  <p><strong>What leaves this computer.</strong> When you send a message, Lumen sends it, the chat so far and your instructions to the provider of the model you chose, and nowhere else. After that, the provider's own privacy policy applies; Lumen can't take it back.</p>
  <p>Lumen has no account, no analytics and no telemetry. Images in replies are not loaded from the internet; they are shown as links.</p>
</div>

<div class="s-group">
  <h4>API keys</h4>
  <div class="s-row">
    <div class="s-text"><span class="s-name">Stored in {storeName}</span>
      <span class="s-help">{saved} {saved === 1 ? 'provider has' : 'providers have'} a saved key. Keys are never written to Lumen's files, backups or exports, and are only sent to the address they were saved for.</span></div>
    <button type="button" class="s-btn danger" disabled={!saved} onclick={removeKeys}>Remove all keys</button>
  </div>
</div>

<div class="s-group">
  <h4>Network log</h4>
  <div class="s-row">
    <div class="s-text"><label for="v-log">Keep a list of recent requests</label>
      <span class="s-help">For troubleshooting. Kept in memory until Lumen quits. Shows addresses and status only, never keys, headers or message text.</span></div>
    <Switch id="v-log" checked={pv.networkLog} onchange={(v) => save({ privacy: { networkLog: v } })} />
  </div>
  {#if pv.networkLog && log}
    {#if log.length}
      <div class="s-scroll">
        <table class="s-table">
          <thead><tr><th>Time</th><th>Provider</th><th>Request</th><th>Result</th></tr></thead>
          <tbody>
            {#each log as l, i (i)}
              <tr>
                <td class="shrink">{new Date(l.time).toLocaleTimeString()}</td>
                <td class="shrink">{l.provider}</td>
                <td class="mono">{l.method} {l.url}</td>
                <td class="shrink">{l.error ? l.error : l.status ?? '—'} · {l.ms} ms</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else}
      <p class="s-intro">No requests yet.</p>
    {/if}
    <div class="s-actions">
      <button type="button" class="s-btn" onclick={loadLog}>Refresh</button>
      <button type="button" class="s-btn" disabled={!log.length} onclick={() => api.netlogClear().then(loadLog)}>Clear</button>
    </div>
  {/if}
</div>
