<script lang="ts">
  // What a toggle or a reaction changes: parts, materials and shapes.
  import type { Snippet } from 'svelte';
  import { groupName } from '../document';
  import type { Look } from '../engine';
  import { studio } from '../studio.svelte';
  import Choice from './Choice.svelte';
  import Icon from './Icon.svelte';
  import NumberField from './NumberField.svelte';
  import Picker, { type Option } from './Picker.svelte';
  import Row from './Row.svelte';
  import TextField from './TextField.svelte';
  import { t } from '../words.svelte';

  interface Props {
    kind: 'toggles' | 'reactions';
    name: string;
    look: Look;
    /** Buttons beside the ones that add parts, materials and shapes. */
    adds?: Snippet;
  }
  let { kind, name, look, adds }: Props = $props();

  const edit = (change: (look: Look) => void, gesture?: string) => studio.edit((manifest) => change(manifest[kind][name]!), gesture);
  const options = (names: string[], used: string[] = []): Option[] =>
    [...new Set(names)].filter((name) => name && !used.includes(name)).map((value) => ({ value }));

  const parts = $derived([...look.show.map((part) => ({ part, act: 'show' as const })), ...look.hide.map((part) => ({ part, act: 'hide' as const }))]);
  const partNames = $derived(studio.model?.parts.map((part) => part.name) ?? []);
  const materialNames = $derived(studio.model?.materials.map((material) => material.name) ?? []);

  function setPart(part: string, act: 'show' | 'hide' | 'leave') {
    edit((look) => {
      look.show = look.show.filter((other) => other !== part);
      look.hide = look.hide.filter((other) => other !== part);
      if (act !== 'leave') look[act].push(part);
    });
  }
</script>

{#snippet removal(label: string, remove: () => void)}
  <button class="icon" title={t('Remove')} aria-label={t('Remove {label}', { label })} onclick={remove}><Icon name="remove" /></button>
{/snippet}

<Row label={t('Group')} path={[kind, name, 'group']}>
  <TextField
    label={t('Group')}
    value={groupName(look.group)}
    placeholder={t('Takes the place of others')}
    onchange={(group) => edit((look) => void (look.group = group.trimStart()), `${name} group`)}
  />
</Row>

{#each parts as { part, act } (part)}
  <Row label={part} path={[kind, name, act, part]}>
    <Choice label={t('What to do with {part}', { part })} value={act} options={{ show: t('Show'), hide: t('Hide') }} onchange={(act) => setPart(part, act)} />
    <span class="gap"></span>
    {@render removal(part, () => setPart(part, 'leave'))}
  </Row>
{/each}

{#each Object.entries(look.materials) as [from, to] (from)}
  <Row label={from} path={[kind, name, 'materials', from]}>
    <Picker
      label={t('Material instead of {from}', { from })}
      value={to}
      options={options(materialNames, [from])}
      onpick={(to) => edit((look) => void (look.materials[from] = to))}
      onpoint={(material) => studio.tryOn(material ? { materials: { [from]: material } } : {})}
    />
    {@render removal(from, () => edit((look) => void delete look.materials[from]))}
  </Row>
{/each}

{#each Object.entries(look.shapes) as [shape, weight] (shape)}
  <Row label={shape} path={[kind, name, 'shapes', shape]}>
    <NumberField
      label={shape}
      value={weight}
      range={[0, 1]}
      onchange={(weight) => edit((look) => void (look.shapes[shape] = weight), `${name} ${shape}`)}
    />
    {@render removal(shape, () => edit((look) => void delete look.shapes[shape]))}
  </Row>
{/each}

{#if !parts.length && !Object.keys(look.materials).length && !Object.keys(look.shapes).length}
  <p class="dim">{t('Choose what changes: a part of the model, a material or a shape.')}</p>
{/if}

<div class="add">
  <Picker
    label={t('Add a part')}
    caption={t('Part')}
    options={options(partNames, [...look.show, ...look.hide])}
    onpick={(part) => setPart(part, 'show')}
    onpoint={(part) => studio.point(part ? 'part' : undefined, part)}
  />
  <Picker
    label={t('Add a material')}
    caption={t('Material')}
    options={options(materialNames, Object.keys(look.materials))}
    onpick={(from) => edit((look) => void (look.materials[from] = materialNames.find((other) => other && other !== from) ?? from))}
    onpoint={(material) => studio.point(material ? 'material' : undefined, material)}
  />
  <Picker
    label={t('Add a shape')}
    caption={t('Shape')}
    options={options(studio.model?.shapes ?? [], Object.keys(look.shapes))}
    onpick={(shape) => edit((look) => void (look.shapes[shape] = 1))}
    onpoint={(shape) => studio.point(shape ? 'shape' : undefined, shape)}
  />
  {@render adds?.()}
</div>

<style>
  p {
    padding: 4px var(--pad) 4px 22px;
  }

  .gap {
    flex: 1;
  }

  .add {
    display: flex;
    padding: 2px 2px 0 4px;
  }

  .add :global(button) {
    gap: 1px;
    padding: 0 7px 0 4px;
    color: var(--dim);
  }
</style>
