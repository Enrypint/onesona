<script lang="ts">
  let { value, label, placeholder, onchange }: { value: string; label: string; placeholder?: string; onchange: (value: string) => void } =
    $props();
</script>

<input
  aria-label={label}
  spellcheck="false"
  {placeholder}
  {value}
  oninput={(event) => onchange(event.currentTarget.value)}
  onkeydown={(event) => event.key === 'Enter' && event.currentTarget.blur()}
/>
