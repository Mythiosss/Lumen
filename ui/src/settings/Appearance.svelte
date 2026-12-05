<script lang="ts">
  import { app, save, reset } from './store.svelte.ts';
  import Confirm from './Confirm.svelte';
  const a = $derived(app.settings!.appearance);
  const scales = [80, 90, 100, 110, 125, 150];
</script>

<div class="s-group">
  <div class="s-row">
    <div class="s-text"><label for="a-theme">Theme</label><span class="s-help">System follows your computer's light or dark mode.</span></div>
    <select id="a-theme" value={a.theme} onchange={(e) => save({ appearance: { theme: e.currentTarget.value } })}>
      <option value="system">System</option>
      <option value="light">Light</option>
      <option value="dark">Dark</option>
    </select>
  </div>
  <div class="s-row">
    <div class="s-text"><label for="a-font">Font</label><span class="s-help">The system font can read better for some languages.</span></div>
    <select id="a-font" value={a.font} onchange={(e) => save({ appearance: { font: e.currentTarget.value } })}>
      <option value="geist">Geist</option>
      <option value="system">System font</option>
    </select>
  </div>
  <div class="s-row">
    <div class="s-text"><label for="a-size">Reply text size</label></div>
    <div class="s-control">
      <input id="a-size" type="range" min="12" max="22" step="1" value={a.fontSize} aria-valuetext="{a.fontSize} pixels"
        onchange={(e) => save({ appearance: { fontSize: Number(e.currentTarget.value) } })} />
      <span class="mono">{a.fontSize}px</span>
    </div>
  </div>
  <div class="s-row">
    <div class="s-text"><label for="a-zoom">Zoom</label><span class="s-help">Makes everything in the window larger or smaller.</span></div>
    <select id="a-zoom" value={String(a.uiScale)} onchange={(e) => save({ appearance: { uiScale: Number(e.currentTarget.value) } })}>
      {#each scales.includes(a.uiScale) ? scales : [...scales, a.uiScale].sort((x, y) => x - y) as s (s)}
        <option value={String(s)}>{s}%</option>
      {/each}
    </select>
  </div>
</div>

<div class="s-actions">
  <Confirm label="Reset Appearance" text="Put theme, font, text size and zoom back to their defaults?" ok="Reset" danger={false} run={() => reset('appearance')} />
</div>
