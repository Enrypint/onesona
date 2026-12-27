<script lang="ts">
  // A number of a chain. It can be one for all bones, or change from the first bone to the last.
  import type { Along } from '../engine';
  import Icon from './Icon.svelte';
  import NumberField from './NumberField.svelte';
  import { t } from '../words.svelte';

  interface Props {
    value: Along;
    label: string;
    range: [min: number, max: number];
    step?: number;
    unit?: string;
    onchange: (value: Along) => void;
  }
  let { value, label, range, step = 0.01, unit = '', onchange }: Props = $props();

  const changes = $derived(Array.isArray(value));
  const numbers = $derived(Array.isArray(value) ? value : [value]);
  const last = $derived(numbers.length - 1);

  /** Moves one end. What is between them follows by its distance. */
  function set(end: number, next: number) {
    if (!changes) return onchange(next);
    const by = next - numbers[end]!;
    const share = (i: number) => (last ? 1 - Math.abs(i - end) / last : 1);
    onchange(numbers.map((number, i) => Math.min(range[1], Math.max(range[0], Number((number + by * share(i)).toFixed(4))))));
  }
</script>

{#if changes}
  <NumberField label={t('{label} of the first bone', { label })} value={numbers[0]!} {range} {step} {unit} onchange={(next) => set(0, next)} />
{/if}
<NumberField label={changes ? t('{label} of the last bone', { label }) : label} value={numbers[last]!} {range} {step} {unit} onchange={(next) => set(last, next)} />
<button
  class="icon"
  title={t('Another value for the last bone')}
  aria-label={t('Another value for the last bone')}
  aria-pressed={changes}
  onclick={() => onchange(changes ? numbers[0]! : [numbers[0]!, numbers[0]!])}
>
  <Icon name="along" />
</button>
