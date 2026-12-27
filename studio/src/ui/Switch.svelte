<script lang="ts">
  let { label, on, disabled = false, onchange }: { label?: string; on: boolean; disabled?: boolean; onchange: (on: boolean) => void } = $props();
</script>

<input type="checkbox" role="switch" aria-label={label} checked={on} {disabled} onchange={(event) => onchange(event.currentTarget.checked)} />

<style>
  input {
    flex: none;
    width: 28px;
    height: 16px;
    margin: 0;
    appearance: none;
    border-radius: 8px;
    box-shadow: none;
    background: var(--fill) radial-gradient(circle at 8px 8px, var(--panel) 5.5px, transparent 6px);

    &:checked {
      background: var(--text) radial-gradient(circle at 20px 8px, var(--panel) 5.5px, transparent 6px);
    }
    &:disabled {
      opacity: 0.5;
    }
  }
</style>
