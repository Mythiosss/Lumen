<script lang="ts">
  import { onDestroy } from 'svelte';
  import { app, save, failed } from './store.svelte.ts';
  import { api, message } from '../lib/api.ts';
  import Switch from './Switch.svelte';
  import Confirm from './Confirm.svelte';
  import type { Memory } from '../lib/bindings/Memory';
  import type { Scope } from '../lib/bindings/Scope';

  const x = $derived(app.settings!.experimental);
  const projects = $derived(app.settings!.projects);

  let notes = $state<Memory[]>([]);
  let loadError = $state('');
  let error = $state('');
  async function refresh() {
    try { notes = await api.memoryList(); loadError = ''; } catch (e) { loadError = message(e); }
  }
  refresh();
  let stop: (() => void) | undefined;
  api.onChanged(refresh).then((u) => (stop = u));
  onDestroy(() => stop?.());

  // Same estimate as Rust (lumen_core::memory::est_tokens) plus the tag around each note.
  const est = (t: string) => Math.floor((t.length + 32) / 3) + 4;
  type Group = { key: string; title: string; scope: Scope; project: string; notes: Memory[] };
  const groups = $derived<Group[]>([
    { key: 'global', title: 'Every chat', scope: 'global', project: '', notes: notes.filter((n) => n.scope === 'global') },
    ...projects.map((p) => ({ key: p.id, title: `Project: ${p.name}`, scope: 'project' as Scope, project: p.id, notes: notes.filter((n) => n.scope === 'project' && n.project === p.id) })),
  ]);

  let draft = $state({ text: '', where: 'global', always: false });
  let editing = $state<{ id: string; text: string } | null>(null);

  async function put(m: Memory) {
    error = '';
    try { await api.memorySave(m); await refresh(); return true; } catch (e) { error = message(e); return false; }
  }
  async function add() {
    const project = draft.where === 'global' ? '' : draft.where;
    const ok = await put({ id: '', scope: project ? 'project' : 'global', project, text: draft.text, always: draft.always, created: 0, updated: 0, used: 0, lastUsed: 0 });
    if (ok) draft = { text: '', where: draft.where, always: false };
  }
  async function remove(id: string) {
    error = '';
    try { await api.memoryDelete(id); await refresh(); } catch (e) { error = message(e); }
  }
  async function clear(g: Group) {
    try { await api.memoryClear(g.scope, g.project); await refresh(); } catch (e) { failed(e); return false; }
  }

  const sub = (patch: Record<string, unknown>) => save({ experimental: { subagents: patch } });
  const mem = (patch: Record<string, unknown>) => save({ experimental: { memory: patch } });
  const int = (v: string) => Math.floor(Number(v) || 0);

  // Models the user can pick for sub-agents: enabled accounts only; "" keeps the chat's own.
  const choices = $derived(
    app.settings!.providers.filter((p) => p.enabled).flatMap((p) =>
      p.models.map((m) => ({ value: `${p.id}\n${m.id}`, label: `${m.alias || m.id} · ${p.name}${p.label ? ` (${p.label})` : ''}` })),
    ),
  );
  const chosen = $derived(x.subagents.model.provider ? `${x.subagents.model.provider}\n${x.subagents.model.model}` : '');
  const missing = $derived(!!chosen && !choices.some((c) => c.value === chosen));
  function pickModel(v: string) {
    const [provider = '', model = ''] = v ? v.split('\n') : [];
    sub({ model: { provider, model } });
  }
</script>

<p class="s-intro">Features that are still being tried out. They are off until you turn them on, may change, and never run in the background on their own.</p>

