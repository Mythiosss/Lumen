<script lang="ts">
  // A button that asks first, in Lumen's confirmation dialog. For settings-only actions (resets, deleting
  // a role); anything that deletes chats, keys or files is confirmed by Rust in the isolated window.
  import { mount, unmount, onDestroy } from 'svelte';
  import ConfirmDialog from '../lib/ConfirmDialog.svelte';
  import { app } from './store.svelte.ts';
  let { label, text, ok, run, danger = true }: { label: string; text: string; ok: string; run: () => unknown; danger?: boolean } = $props();
  let trigger = $state<HTMLButtonElement>();
  let dialog: ReturnType<typeof mount> | null = null;

  // Mounted on <body>, outside the settings page's layout, so no container can hide or clip it.
  function ask() {
    dialog ??= mount(ConfirmDialog, {
      target: document.body,
      props: { title: label, message: text, ok, tone: danger ? 'danger' : 'warning', accept, cancel: close },
    });
  }

  function close() {
    if (dialog) void unmount(dialog);
    dialog = null;
    trigger?.focus();
  }

  async function accept() {
    if ((await run()) === false) throw new Error(app.save.message || 'That did not work.');
    close();
  }

  onDestroy(() => dialog && void unmount(dialog));
</script>

<button type="button" class="s-btn {danger ? 'danger' : ''}" bind:this={trigger} onclick={ask}>{label}</button>
