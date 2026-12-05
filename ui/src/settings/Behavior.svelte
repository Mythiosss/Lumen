<script lang="ts">
  import { app, save, reset } from './store.svelte.ts';
  import Switch from './Switch.svelte';
  import Confirm from './Confirm.svelte';

  const b = $derived(app.settings!.behavior);
  const p = $derived(b.params);
  const efforts = ['minimal', 'low', 'medium', 'high', 'xhigh', 'max'];

  /** An empty field means "leave it to the provider", sent as null so Rust clears it. */
  const num = (v: string) => (v.trim() === '' ? null : Number(v));
  const param = (field: string, value: unknown) => save({ behavior: { params: { [field]: value } } });
</script>

<p class="s-intro">Defaults for every chat. A provider or model can override them. Empty fields use the provider's own default.</p>

<div class="s-group">
  <h4>Replies</h4>
  <div class="s-row">
    <div class="s-text"><label for="b-style">Response style</label><span class="s-help">Added to the instructions of every chat.</span></div>
    <select id="b-style" value={b.style} onchange={(e) => save({ behavior: { style: e.currentTarget.value } })}>
      <option value="default">No preference</option>
      <option value="concise">Concise</option>
      <option value="detailed">Detailed</option>
    </select>
  </div>
  <div class="s-row">
    <div class="s-text"><label for="b-temp">Temperature</label><span class="s-help">0 to 2. Lower is more predictable, higher more varied.</span></div>
    <input id="b-temp" class="num" type="number" min="0" max="2" step="0.1" value={p.temperature ?? ''} placeholder="Default" onchange={(e) => param('temperature', num(e.currentTarget.value))} />
  </div>
  <div class="s-row">
    <div class="s-text"><label for="b-max">Maximum reply length</label><span class="s-help">In tokens. Anthropic requires a value, so Lumen sends 32,000 there when this is empty.</span></div>
    <input id="b-max" class="num" type="number" min="1" step="1" value={p.maxTokens ?? ''} placeholder="Default" onchange={(e) => param('maxTokens', num(e.currentTarget.value))} />
  </div>
  <div class="s-row">
    <div class="s-text"><label for="b-effort">Reasoning effort</label><span class="s-help">Only for models that reason before answering. Others ignore it.</span></div>
    <select id="b-effort" value={p.reasoningEffort ?? ''} onchange={(e) => param('reasoningEffort', e.currentTarget.value || null)}>
      <option value="">Default</option>
      {#each efforts as x (x)}<option value={x}>{x}</option>{/each}
    </select>
  </div>
  <div class="s-row">
    <div class="s-text"><label for="b-stream">Show replies as they are written</label><span class="s-help">Turn off if a proxy or server breaks streaming.</span></div>
    <Switch id="b-stream" checked={p.stream ?? true} onchange={(v) => param('stream', v ? null : false)} />
  </div>
  <div class="s-row">
    <div class="s-text"><label for="b-usage">Show token usage under replies</label></div>
    <Switch id="b-usage" checked={b.showUsage} onchange={(v) => save({ behavior: { showUsage: v } })} />
  </div>
</div>

<div class="s-group">
  <h4>Conversation history</h4>
  <div class="s-row">
    <div class="s-text"><label for="b-hist">Earlier messages to send</label><span class="s-help">0 sends the whole chat. Fewer messages cost less but the model remembers less.</span></div>
    <input id="b-hist" class="num" type="number" min="0" step="1" value={b.historyLimit} onchange={(e) => save({ behavior: { historyLimit: Math.max(0, Math.floor(Number(e.currentTarget.value) || 0)) } })} />
  </div>
  <div class="s-row">
    <div class="s-text"><label for="b-fit">Fit long chats to the model</label><span class="s-help">Leave out the oldest messages when a chat would exceed the model's context window. Needs the context size in Models.</span></div>
    <Switch id="b-fit" checked={b.fitContext} onchange={(v) => save({ behavior: { fitContext: v } })} />
  </div>
</div>

<div class="s-group">
  <h4>Network</h4>
  <div class="s-row">
    <div class="s-text"><label for="b-timeout">Timeout</label><span class="s-help">Seconds to wait for a provider, 5 to 3600. Default 120.</span></div>
    <input id="b-timeout" class="num" type="number" min="5" max="3600" step="1" value={p.timeout ?? ''} placeholder="120" onchange={(e) => param('timeout', num(e.currentTarget.value))} />
  </div>
  <div class="s-row">
    <div class="s-text"><label for="b-retries">Retries</label><span class="s-help">For rate limits and temporary server errors, 0 to 5. Default 2.</span></div>
    <input id="b-retries" class="num" type="number" min="0" max="5" step="1" value={p.retries ?? ''} placeholder="2" onchange={(e) => param('retries', num(e.currentTarget.value))} />
  </div>
</div>

<div class="s-actions">
  <Confirm label="Reset AI Behavior" text="Put every setting on this page back to its default?" ok="Reset" danger={false} run={() => reset('behavior')} />
</div>
