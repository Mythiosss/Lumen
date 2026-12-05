<script lang="ts">
  import { app, save, reset } from './store.svelte.ts';
  import Confirm from './Confirm.svelte';
  import type { Preset } from '../lib/bindings/Preset';

  const pr = $derived(app.settings!.prompts);
  const savePresets = (presets: Preset[]) => save({ prompts: { presets } });
  const update = (id: string, change: Partial<Preset>) => savePresets(pr.presets.map((p) => (p.id === id ? { ...p, ...change } : p)));
  let fresh = $state('');

  function add() {
    const name = fresh.trim();
    if (!name) return;
    const id = `u${Date.now().toString(36)}`;
    savePresets([...pr.presets, { id, name, text: '' }]).then((ok) => ok && (fresh = ''));
  }
</script>

<p class="s-intro">Instructions are sent to the model before each chat, so it knows how to answer. They are sent with every message and count toward its length.</p>

<div class="s-group">
  <label class="field" for="p-system">Instructions for every chat
    <textarea id="p-system" class="wide" rows="4" value={pr.system} placeholder="For example: I'm a backend developer. Answer in British English."
      onchange={(e) => save({ prompts: { system: e.currentTarget.value } })}></textarea>
  </label>
  <div class="s-row">
    <div class="s-text"><label for="p-active">Default role</label><span class="s-help">Added after the instructions above, for chats that don't choose their own.</span></div>
    <select id="p-active" value={pr.active} onchange={(e) => save({ prompts: { active: e.currentTarget.value } })}>
      <option value="">None</option>
      {#each pr.presets as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
    </select>
  </div>
</div>

<div class="s-group">
  <h4>Roles</h4>
  {#each pr.presets as p (p.id)}
    <details class="s-more">
      <summary>{p.name}{p.id === pr.active ? ' · default' : ''}</summary>
      <label class="field">Name <input value={p.name} onchange={(e) => e.currentTarget.value.trim() && update(p.id, { name: e.currentTarget.value.trim() })} /></label>
      <label class="field">Instructions <textarea rows="4" value={p.text} onchange={(e) => update(p.id, { text: e.currentTarget.value })}></textarea></label>
      <div class="s-actions">
        <Confirm label="Delete role" text="Delete “{p.name}”? Chats using it fall back to no role." ok="Delete role" run={() => savePresets(pr.presets.filter((x) => x.id !== p.id))} />
      </div>
    </details>
  {/each}
  <form class="s-actions" onsubmit={(e) => { e.preventDefault(); add(); }}>
    <input bind:value={fresh} placeholder="New role name" aria-label="New role name" autocomplete="off" />
    <button type="submit" class="s-btn" disabled={!fresh.trim()}>Add role</button>
  </form>
</div>

<div class="s-actions">
  <Confirm label="Reset Instructions" text="Restore the built-in roles and clear your instructions? Roles you added are deleted." ok="Reset instructions" run={() => reset('prompts')} />
</div>
