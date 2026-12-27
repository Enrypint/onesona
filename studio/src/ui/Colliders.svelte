<script lang="ts">
  // Shapes on the body that hair and clothes do not go through.
  import { boneName } from '../bones';
  import type { Collider } from '../engine';
  import { studio } from '../studio.svelte';
  import BonePicker from './BonePicker.svelte';
  import Entries from './Entries.svelte';
  import NumberField from './NumberField.svelte';
  import Picker from './Picker.svelte';
  import Row from './Row.svelte';
  import Switch from './Switch.svelte';
  import { t } from '../words.svelte';

  const SHAPES = $derived({ sphere: t('Sphere'), capsule: t('Capsule'), plane: t('Plane') });

  const edit = (name: string, change: (collider: Collider) => void, gesture?: string) =>
    studio.edit((manifest) => change(manifest.colliders[name]!), gesture && `${name} ${gesture}`);
  const add = (bone: string) => studio.add('colliders', boneName(bone), { bone });
</script>

<Entries
  kind="colliders"
  title={t('Colliders')}
  empty={t('Shapes on the body that hair and clothes do not go through.')}
  onpoint={(name) => studio.point(name === undefined ? undefined : 'collider', name)}
>
  {#snippet actions()}
    <BonePicker label={t('Add a collider')} caption="" onpick={add} />
  {/snippet}

  {#snippet side()}{/snippet}

  {#snippet body(name, collider)}
    <div class="collider">
      <Row label={t('Bone')} path={['colliders', name, 'bone']}>
        <BonePicker label={t('Bone that carries {name}', { name })} value={collider.bone} onpick={(bone) => edit(name, (c) => void (c.bone = bone))} />
      </Row>
      <Row label={t('Form')} path={['colliders', name, 'shape']}>
        <Picker
          label={t('Form')}
          value={collider.shape}
          options={Object.entries(SHAPES).map(([value, label]) => ({ value, label }))}
          onpick={(shape) => edit(name, (c) => void (c.shape = shape as Collider['shape']))}
        />
      </Row>
      {#each [['radius', 'Radius'], ['height', 'Height']] as const as [key, label] (key)}
        {#if collider.shape === 'capsule' || (collider.shape === 'sphere' && key === 'radius')}
          <Row label={t(label)} path={['colliders', name, key]}>
            <NumberField label={t(label)} value={collider[key]} range={[0, 1]} step={0.005} onchange={(value) => edit(name, (c) => void (c[key] = value), key)} />
          </Row>
        {/if}
      {/each}
      {#each [['position', 'Move', 0.005], ['rotation', 'Rotate', 1]] as const as [key, label, step] (key)}
        <Row label={t(label)} path={['colliders', name, key]}>
          {#each ['X', 'Y', 'Z'] as axis, i (axis)}
            <NumberField
              label={`${t(label)} ${axis}`}
              value={collider[key][i]!}
              {step}
              unit={key === 'rotation' ? '°' : ''}
              onchange={(value) => edit(name, (c) => void (c[key][i] = value), key)}
            />
          {/each}
        </Row>
      {/each}
      {#if collider.shape !== 'plane'}
        <Row label={t('Keeps inside')} path={['colliders', name, 'inside']}>
          <Switch label={t('Keeps inside')} on={collider.inside} onchange={(inside) => edit(name, (c) => void (c.inside = inside))} />
        </Row>
      {/if}
    </div>
  {/snippet}
</Entries>

<style>
  .collider {
    --label: 96px;
  }
</style>
