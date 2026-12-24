<script lang="ts">
  // What is in the model. Pointing at a row marks it in the viewport.
  import { boneName } from '../bones';
  import { humanBones, type Material } from '../engine';
  import { pick } from '../files';
  import { studio, type Highlight } from '../studio.svelte';
  import Icon from './Icon.svelte';
  import Row from './Row.svelte';
  import Section from './Section.svelte';
  import { language, t } from '../words.svelte';

  const SHADING = $derived({ lit: t('Lit'), toon: t('Toon'), unlit: t('Unlit') });
  const model = $derived(studio.model!);
  let filter = $state('');
  const matches = (name: string) => name.toLowerCase().includes(filter.toLowerCase());

  /** Objects with several materials arrive as several parts with one name. */
  const parts = $derived.by(() => {
    const byName = new Map<string, { triangles: number; optional: boolean }>();
    for (const { name, triangles, optional } of model.parts) {
      byName.set(name, { triangles: (byName.get(name)?.triangles ?? 0) + triangles, optional });
    }
    return [...byName].filter(([name]) => matches(name));
  });
  /** Optional parts that a toggle shows right now. */
  const worn = $derived(Object.entries(studio.manifest!.toggles).flatMap(([name, toggle]) => (studio.worn[name] ? toggle.show : [])));
  const materials = $derived(model.materials.filter(({ name }) => matches(name)));
  const shapes = $derived(model.shapes.filter(matches));
  const bones = $derived(
    humanBones()
      .flatMap((human) => model.bones.find((bone) => bone.human === human) ?? [])
      .filter((bone) => matches(boneName(bone.human!)) || matches(bone.name)),
  );
  const missing = $derived(studio.problems.filter(({ at }) => at[0] === 'model' && at[1] === 'bones' && at[2] && matches(boneName(at[2]))));
  const triangles = $derived(model.parts.reduce((sum, part) => sum + part.triangles, 0));

  const traits = ({ shading, blend, cutoff, doubleSided }: Material) =>
    [SHADING[shading], blend && t('blend'), cutoff && t('cutout'), doubleSided && t('2-sided')].filter(Boolean).join(', ');

  async function replace() {
    const [file] = await pick('.vrm,.glb');
    if (file) studio.replaceModel(file.name, await file.bytes());
  }
</script>

{#snippet row(kind: Highlight['kind'], name: string, note: string, swatch = '', dim = false)}
  <li onpointerenter={() => studio.point(kind, name)} onpointerleave={() => studio.point()}>
    {#if swatch}<span class="swatch" style:background={swatch}></span>{/if}
    <span class={["cut", { dim }]} title={name}>{kind === 'bone' ? boneName(name) : name || t('No name')}</span>
    <span class="dim note">{note}</span>
  </li>
{/snippet}

<aside aria-label={t('Model')}>
  <Row label={t('Model')} path={['model']}>
    <span class="cut file" title={studio.manifest!.model}>{studio.manifest!.model.replace(/.*\//, '')}</span>
    <button class="last" title={t('Swap in another export and keep the rest')} onclick={replace}>{t('Replace')}</button>
  </Row>
  <dl>
    {#each [['triangles', triangles], ['bones', model.bones.length], ['textures', model.images.length]] as const as [what, count] (what)}
      <div data-at={JSON.stringify(['model', what])}><dt class="dim">{t(what)}</dt><dd>{count.toLocaleString(language.now)}</dd></div>
    {/each}
  </dl>
  <div class="filter"><input type="search" placeholder={t('Filter')} aria-label={t('Filter the lists')} bind:value={filter} /></div>

  <Section title={t('Parts')} count={parts.length}>
    <ul>
      {#each parts as [name, { triangles, optional }] (name)}
        {@render row('part', name, triangles.toLocaleString(language.now), '', optional && !worn.includes(name))}
      {/each}
    </ul>
  </Section>
  <Section title={t('Materials')} count={materials.length}>
    <ul>
      {#each materials as material, i (i)}
        {@render row('material', material.name, traits(material), studio.avatar.swatch(material))}
      {/each}
    </ul>
  </Section>
  <Section title={t('Shapes')} count={shapes.length}>
    <ul>
      {#each shapes as shape (shape)}{@render row('shape', shape, '')}{:else}<li class="dim">{t('This model has no blend shapes.')}</li>{/each}
    </ul>
  </Section>
  <Section title={t('Human bones')} count={bones.length} open={missing.length > 0}>
    <ul>
      {#each missing as problem (problem.at[2])}
        <li class="missing" data-at={JSON.stringify(problem.at)} title={problem.message} tabindex="-1">
          <Icon name="problem" /><span class="cut">{boneName(problem.at[2]!)}</span><span class="note">{t('missing')}</span>
        </li>
      {/each}
      {#each bones as bone (bone.human)}{@render row('bone', bone.human!, bone.name === bone.human ? '' : bone.name)}{/each}
    </ul>
  </Section>
</aside>

<style>
  aside {
    overflow-y: auto;
    scrollbar-gutter: stable;
    padding-top: 6px;
  }

  .file {
    flex: 1;
  }

  dl {
    display: grid;
    grid-template-columns: repeat(3, auto);
    justify-content: space-between;
    margin: 4px var(--pad) 8px;
  }

  dl div {
    display: flex;
    flex-direction: column-reverse;
  }

  dt {
    font-size: var(--small);
    line-height: 13px;
  }

  dd {
    margin: 0;
    font-size: var(--title);
  }

  .filter {
    padding: 0 var(--pad) 8px;
  }

  li {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 21px;
    padding: 0 var(--pad) 0 22px;
  }

  li:hover {
    background: var(--hover);
  }

  .note {
    flex: 0 1 auto;
    margin-left: auto;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .swatch {
    flex: none;
    width: 10px;
    height: 10px;
    box-shadow: 0 0 0 1px light-dark(#0003, #fff3);
  }

  .missing {
    padding-left: 2px;
    gap: 4px;
  }
</style>
