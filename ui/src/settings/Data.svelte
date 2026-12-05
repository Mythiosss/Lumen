<script lang="ts">
  import { onMount } from 'svelte';
  import { app, save, load, announce } from './store.svelte.ts';
  import { api, message } from '../lib/api.ts';
  import type { DataInfo } from '../lib/bindings/DataInfo';

  let info = $state<DataInfo | null>(null);
  let error = $state('');
  let done = $state('');
  let busy = $state('');

  const size = (n: number) => (n < 1024 ? `${n} B` : n < 1048576 ? `${(n / 1024).toFixed(1)} KB` : `${(n / 1048576).toFixed(1)} MB`);
  const refresh = () => api.dataInfo().then((i) => (info = i), (e) => (error = message(e)));
  onMount(refresh);

  /** Runs one action; Lumen's confirmation window may ask first, and null or false means the user cancelled. */
  async function run(name: string, fn: () => Promise<unknown>, ok: (r: any) => string) {
    busy = name;
    error = done = '';
    try {
      const r = await fn();
      if (r !== null && r !== false) done = ok(r);
      await load();
      announce();
      await refresh();
    } catch (e) {
      error = message(e);
    } finally {
      busy = '';
    }
  }

  const retention = $derived(app.settings!.privacy.retentionDays);
  // A shorter period that would delete chats now is confirmed by Rust; if cancelled, the select goes back.
  async function setRetention(select: HTMLSelectElement) {
    error = done = '';
    await save({ privacy: { retentionDays: Number(select.value) } });
    select.value = String(app.settings!.privacy.retentionDays);
    await refresh();
  }
</script>

{#if error}<div class="error s-gap" role="alert">{error}</div>{/if}
{#if done}<div class="s-note" role="status"><p>{done}</p></div>{/if}

<div class="s-group">
  <h4>Storage</h4>
  {#if info}
    <dl class="s-kv">
      <dt>Folder</dt><dd class="mono">{info.dir}</dd>
      <dt>Chats</dt><dd>{info.conversations} chats, {info.messages} messages ({size(info.conversationsFile.size)})</dd>
      <dt>Settings</dt><dd>{size(info.settingsFile.size)}, format version {info.schemaVersion}</dd>
      <dt>Saved keys</dt><dd>{info.credentials} in the system credential store, not in this folder</dd>
    </dl>
    {#each info.notices as n}<div class="s-note"><p>{n}</p></div>{/each}
  {:else if !error}
    <p class="s-intro" aria-busy="true">Reading storage…</p>
  {/if}
  <div class="s-actions"><button type="button" class="s-btn" onclick={() => run('open', api.openFolder, () => '')}>Open folder</button></div>
</div>

<div class="s-group">
  <h4>Keep chats</h4>
  <div class="s-row">
    <div class="s-text"><label for="d-ret">Delete chats not used for</label><span class="s-help">Checked when Lumen starts and when you change this.</span></div>
    <select id="d-ret" value={String(retention)} onchange={(e) => setRetention(e.currentTarget)}>
      {#each [[0, 'Never'], [30, '30 days'], [90, '90 days'], [180, '180 days'], [365, '1 year']] as [v, l] (v)}<option value={String(v)}>{l}</option>{/each}
      {#if ![0, 30, 90, 180, 365].includes(retention)}<option value={String(retention)}>{retention} days</option>{/if}
    </select>
  </div>
</div>

<div class="s-group">
  <h4>Export and backup</h4>
  <p class="s-intro">Exports and backups never contain API keys.</p>
  <div class="s-actions">
    <button type="button" class="s-btn" disabled={!!busy} onclick={() => run('md', () => api.dataExport('markdown'), (p) => `Saved to ${p}`)}>Export chats as Markdown</button>
    <button type="button" class="s-btn" disabled={!!busy} onclick={() => run('json', () => api.dataExport('json'), (p) => `Saved to ${p}`)}>Export chats as JSON</button>
    <button type="button" class="s-btn" disabled={!!busy} onclick={() => run('import', api.dataImport, (n) => `Imported ${n} chats.`)}>Import chats</button>
  </div>
  <div class="s-actions">
    <button type="button" class="s-btn" disabled={!!busy} onclick={() => run('backup', api.dataBackup, (p) => `Backup saved to ${p}`)}>Back up settings and chats</button>
    <button type="button" class="s-btn" disabled={!!busy} onclick={() => run('restore', api.dataRestore, (r) => `Restored ${r.conversations} chats and ${r.providers} providers.`)}>Restore from backup…</button>
  </div>
</div>

<div class="s-group">
  <h4>Delete</h4>
  <p class="s-intro">Each of these asks for confirmation first.</p>
  <div class="s-actions">
    <button type="button" class="s-btn danger" disabled={!!busy} onclick={() => run('history', api.clearHistory, () => 'All chats were deleted. Providers and keys are unchanged.')}>Delete all chats</button>
    <button type="button" class="s-btn" disabled={!!busy} onclick={() => run('cache', api.clearCache, () => 'The web cache was cleared.')}>Clear web cache</button>
    <button type="button" class="s-btn danger" disabled={!!busy} onclick={() => run('all', api.deleteAll, () => 'All Lumen data and saved keys were deleted.')}>Delete all Lumen data</button>
  </div>
</div>
