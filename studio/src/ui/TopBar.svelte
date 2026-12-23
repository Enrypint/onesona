<script lang="ts">
  import { openFile, openFolder, saveAvatar } from '../commands';
  import { studio } from '../studio.svelte';
  import Icon from './Icon.svelte';
  import Keys from './Keys.svelte';

  function switchTheme() {
    const dark = matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
    studio.theme = (studio.theme || dark) === 'dark' ? 'light' : 'dark';
    localStorage.setItem('theme', studio.theme);
  }
</script>

<header>
  <strong>Sona Studio</strong>
  {#if studio.doc}
    <span class="cut name">{studio.doc.manifest.name || 'No name'}{studio.doc === studio.saved ? '' : ' (not saved)'}</span>
    <button class="icon" title="Undo (Ctrl Z)" aria-label="Undo" disabled={!studio.canUndo} onclick={() => studio.undo()}>
      <Icon name="undo" />
    </button>
    <button class="icon" title="Redo (Ctrl Shift Z)" aria-label="Redo" disabled={!studio.canRedo} onclick={() => studio.redo()}>
      <Icon name="redo" />
    </button>
  {/if}
  <span class="space"></span>
  <Keys />
  <button class="icon" title="Light or dark" aria-label="Switch between light and dark" onclick={switchTheme}><Icon name="theme" /></button>
  {#if studio.doc}
    <button title="Ctrl O" onclick={openFile}>Open</button>
    <button onclick={openFolder}>Open folder</button>
    <button class="primary" title="Ctrl S" onclick={saveAvatar}>Save .sona</button>
  {/if}
</header>

<style>
  header {
    display: flex;
    align-items: center;
    gap: 2px;
    height: 36px;
    padding: 0 8px 0 var(--pad);
    border-bottom: 1px solid var(--line);
  }

  strong {
    font-size: var(--title);
    font-weight: 700;
    letter-spacing: -0.01em;
  }

  .name {
    margin: 0 8px 0 14px;
    font-size: var(--title);
  }

  .space {
    flex: 1;
  }

  .primary {
    margin-left: 6px;
    padding: 0 12px;
  }
</style>
