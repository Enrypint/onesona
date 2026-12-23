<script lang="ts">
  import { blank, unusedName } from '../document';
  import type { Spring } from '../engine';
  import { studio } from '../studio.svelte';
  import BonePicker from './BonePicker.svelte';
  import Entries from './Entries.svelte';
  import NumberField from './NumberField.svelte';
  import Row from './Row.svelte';

  const TUNING = [
    ['stiffness', 'Stiffness', [0, 4], 0.01],
    ['drag', 'Drag', [0, 1], 0.01],
    ['gravity', 'Gravity', [0, 4], 0.01],
    ['radius', 'Radius', [0, 0.2], 0.001],
  ] as const;

  const own = $derived((studio.model?.springs.length ?? 0) - Object.keys(studio.manifest!.springs).length);

  const edit = (name: string, change: (spring: Spring) => void, gesture?: string) =>
    studio.edit((manifest) => change(manifest.springs[name]!), gesture && `${name} ${gesture}`);

  function add(bone: string) {
    const name = unusedName(bone, studio.manifest!.springs);
    studio.edit((manifest) => void (manifest.springs[name] = { ...blank('springs'), bone }));
    studio.select('springs', name);
  }
</script>

<Entries
  kind="springs"
  title="Springs"
  empty={own > 0
    ? `The model brings ${own} spring chains of its own. Drag the character to see them move.`
    : 'Bones that swing, such as ears or a tail. Choose the first bone of a chain.'}
>
  {#snippet actions()}
    <BonePicker label="Add a spring" caption="" loose onpick={add} />
  {/snippet}

  {#snippet side()}{/snippet}

  {#snippet body(name, spring)}
    <Row label="First bone" path={['springs', name, 'bone']}>
      <BonePicker label="First bone of the chain" loose value={spring.bone} onpick={(bone) => edit(name, (s) => void (s.bone = bone))} />
    </Row>
    {#each TUNING as [key, label, range, step] (key)}
      <Row {label} path={['springs', name, key]}>
        <NumberField {label} value={spring[key]} range={[...range]} {step} onchange={(value) => edit(name, (s) => void (s[key] = value), key)} />
      </Row>
    {/each}
  {/snippet}
</Entries>
