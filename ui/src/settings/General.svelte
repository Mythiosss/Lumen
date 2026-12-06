<script lang="ts">
  import { app, save, reset } from './store.svelte.ts';
  import Switch from './Switch.svelte';
  import Confirm from './Confirm.svelte';
  const g = $derived(app.settings!.general);
</script>

<div class="s-group">
  <h4>Startup and closing</h4>
  <div class="s-row">
    <div class="s-text"><label for="g-launch">Launch at sign-in</label><span class="s-help">Start Lumen when you sign in to this computer.</span></div>
    <Switch id="g-launch" checked={g.launchOnStartup} onchange={(v) => save({ general: { launchOnStartup: v } })} />
  </div>
  <div class="s-row">
    <div class="s-text"><label for="g-tray">Keep running in the tray</label><span class="s-help">Closing the window hides Lumen instead of quitting.</span></div>
    <Switch id="g-tray" checked={g.closeToTray} onchange={(v) => save({ general: { closeToTray: v } })} />
  </div>
  <div class="s-row">
    <div class="s-text"><label for="g-hidden">Start in the tray</label>
      <span class="s-help">When launched at sign-in, don't open the window. Needs both settings above.</span></div>
    <Switch id="g-hidden" checked={g.startHidden} disabled={!g.launchOnStartup || !g.closeToTray} onchange={(v) => save({ general: { startHidden: v } })} />
  </div>
  <div class="s-row">
    <div class="s-text"><label for="g-exit">Ask before quitting during a reply</label><span class="s-help">Quitting stops the reply, and the unfinished part is not saved.</span></div>
    <Switch id="g-exit" checked={g.confirmExit} onchange={(v) => save({ general: { confirmExit: v } })} />
  </div>
</div>

<div class="s-group">
  <h4>Getting started</h4>
  <div class="s-row">
    <div class="s-text"><span class="s-name">Welcome guide</span><span class="s-help">Connect a service and set a theme in a few steps. Your existing settings stay as they are.</span></div>
    <button type="button" class="s-btn" onclick={() => { document.querySelector<HTMLDialogElement>('dialog.settings')?.close(); (window as unknown as { lumenWelcome: { open: () => void } }).lumenWelcome.open(); }}>Open</button>
  </div>
</div>

<div class="s-group">
  <h4>Chats</h4>
  <div class="s-row">
    <div class="s-text"><label for="g-start">When Lumen opens</label></div>
    <select id="g-start" value={g.startPage} onchange={(e) => save({ general: { startPage: e.currentTarget.value } })}>
      <option value="new">Start a new chat</option>
      <option value="last">Reopen the last chat</option>
    </select>
  </div>
  <div class="s-row">
    <div class="s-text"><label for="g-model">New chats use</label><span class="s-help">Change the default model in Models.</span></div>
    <select id="g-model" value={g.newChatModel} onchange={(e) => save({ general: { newChatModel: e.currentTarget.value } })}>
      <option value="default">The default model</option>
      <option value="last">The last model used</option>
    </select>
  </div>
  <div class="s-row">
    <div class="s-text"><label for="g-enter">Enter sends the message</label>
      <span class="s-help">{g.enterSends ? 'Shift+Enter starts a new line.' : 'Enter starts a new line. Send with the Send shortcut.'}</span></div>
    <Switch id="g-enter" checked={g.enterSends} onchange={(v) => save({ general: { enterSends: v } })} />
  </div>
</div>

<div class="s-actions">
  <Confirm label="Reset General" text="Put every setting on this page back to its default?" ok="Reset" danger={false} run={() => reset('general')} />
</div>
