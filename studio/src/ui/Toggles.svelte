<script lang="ts">
  import { blank, unusedName } from '../document';
  import { studio } from '../studio.svelte';
  import Entries from './Entries.svelte';
  import Icon from './Icon.svelte';
  import LookEditor from './LookEditor.svelte';
  import Row from './Row.svelte';

  function add() {
    const name = unusedName('Toggle', studio.manifest!.toggles);
    studio.edit((manifest) => void (manifest.toggles[name] = blank('toggles')));
    studio.select('toggles', name);
  }
</script>

<Entries kind="toggles" title="Toggles" empty="Changes that players switch on and off, such as a hat or a face.">
  {#snippet actions()}
    <button class="icon" title="Add a toggle" aria-label="Add a toggle" onclick={add}><Icon name="plus" /></button>
  {/snippet}

  {#snippet side(name)}
    <button
      class="icon"
      title="Try it (Space)"
      aria-label="Try {name}"
      aria-pressed={studio.worn[name]}
      onclick={() => studio.wear(name, !studio.worn[name])}
    >
      <Icon name={studio.worn[name] ? 'eye' : 'hidden'} />
    </button>
  {/snippet}

  {#snippet body(name, toggle)}
    <Row label="At start" path={['toggles', name, 'on']}>
      <button
        role="switch"
        aria-checked={toggle.on}
        aria-label="On at start"
        onclick={() => studio.edit((manifest) => void (manifest.toggles[name]!.on = !toggle.on))}>{toggle.on ? 'On' : 'Off'}</button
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
