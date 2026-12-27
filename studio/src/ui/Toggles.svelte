<script lang="ts">
  import { groupName } from '../document';
  import { studio } from '../studio.svelte';
  import Entries from './Entries.svelte';
  import Icon from './Icon.svelte';
  import LookEditor from './LookEditor.svelte';
  import Row from './Row.svelte';
  import Switch from './Switch.svelte';
  import { t } from '../words.svelte';

</script>

<Entries kind="toggles" title={t('Toggles')} empty={t('Clothes, props and faces that you switch in the game.')}>
  {#snippet actions()}
    <button class="icon" title={t('Add a toggle')} aria-label={t('Add a toggle')} onclick={() => studio.add('toggles')}><Icon name="plus" /></button>
  {/snippet}

  {#snippet side(name, { group })}
    {#if group}<span class="cut dim group">{groupName(group)}</span>{/if}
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
    <Row label={t('By default')} path={['toggles', name, 'on']}>
      <Switch label={t('On by default')} on={toggle.on} onchange={(on) => studio.edit((manifest) => void (manifest.toggles[name]!.on = on))} />
    </Row>
    <LookEditor kind="toggles" {name} look={toggle} />
  {/snippet}
</Entries>

<style>
  .group {
    max-width: 90px;
  }

  .icon[aria-pressed] {
    background: none;
  }
</style>
