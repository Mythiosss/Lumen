<script lang="ts">
  import { app, failed, announce } from './store.svelte.ts';
  import { api } from '../lib/api.ts';
  import type { Project } from '../lib/bindings/Project';
  import type { Status } from '../lib/bindings/Status';

  const projects = $derived(app.settings!.projects);
  let fresh = $state('');
  let open = $state('');
  let statuses = $state<Record<string, Status | string>>({});

  function done(view: typeof app.settings) {
    if (view) app.settings = view;
    announce();
  }

  async function save(p: Project, change: Partial<Project>) {
    try {
      const [view] = await api.projectSave({ ...p, ...change });
      done(view);
    } catch (e) {
      failed(e);
    }
  }

  async function add() {
    const name = fresh.trim();
    if (!name) return;
    try {
      const [view, id] = await api.projectSave({ id: '', name, description: '', instructions: '', instructionFiles: true, folders: [] });
      done(view);
      fresh = '';
      open = id;
    } catch (e) {
      failed(e);
    }
  }

  async function remove(p: Project) {
    try {
      if (await api.projectDelete(p.id)) {
        app.settings = { ...app.settings!, projects: app.settings!.projects.filter((x) => x.id !== p.id) };
        announce();
      }
    } catch (e) {
      failed(e);
    }
  }

  async function addFolder(p: Project) {
    try {
      const view = await api.projectAddFolder(p.id);
      if (view) done(view);
    } catch (e) {
      failed(e);
    }
  }

  async function removeFolder(p: Project, id: string) {
    try {
      done(await api.projectRemoveFolder(p.id, id));
    } catch (e) {
      failed(e);
    }
  }

  async function check(path: string, refresh = false) {
    try {
      statuses[path] = await api.folderStatus(path, refresh);
    } catch (e) {
      statuses[path] = String(e);
    }
  }

  function describe(s: Status | string | undefined) {
    if (s === undefined) return 'Checking…';
    if (typeof s === 'string') return s;
    if (s.problem) return s.problem;
    const x = s.excluded;
    const skipped = [
      x.sensitive && `${x.sensitive} sensitive`,
      x.skippedDirs && `${x.skippedDirs} build or dependency folders`,
      x.ignored && `${x.ignored} ignored by .gitignore`,
      x.links && `${x.links} links`,
    ].filter(Boolean);
    return [
      `${s.files.toLocaleString()} files${s.truncated ? ' (only the first part is searched)' : ''}`,
      skipped.length ? `skipped ${skipped.join(', ')}` : '',
      s.instructionFiles.length ? `has ${s.instructionFiles.join(', ')}` : '',
    ].filter(Boolean).join(' · ');
  }

  $effect(() => {
    for (const p of projects) if (p.id === open) for (const f of p.folders) if (!(f.path in statuses)) check(f.path);
  });
</script>

<p class="s-intro">
  A project groups related chats. Its instructions are sent with every message in those chats, and its folders are searched for files related to each message.
  Lumen only reads the folders; it never changes, runs or uploads them, and only short excerpts are sent with a message.
</p>

<div class="s-group">
  {#each projects as p (p.id)}
    <details class="s-more" open={open === p.id} ontoggle={(e) => { if (e.currentTarget.open) open = p.id; else if (open === p.id) open = ''; }}>
      <summary>{p.name}{p.folders.length ? ` · ${p.folders.length} ${p.folders.length === 1 ? 'folder' : 'folders'}` : ''}</summary>
      <label class="field">Name <input value={p.name} maxlength="80" onchange={(e) => e.currentTarget.value.trim() && save(p, { name: e.currentTarget.value.trim() })} /></label>
      <label class="field">Description <input value={p.description} maxlength="300" placeholder="Optional" onchange={(e) => save(p, { description: e.currentTarget.value })} /></label>
      <label class="field">Instructions
        <textarea rows="4" value={p.instructions} placeholder="For example: This is a Rust and Svelte desktop app. Prefer small changes."
          onchange={(e) => save(p, { instructions: e.currentTarget.value })}></textarea>
      </label>

      <h4 class="p-h">Folders</h4>
      {#if !p.folders.length}<p class="s-help">No folders yet.</p>{/if}
      <ul class="p-folders">
        {#each p.folders as f (f.id)}
          {@const s = statuses[f.path]}
          <li class:bad={typeof s === 'string' || !!(s && s.problem)}>
            <div class="p-ftext"><span class="p-path" title={f.path}>{f.path}</span><span class="s-help">{describe(s)}</span></div>
            <button type="button" class="s-btn" onclick={() => api.folderOpen(f.path).catch(failed)}>Open</button>
            <button type="button" class="s-btn" onclick={() => check(f.path, true)} aria-label="Rescan {f.path}">Rescan</button>
            <button type="button" class="s-btn" onclick={() => removeFolder(p, f.id)} aria-label="Remove {f.path} from the project">Remove</button>
          </li>
        {/each}
      </ul>
      <div class="s-actions"><button type="button" class="s-btn" onclick={() => addFolder(p)}>Add folder…</button></div>

      <label class="s-row p-check">
        <span class="s-text"><span>Read LUMEN.md and AGENTS.md</span><span class="s-help">When a folder has them at its top level, they are sent as project context. They can't override Lumen's rules or your instructions.</span></span>
        <input type="checkbox" checked={p.instructionFiles} onchange={(e) => save(p, { instructionFiles: e.currentTarget.checked })} />
      </label>

      <div class="s-actions"><button type="button" class="s-btn danger" onclick={() => remove(p)}>Delete project</button></div>
    </details>
  {/each}
  {#if !projects.length}<p class="s-help">No projects yet.</p>{/if}
  <form class="s-actions" onsubmit={(e) => { e.preventDefault(); add(); }}>
    <input bind:value={fresh} placeholder="New project name" aria-label="New project name" maxlength="80" autocomplete="off" />
    <button type="submit" class="s-btn" disabled={!fresh.trim()}>Add project</button>
  </form>
</div>

<style>
  .p-h { margin: 14px 0 6px; }
  .p-folders { list-style: none; margin: 0; padding: 0; }
  .p-folders li { display: flex; align-items: center; gap: 6px; padding: 6px 0; border-top: 1px solid var(--line); }
  .p-folders li:first-child { border-top: 0; }
  .p-ftext { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .p-path { font: 12.5px var(--mono); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .p-folders li.bad .s-help { color: var(--danger-text); }
  .p-check { margin-top: 10px; }
</style>
