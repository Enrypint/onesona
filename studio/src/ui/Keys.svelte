<script lang="ts">
  import Icon from './Icon.svelte';
  import { t, type Words } from '../words.svelte';

  const KEYS: [keys: string, what: Words][] = [
    ['Ctrl O', 'Open a file'],
    ['Ctrl S', 'Save the .sona file'],
    ['Ctrl Z', 'Undo'],
    ['Ctrl Shift Z', 'Redo'],
    ['Space', 'Try the selected toggle or reaction'],
    ['F2', 'Rename'],
    ['Delete', 'Delete the selected entry'],
    ['Alt ↑ ↓', 'Move the entry up or down'],
    ['Esc', 'Select nothing'],
    ['1 … 7', 'Poses'],
    ['V', 'Next view'],
    ['F', 'Show the whole avatar'],
    ['G R S', 'Move, rotate or scale the prop'],
    ['Shift drag', 'Change a number slowly'],
  ];
</script>

<button class="icon" title={t('Keyboard shortcuts')} aria-label={t('Keyboard shortcuts')} popovertarget="keys"><Icon name="keys" /></button>
<table id="keys" class="popup" popover="auto">
  <tbody>
    {#each KEYS as [key, what] (key)}<tr><th>{key}</th><td>{t(what)}</td></tr>{/each}
  </tbody>
</table>

<style>
  table {
    inset: 34px 8px auto auto;
    padding: 8px 10px;
  }

  th {
    padding: 2px 18px 2px 0;
    font-weight: 450;
    text-align: left;
    color: var(--dim);
  }

  td {
    padding: 0;
  }
</style>
