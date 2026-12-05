<script lang="ts">
  import { onMount } from 'svelte';
  import { api, message } from '../lib/api.ts';
  import type { About } from '../lib/bindings/About';

  let about = $state<About | null>(null);
  let error = $state('');
  onMount(() => api.about().then((a) => (about = a), (e) => (error = message(e))));
</script>

{#if error}<div class="error s-gap" role="alert">{error}</div>{/if}
<div class="s-group">
  <div class="about-brand">
    <img src="/brand/app-icon.svg" alt="" width="52" height="52">
    <span class="about-word" role="img" aria-label="Lumen"></span>
  </div>
  <p class="s-intro">Lumen is a desktop chat app for AI models that uses your own API keys.</p>
  {#if about}
    <dl class="s-kv">
      <dt>Version</dt><dd>{about.version} ({about.profile} build)</dd>
      <dt>Platform</dt><dd>{about.os} {about.arch} · {about.target}</dd>
      <dt>Tauri</dt><dd>{about.tauri}</dd>
      <dt>Webview</dt><dd>{about.webview || 'unknown'}</dd>
      <dt>Rust</dt><dd>{about.rustc}</dd>
      <dt>Data folder</dt><dd class="mono">{about.dataDir}</dd>
    </dl>
  {:else if !error}
    <p class="s-intro" aria-busy="true">Loading…</p>
  {/if}
</div>

<div class="s-group">
  <h4>Tested platforms</h4>
  <p class="s-intro">Windows 11 is tested. macOS and Linux builds have not been tested yet.</p>
</div>

<div class="s-group">
  <h4>Open-source software</h4>
  <p class="s-intro">Geist and Geist Mono fonts by Vercel (SIL Open Font License). marked (MIT) and DOMPurify (Apache-2.0) for showing replies. Settings icon from Lucide (ISC). Built with Tauri and Svelte (MIT).</p>
</div>
