<script lang="ts">
  let { id, checked, disabled = false, onchange }: { id: string; checked: boolean; disabled?: boolean; onchange: (v: boolean) => void } = $props();
</script>

<input type="checkbox" role="switch" class="s-switch" {id} {checked} {disabled} onchange={(e) => onchange(e.currentTarget.checked)} />
