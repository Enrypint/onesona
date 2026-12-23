<script lang="ts" generics="T extends string">
  // A few options side by side.
  let { value, options, label, onchange }: { value: T; options: Record<T, string>; label: string; onchange: (value: T) => void } = $props();
</script>

<div role="group" aria-label={label}>
  {#each Object.entries(options) as [id, name] (id)}
    <button aria-pressed={id === value} onclick={() => onchange(id as T)}>{name}</button>
  {/each}
</div>

<style>
  div {
    display: flex;
    gap: 1px;
  }

  button {
    padding: 0 7px;
    color: var(--dim);
  }

  button[aria-pressed='true'] {
    color: var(--text);
  }
</style>
