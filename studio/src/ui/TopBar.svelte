<script lang="ts">
  import { studio } from '../studio.svelte';
  import Icon from './Icon.svelte';
  import Keys from './Keys.svelte';
  import { t } from '../words.svelte';

  /** The author wants to leave with changes that are not saved. */
  let leaving = $state(false);
  const isSaved = $derived(studio.doc === studio.saved);
  const back = () => studio.host?.back();

  async function saveAndLeave() {
    leaving = false;
    if (await studio.save()) back();
  }
</script>

<header>
  <button onclick={() => (isSaved ? back() : (leaving = true))}>{t('Back')}</button>
  {#if studio.doc}
    <span class="cut name">{studio.doc.manifest.name || t('No name')}{isSaved ? '' : ` (${t('not saved')})`}</span>
    <button class="icon" title={`${t('Undo')} (Ctrl Z)`} aria-label={t('Undo')} disabled={!studio.canUndo} onclick={() => studio.undo()}>
      <Icon name="undo" />
    </button>
    <button class="icon" title={`${t('Redo')} (Ctrl Shift Z)`} aria-label={t('Redo')} disabled={!studio.canRedo} onclick={() => studio.redo()}>
      <Icon name="redo" />
    </button>
  {/if}
  <span class="space"></span>
  <Keys />
  {#if leaving}
    <span>{t('Save the changes?')}</span>
    <button class="primary" onclick={saveAndLeave}>{t('Save')}</button>
    <button onclick={back}>{t("Don't save")}</button>
    <button onclick={() => (leaving = false)}>{t('Cancel')}</button>
  {:else if studio.doc}
    <button class="primary" title="Ctrl S" disabled={isSaved} onclick={() => studio.save()}>{t('Save')}</button>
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

  .name {
    margin: 0 8px 0 14px;
    font-size: var(--title);
  }

  .space {
    flex: 1;
  }

  .primary:disabled {
    background: var(--fill);
    color: var(--dim);
  }

  .primary {
    margin-left: 6px;
    padding: 0 12px;
  }
</style>
