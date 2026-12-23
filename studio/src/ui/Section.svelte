<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';

  interface Props {
    title: string;
    count?: number;
    open?: boolean;
    actions?: Snippet;
    children: Snippet;
  }
  let { title, count, open = true, actions, children }: Props = $props();
</script>

<details {open}>
  <summary>
    <Icon name="caret" />
    <h2>{title}</h2>
    {#if count}<span class="dim">{count}</span>{/if}
    {#if actions}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <span class="actions" onclick={(event) => event.preventDefault()}>{@render actions()}</span>
    {/if}
  </summary>
  {@render children()}
</details>

<style>
  details {
    border-top: 1px solid var(--line);
    padding-bottom: 8px;
  }

  details:not([open]) {
    padding-bottom: 0;
  }

  summary {
    position: sticky;
    z-index: 1;
    top: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 var(--pad) 0 4px;
    background: var(--panel);
    list-style: none;
  }

  summary :global(svg:first-child) {
    margin-right: -4px;
    color: var(--dim);
  }

  details[open] > summary > :global(svg) {
    transform: rotate(90deg);
  }

  h2 {
    font-size: var(--body);
    font-weight: 650;
  }

  .actions {
    display: flex;
    margin-left: auto;
    margin-right: -8px;
  }
</style>
