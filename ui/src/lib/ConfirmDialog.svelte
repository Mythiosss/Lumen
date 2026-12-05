<script lang="ts">
  // Lumen's one confirmation dialog. Cancel is focused when it opens, so Enter cancels; Escape cancels;
  // Tab moves between the two buttons. After "yes" it shows a working state until `accept` settles,
  // and stays open with the error if it fails. Used in the isolated confirm window (destructive
  // actions, answered through Rust) and inside Settings (settings-only resets).
  import { onMount, tick } from 'svelte';
  import { message as text } from './api.ts';

  type Props = {
    title: string;
    message: string;
    ok: string;
    tone?: 'danger' | 'warning';
    wide?: boolean;
    /** Runs the action. Rejecting shows the error in the dialog. */
    accept: () => unknown;
    cancel: () => void;
  };
  let { title, message, ok, tone = 'danger', wide = false, accept, cancel }: Props = $props();

  let stage = $state<'asking' | 'working' | 'failed'>('asking');
  let error = $state('');
  let cancelled = false;
  let dialog: HTMLDialogElement;
  let first = $state<HTMLButtonElement>();

  onMount(() => {
    dialog.showModal();
    first?.focus();
  });

  async function yes() {
    if (stage !== 'asking') return; // one "yes" only
    stage = 'working';
    try {
      await accept();
    } catch (e) {
      error = text(e);
      stage = 'failed';
      await tick();
      first?.focus();
    }
  }

  function no() {
    if (stage !== 'working' && !cancelled) {
      cancelled = true;
      cancel();
    }
  }

  // Escape fires "cancel" on a modal dialog: route it through no() so it never closes mid-action.
  function onEscape(e: Event) {
    e.preventDefault();
    no();
  }

  // Handle Escape directly (Chromium CloseWatcher ignores Escape on a fresh window without prior
  // user activation) and keep Tab inside the dialog, cycling through its enabled buttons.
  function trap(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      no();
      return;
    }
    if (e.key !== 'Tab') return;
    const buttons = [...dialog.querySelectorAll<HTMLButtonElement>('button:not(:disabled)')];
    if (!buttons.length) return e.preventDefault();
    const i = buttons.indexOf(document.activeElement as HTMLButtonElement);
    const next = e.shiftKey ? (i <= 0 ? buttons.length - 1 : i - 1) : (i + 1) % buttons.length;
    e.preventDefault();
    buttons[next].focus();
  }
</script>

<dialog bind:this={dialog} class="lumen-confirm" class:wide data-tone={tone} role="alertdialog"
  aria-labelledby="lc-title" aria-describedby="lc-text" aria-busy={stage === 'working'} oncancel={onEscape} onkeydown={trap}>
  <div class="lc-head">
    <span class="lc-icon" aria-hidden="true">
      <svg viewBox="0 0 24 24"><path d="M12 4.5 2.8 19.5h18.4z" /><path d="M12 10v4.5M12 17.2v.1" /></svg>
    </span>
    <h2 id="lc-title">{title}</h2>
  </div>
  <p id="lc-text">{message}</p>
  {#if stage === 'failed'}
    <div class="error" role="alert">{error}</div>
  {/if}
  <div class="actions">
    {#if stage === 'failed'}
      <button type="button" bind:this={first} onclick={cancel}>Close</button>
    {:else}
      <button type="button" bind:this={first} disabled={stage === 'working'} onclick={no}>Cancel</button>
      <button type="button" class={tone === 'danger' ? 'danger-btn' : 'primary'} disabled={stage === 'working'} onclick={yes}>
        {stage === 'working' ? 'Working…' : ok}
      </button>
    {/if}
  </div>
  {#if stage === 'working'}<span class="lc-sr" role="status">Working…</span>{/if}
</dialog>
