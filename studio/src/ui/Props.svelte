<script lang="ts">
  import { boneName } from '../bones';
  import type { Prop } from '../engine';
  import { opening } from '../opening.svelte';
  import { studio } from '../studio.svelte';
  import BonePicker from './BonePicker.svelte';
  import Entries from './Entries.svelte';
  import Icon from './Icon.svelte';
  import NumberField from './NumberField.svelte';
  import Row from './Row.svelte';
  import { t } from '../words.svelte';

  const edit = (name: string, change: (prop: Prop) => void, gesture?: string) =>
    studio.edit((manifest) => change(manifest.props[name]!), gesture && `${name} ${gesture}`);

  async function add() {
    if (await opening.pick()) studio.addProp(await opening.model());
  }

  async function replace(name: string) {
    if (!(await opening.pick())) return;
    const model = await opening.model();
    studio.edit((manifest, files) => {
      files[`props/${model.name}`] = model.bytes;
      manifest.props[name]!.model = `props/${model.name}`;
    });
  }

  const makeToggle = (prop: string) => studio.add('toggles', prop, { on: true, show: [prop] });
</script>

<Entries kind="props" title={t('Props')} empty={t('Separate models on a bone, such as a hat.')}>
  {#snippet actions()}
    <button class="icon" title={t('Add a prop')} aria-label={t('Add a prop')} onclick={add}><Icon name="plus" /></button>
  {/snippet}

  {#snippet side(_name, prop)}<span class="dim side">{boneName(prop.bone)}</span>{/snippet}

  {#snippet body(name, prop)}
    <Row label={t('Bone')} path={['props', name, 'bone']}>
      <BonePicker label={t('Bone that carries {name}', { name })} value={prop.bone} onpick={(bone) => edit(name, (p) => void (p.bone = bone))} />
    </Row>
    {#each [['position', 'Move', 0.005], ['rotation', 'Rotate', 1]] as const as [key, label, step] (key)}
      <Row label={t(label)} path={['props', name, key]}>
        {#each ['X', 'Y', 'Z'] as axis, i (axis)}
          <NumberField
            label={`${t(label)} ${axis}`}
            value={prop[key][i]!}
            {step}
            unit={key === 'rotation' ? '°' : ''}
            onchange={(value) => edit(name, (p) => void (p[key][i] = value), key)}
          />
        {/each}
      </Row>
    {/each}
    <Row label={t('Scale')} path={['props', name, 'scale']}>
      <NumberField label={t('Scale')} value={prop.scale} step={0.01} onchange={(scale) => edit(name, (p) => void (p.scale = Math.max(scale, 0.001)), 'scale')} />
    </Row>
    <Row label={t('File')} path={['props', name, 'model']}>
      <span class="cut file">{prop.model}</span>
      <button class="last" onclick={() => replace(name)}>{t('Replace')}</button>
    </Row>
    <div class="more"><button onclick={() => makeToggle(name)}><Icon name="plus" />{t('Make a toggle')}</button></div>
  {/snippet}
</Entries>

<style>
  .side {
    padding-right: 6px;
  }

  .file {
    flex: 1;
  }

  .more {
    padding: 2px 4px 0;
  }

  .more button {
    gap: 1px;
    padding-left: 4px;
    color: var(--dim);
  }
</style>
