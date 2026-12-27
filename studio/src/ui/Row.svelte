<script lang="ts">
  // One setting: its name, its value, whether the chosen game changes it, and what is wrong with it.
  import type { Snippet } from 'svelte';
  import { studio } from '../studio.svelte';
  import Icon from './Icon.svelte';
  import { t } from '../words.svelte';

  let { label, path = [], children }: { label: string; path?: string[]; children: Snippet } = $props();

  const changed = $derived(path.length > 0 && studio.overrides(path));
  const problem = $derived(
    studio.problems.find(({ at, game }) => (!game || game === studio.game) && at.length === path.length && at.every((key, i) => key === path[i])),
  );
</script>

<div class={["row", { changed }]} data-at={JSON.stringify(path)}>
  <span class="label cut">{label}</span>
  <div class="value">{@render children()}</div>
  {#if changed}
    <button class="icon" title={t('Back to the common value')} aria-label={t('Reset {label}', { label })} onclick={() => studio.reset(path)}>
      <Icon name="reset" />
    </button>
  {/if}
</div>
{#if problem}<p class={{ fatal: problem.fatal }}>{problem.message}</p>{/if}

<style>
  .row {
    position: relative;
    display: grid;
    grid-template-columns: var(--label, 76px) minmax(0, 1fr) auto;
    align-items: center;
    min-height: var(--row);
    padding: 1px var(--pad);
  }

  .label {
    color: var(--dim);
  }

  .changed .label {
    color: var(--text);
    font-weight: 650;
  }

  .value {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  p {
    margin: 1px var(--pad) 5px calc(var(--label, 76px) + var(--pad));
    font-size: var(--small);
    line-height: 14px;
    user-select: text;
  }

  .fatal {
    color: var(--bad);
  }
</style>
