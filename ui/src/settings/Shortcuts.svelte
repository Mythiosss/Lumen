<script lang="ts">
  import { app, save, reset } from './store.svelte.ts';
  import { ACTIONS, comboFromEvent, formatCombo } from '../lib/shortcuts.ts';
  import Confirm from './Confirm.svelte';

  const map = $derived(app.settings!.shortcutsEffective);
  let recording = $state('');

  function record(e: KeyboardEvent, action: string) {
    if (recording !== action) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === 'Escape' && !e.ctrlKey && !e.metaKey && !e.altKey) {
      recording = '';
      return;
    }
    if (e.key === 'Tab') return;
    const combo = comboFromEvent(e);
    if (!combo) return;
    recording = '';
    save({ shortcuts: { [action]: combo } });
  }
</script>

<p class="s-intro">Select a shortcut, then press the new key combination. Esc cancels.</p>

<div class="s-group">
  {#each ACTIONS as a (a.id)}
    <div class="s-row">
      <div class="s-text"><span class="s-name" id="k-{a.id}">{a.label}</span></div>
      <div class="s-control">
        <button type="button" class="s-btn" aria-labelledby="k-{a.id} k-{a.id}-v" aria-pressed={recording === a.id}
          onclick={() => (recording = recording === a.id ? '' : a.id)} onkeydown={(e) => record(e, a.id)} onblur={() => recording === a.id && (recording = '')}>
          <kbd id="k-{a.id}-v">{recording === a.id ? 'Press keys…' : formatCombo(map[a.id] ?? '', app.os)}</kbd>
        </button>
        {#if map[a.id]}
          <button type="button" class="s-link" onclick={() => save({ shortcuts: { [a.id]: '' } })} aria-label="Turn off {a.label} shortcut">Turn off</button>
        {/if}
      </div>
    </div>
  {/each}
</div>

<div class="s-note"><p>Esc and the function keys work alone. Other shortcuts need Ctrl or Alt, so they don't get in the way of typing.</p></div>

<div class="s-actions">
  <Confirm label="Reset Shortcuts" text="Put every shortcut back to its default?" ok="Reset" danger={false} run={() => reset('shortcuts')} />
</div>
