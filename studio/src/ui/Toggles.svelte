<script lang="ts">
  import { blank, unusedName } from '../document';
  import { studio } from '../studio.svelte';
  import Entries from './Entries.svelte';
  import Icon from './Icon.svelte';
  import LookEditor from './LookEditor.svelte';
  import Row from './Row.svelte';
  import { t } from '../words.svelte';

  function add() {
    const name = unusedName(t('Toggle'), studio.manifest!.toggles);
    studio.edit((manifest) => void (manifest.toggles[name] = blank('toggles')));
    studio.select('toggles', name);
  }
</script>

<Entries kind="toggles" title={t('Toggles')} empty={t('Changes that players switch on and off, such as a hat or a face.')}>
  {#snippet actions()}
    <button class="icon" title={t('Add a toggle')} aria-label={t('Add a toggle')} onclick={add}><Icon name="plus" /></button>
  {/snippet}

  {#snippet side(name)}
    <button
      class="icon"
      title={t('Try it (Space)')}
      aria-label={t('Try {name}', { name })}
      aria-pressed={studio.worn[name]}
      onclick={() => studio.wear(name, !studio.worn[name])}
    >
      <Icon name={studio.worn[name] ? 'eye' : 'hidden'} />
    </button>
  {/snippet}

  {#snippet body(name, toggle)}
    <Row label={t('At start')} path={['toggles', name, 'on']}>
      <button
        role="switch"
        aria-checked={toggle.on}
        aria-label={t('On at start')}
        onclick={() => studio.edit((manifest) => void (manifest.toggles[name]!.on = !toggle.on))}>{toggle.on ? t('On') : t('Off')}</button
      >
    </Row>
    <LookEditor kind="toggles" {name} look={toggle} />
  {/snippet}
</Entries>

<style>
  [role='switch'] {
    background: var(--field);
    box-shadow: inset 0 0 0 1px var(--line);
  }

  [role='switch'][aria-checked='true'] {
    background: var(--fill);
  }

  .icon[aria-pressed] {
    background: none;
  }
</style>