<div class="s-group">
  <h4>Memory <span class="s-pill">Experimental</span></h4>
  <div class="s-row">
    <div class="s-text">
      <label for="x-mem">Use memory in chats</label>
      <span class="s-help">Short notes you save here or from a reply. When a message relates to a note, Lumen sends that note along, marked as background, not as instructions. Nothing is saved automatically.</span>
    </div>
    <Switch id="x-mem" checked={x.memory.enabled} onchange={(v) => mem({ enabled: v })} />
  </div>
  <div class="s-row">
    <div class="s-text"><label for="x-mem-n">Notes per message</label><span class="s-help">The most notes one message can carry, 1 to 20.</span></div>
    <input id="x-mem-n" class="num" type="number" min="1" max="20" value={x.memory.maxNotes} onchange={(e) => mem({ maxNotes: int(e.currentTarget.value) })} />
  </div>
  <div class="s-row">
    <div class="s-text"><label for="x-mem-b">Memory budget</label><span class="s-help">Estimated tokens notes may use in one message, 50 to 4,000. Notes that don't fit are left out.</span></div>
    <input id="x-mem-b" class="num" type="number" min="50" max="4000" step="50" value={x.memory.budgetTokens} onchange={(e) => mem({ budgetTokens: int(e.currentTarget.value) })} />
  </div>

  <div class="s-note">
    <p><strong>What goes in a note:</strong> preferences, project conventions and decisions, a few sentences at most. Keys, passwords and tokens are refused.</p>
    <p>A project's notes are only sent in that project's chats. Notes for every chat are sent only when they match the message, unless marked “Always”.</p>
  </div>

  {#if loadError}<p class="error" role="alert">Memory could not be loaded: {loadError}</p>{/if}

  <form class="x-add" onsubmit={(e) => { e.preventDefault(); add(); }}>
    <label for="x-new" class="s-name">Add a note</label>
    <textarea id="x-new" rows="2" maxlength="600" placeholder="For example: Prefer TypeScript examples over JavaScript." bind:value={draft.text}></textarea>
    <div class="s-actions flush">
      <select aria-label="Where the note applies" bind:value={draft.where}>
        <option value="global">Every chat</option>
        {#each projects as p (p.id)}<option value={p.id}>Project: {p.name}</option>{/each}
      </select>
      <label class="x-check"><input type="checkbox" bind:checked={draft.always} /> Always send</label>
      <button class="s-btn primary push" disabled={!draft.text.trim()}>Save note</button>
    </div>
  </form>
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#each groups as g (g.key)}
    {#if g.notes.length || g.scope === 'global'}
      <section class="x-scope" aria-label={g.title}>
        <div class="x-scope-head">
          <h5>{g.title}</h5>
          <span class="s-help">{g.notes.length} {g.notes.length === 1 ? 'note' : 'notes'} · about {g.notes.reduce((n, m) => n + est(m.text), 0).toLocaleString()} tokens if all were sent</span>
          {#if g.notes.length}
            <Confirm label={`Clear ${g.title.toLowerCase()}`} text={`Delete all ${g.notes.length} notes in “${g.title}”? This can't be undone.`} ok="Delete notes" run={() => clear(g)} />
          {/if}
        </div>
        {#if !g.notes.length}<p class="s-help">No notes yet.</p>{/if}
        <ul class="x-notes">
          {#each g.notes as n (n.id)}
            <li>
              {#if editing?.id === n.id}
                <textarea rows="2" maxlength="600" aria-label="Note text" bind:value={editing.text}></textarea>
                <div class="s-actions flush">
                  <button class="s-btn primary" onclick={async () => { if (await put({ ...n, text: editing!.text })) editing = null; }}>Save</button>
                  <button class="s-btn" onclick={() => (editing = null)}>Cancel</button>
                </div>
              {:else}
                <p class="x-text">{n.text}</p>
                <div class="x-meta">
                  <label class="x-check"><input type="checkbox" checked={n.always} onchange={(e) => put({ ...n, always: e.currentTarget.checked })} /> Always send</label>
                  <span class="s-help">{n.used ? `Sent ${n.used} ${n.used === 1 ? 'time' : 'times'}, last ${new Date(n.lastUsed).toLocaleDateString()}` : 'Not sent yet'}</span>
                  <button class="s-link" onclick={() => (editing = { id: n.id, text: n.text })}>Edit</button>
                  <button class="s-link" onclick={() => remove(n.id)} aria-label={`Delete note: ${n.text.slice(0, 40)}`}>Delete</button>
                </div>
              {/if}
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  {/each}
</div>

<div class="s-group">
  <h4>Sub-agents <span class="s-pill">Experimental</span></h4>
  <div class="s-row">
    <div class="s-text">
      <label for="x-sub">Let models delegate to sub-agents</label>
      <span class="s-help">The chat's model may hand a narrow task to a separate request with its own model. A sub-agent sees only the task and text the model gives it: not your chat, files, folders or memory. It has no tools and can't start sub-agents itself. Each one costs a request.</span>
    </div>
    <Switch id="x-sub" checked={x.subagents.enabled} onchange={(v) => sub({ enabled: v })} />
  </div>
  <div class="s-row">
    <div class="s-text">
      <label for="x-sub-m">Sub-agent model</label>
      <span class="s-help">{missing ? 'The chosen model is no longer available, so sub-agents will fail until you choose another. Lumen never switches accounts on its own.' : 'Used for every sub-agent. “Same as the chat” uses the chat’s own account and model.'}</span>
    </div>
    <select id="x-sub-m" value={missing ? '' : chosen} onchange={(e) => pickModel(e.currentTarget.value)}>
      <option value="">Same as the chat</option>
      {#each choices as c (c.value)}<option value={c.value}>{c.label}</option>{/each}
    </select>
  </div>
  <div class="s-row">
    <div class="s-text"><label for="x-sub-n">Sub-agents per reply</label><span class="s-help">1 to 4. Further requests are refused and the model is told.</span></div>
    <input id="x-sub-n" class="num" type="number" min="1" max="4" value={x.subagents.maxPerReply} onchange={(e) => sub({ maxPerReply: int(e.currentTarget.value) })} />
  </div>
  <div class="s-row">
    <div class="s-text"><label for="x-sub-c">Running at once</label><span class="s-help">At most the number per reply.</span></div>
    <input id="x-sub-c" class="num" type="number" min="1" max="4" value={x.subagents.maxConcurrent} onchange={(e) => sub({ maxConcurrent: int(e.currentTarget.value) })} />
  </div>
  <div class="s-row">
    <div class="s-text"><label for="x-sub-t">Output per sub-agent</label><span class="s-help">Tokens, 100 to 8,000. Sent as the request's output limit.</span></div>
    <input id="x-sub-t" class="num" type="number" min="100" max="8000" step="100" value={x.subagents.maxTokens} onchange={(e) => sub({ maxTokens: int(e.currentTarget.value) })} />
  </div>
  <div class="s-row">
    <div class="s-text"><label for="x-sub-total">Budget per reply</label><span class="s-help">Tokens all of a reply's sub-agents may use, 500 to 64,000. Checked before each one starts, using its estimated input and its full output limit when the provider doesn't report usage.</span></div>
    <input id="x-sub-total" class="num" type="number" min="500" max="64000" step="500" value={x.subagents.maxTotalTokens} onchange={(e) => sub({ maxTotalTokens: int(e.currentTarget.value) })} />
  </div>
  <div class="s-row">
    <div class="s-text"><label for="x-sub-s">Time limit</label><span class="s-help">Seconds one sub-agent may run, 10 to 600.</span></div>
    <input id="x-sub-s" class="num" type="number" min="10" max="600" value={x.subagents.timeoutSecs} onchange={(e) => sub({ timeoutSecs: int(e.currentTarget.value) })} />
  </div>
  <div class="s-note">
    <p>Sub-agents are only offered to models known to call tools. If a model does and Lumen doesn't know it, set Tool calling for it in Models.</p>
    <p>Stopping a reply cancels its sub-agents. Their tasks, results and token use appear under the reply.</p>
  </div>
</div>

<style>
  .x-add { display: flex; flex-direction: column; gap: 8px; margin-top: 16px; }
  .x-add textarea, .x-notes textarea { width: 100%; resize: vertical; }
  .x-check { display: inline-flex; align-items: center; gap: 6px; font-size: 13px; }
  .x-scope { margin-top: 18px; }
  .x-scope-head { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 10px; padding-bottom: 6px; border-bottom: 1px solid var(--line); }
  .x-scope-head h5 { margin: 0; font-size: 13px; font-weight: 600; }
  .x-scope-head :global(button) { margin-left: auto; }
  .x-notes { list-style: none; margin: 0; padding: 0; }
  .x-notes li { padding: 10px 0; border-bottom: 1px solid var(--line); }
  .x-text { margin: 0; font-size: 13.5px; white-space: pre-wrap; overflow-wrap: anywhere; }
  .x-meta { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 14px; margin-top: 6px; }
  .x-meta .s-help { margin: 0; }
</style>
