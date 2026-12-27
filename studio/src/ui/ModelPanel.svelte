<script lang="ts">
  // What is in the model. Pointing at a row marks it in the viewport.
  import { boneName } from '../bones';
  import { blank, type Change } from '../document';
  import { humanBones, type Look, type Material } from '../engine';
  import { opening } from '../opening.svelte';
  import { studio, type Highlight } from '../studio.svelte';
  import BonePicker from './BonePicker.svelte';
  import Icon from './Icon.svelte';
  import MaterialEditor from './MaterialEditor.svelte';
  import Row from './Row.svelte';
  import Section from './Section.svelte';
  import { language, t } from '../words.svelte';

  const SHADING = $derived({ lit: t('Lit'), toon: t('Toon'), unlit: t('Unlit'), metal: t('Metal') });
  const model = $derived(studio.model!);
  let filter = $state('');
  const matches = (name: string) => name.toLowerCase().includes(filter.toLowerCase());

  /** Objects with several materials arrive as several parts with one name. */
  const parts = $derived.by(() => {
    const byName = new Map<string, { triangles: number; optional: boolean }>();
    for (const { name, triangles, optional } of model.parts) {
      byName.set(name, { triangles: (byName.get(name)?.triangles ?? 0) + triangles, optional });
    }
    return [...byName].filter(([name]) => matches(name)).map(([name, part]) => {
      const isAway = !studio.isShown(name, part.optional);
      return { name, isAway, triangles: part.triangles, owner: owners.get(name) };
    });
  });
  /** The look that decides whether a part is there. */
  const owners = $derived.by(() => {
    const { toggles, reactions } = studio.manifest!;
    const shown = (looks: Record<string, Look>) => Object.entries(looks).flatMap(([name, look]) => look.show.map((part) => [part, name] as const));
    return new Map([...shown(reactions), ...shown(toggles)]);
  });
  /** Settings for what the model does not have, as after another one took its place. */
  const lost = (kind: Change, known: string[]) => Object.keys(studio.manifest![kind]).filter((name) => !known.includes(name));
  const materials = $derived(model.materials.filter(({ name }, i, all) => matches(name) && all.findIndex((other) => other.name === name) === i));
  /** The material whose settings are open. */
  let painted = $state('');
  const shapes = $derived(model.shapes.filter(matches));
  /** Every human bone and the model's bone for it. Those that an avatar should have but this one lacks come first. */
  const bones = $derived.by(() => {
    const problems = new Map(studio.problems.filter(({ at }) => at[0] === 'model' && at[1] === 'bones').map(({ at, message }) => [at[2], message]));
    return humanBones()
      .map((human) => ({ human, name: model.bones.find((bone) => bone.human === human)?.name, problem: problems.get(human) }))
      .filter(({ human, name }) => matches(boneName(human)) || matches(name ?? ''))
      .sort((a, b) => Number(!!b.problem) - Number(!!a.problem));
  });
  const triangles = $derived(model.parts.reduce((sum, part) => sum + part.triangles, 0));

  const traits = ({ shading, blend, cutoff, doubleSided }: Omit<Material, 'name'>) =>
    [SHADING[shading], blend && t('blend'), cutoff && t('cutout'), doubleSided && t('2-sided')].filter(Boolean).join(', ');

  async function replace() {
    if (await opening.pick()) studio.replaceModel(await opening.model());
  }
</script>

{#snippet row(kind: Highlight['kind'], name: string)}
  <li onpointerenter={() => studio.point(kind, name)} onpointerleave={() => studio.point()}>
    <span class="cut" title={name}>{name || t('No name')}</span>
  </li>
{/snippet}

{#snippet strangers(kind: Change, known: string[])}
  {#each lost(kind, known) as name (name)}
    <li data-at={JSON.stringify([kind, name])}>
      <s class="cut dim">{name}</s>
      <span class="note"></span>
      <button class="icon" title={t('Remove')} aria-label={t('Remove {label}', { label: name })} onclick={() => studio.adjust(kind, name, blank(kind))}><Icon name="remove" /></button>
    </li>
  {/each}
{/snippet}

<aside aria-label={t('Model')}>
  <Row label={t('Model')} path={['model']}>
    <span class="cut file" title={studio.manifest!.model}>{studio.manifest!.model.replace(/.*\//, '')}</span>
    <button class="last" title={t('Replace the model and keep the setup')} onclick={replace}>{t('Replace')}</button>
  </Row>
  <dl>
    {#each [['triangles', triangles], ['bones', model.bones.length], ['textures', model.images.length]] as const as [what, count] (what)}
      <div data-at={JSON.stringify(['model', what])}><dt class="dim">{t(what)}</dt><dd>{count.toLocaleString(language.now)}</dd></div>
    {/each}
  </dl>
  <div class="filter"><input type="search" placeholder={t('Filter')} aria-label={t('Filter the lists')} bind:value={filter} /></div>

  <Section title={t('Parts')} count={parts.length}>
    <ul>
      {#each parts as { name, isAway, triangles, owner } (name)}
        <li data-at={JSON.stringify(['parts', name])} class={{ changed: studio.overrides(['parts', name]) }} onpointerenter={() => studio.point('part', name)} onpointerleave={() => studio.point()}>
          <span class={['cut', { dim: isAway }]} title={name}>{name || t('No name')}</span>
          <span class="dim note">{triangles.toLocaleString(language.now)}</span>
          <button
            class="icon"
            title={owner ? t('Switch “{name}”', { name: owner }) : isAway ? t('Show') : t('Hide')}
            aria-label={`${isAway ? t('Show') : t('Hide')} ${name}`}
            onclick={() => studio.setShown(name, isAway)}
          >
            <Icon name={isAway ? 'hidden' : 'eye'} />
          </button>
        </li>
      {/each}
      {@render strangers('parts', model.parts.map((part) => part.name))}
    </ul>
  </Section>
  <Section title={t('Materials')} count={materials.length}>
    <ul>
      {#each materials as { name, ...material } (name)}
        <li
          data-at={JSON.stringify(['materials', name])}
          class={{ selected: painted === name, changed: name in studio.manifest!.materials }}
          onpointerenter={() => painted !== name && studio.point('material', name)}
          onpointerleave={() => studio.point()}
        >
          <button class="open" aria-expanded={painted === name} onclick={() => (studio.point(), (painted = painted === name ? '' : name))}>
            <span class="swatch" style:background={studio.avatar.swatch({ name, ...material })}></span>
            <span class="cut" title={name}>{name || t('No name')}</span>
            <span class="dim note">{traits(material)}</span>
          </button>
        </li>
        {#if painted === name}<li class="settings"><MaterialEditor material={{ name, ...material }} onopen={(name) => (painted = name)} /></li>{/if}
      {/each}
      {@render strangers('materials', model.materials.map((material) => material.name))}
    </ul>
  </Section>
  <Section title={t('Shapes')} count={shapes.length}>
    <ul>
      {#each shapes as shape (shape)}{@render row('shape', shape)}{:else}<li class="dim">{t('The model has no shapes.')}</li>{/each}
    </ul>
  </Section>
  <Section title={t('Bones')} count={bones.filter(({ name }) => name).length} open={!!bones[0]?.problem}>
    <ul>
      {#each bones as { human, name, problem } (human)}
        <li
          class={{ missing: problem }}
          data-at={JSON.stringify(['model', 'bones', human])}
          title={problem}
          onpointerenter={() => studio.point('bone', human)}
          onpointerleave={() => studio.point()}
        >
          <BonePicker raw label={boneName(human)} value={name ?? ''} onpick={(bone) => studio.nameBone(human, bone)}>
            {#if problem}<Icon name="problem" />{/if}
            <span class={["cut", { dim: !name && !problem }]}>{boneName(human)}</span>
            <span class="dim note">{name === human ? '' : (name ?? t('none'))}</span>
          </BonePicker>
        </li>
      {/each}
    </ul>
  </Section>
</aside>

<style>
  aside {
    overflow-y: auto;
    scrollbar-gutter: stable;

    > :global(:first-child) {
      margin-top: 6px;
    }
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
    padding-left: 0;
  }

  li:has(> .icon) {
    padding-right: 2px;
  }

  .open {
    flex: 1;
    min-width: 0;
    height: 100%;
    margin: 0 calc(-1 * var(--pad)) 0 -22px;
    padding: 0 var(--pad) 0 22px;
    text-align: left;
  }

  .open:hover {
    background: none !important;
  }

  .changed .cut {
    font-weight: 650;
  }

  .selected,
  .selected:hover {
    background: var(--accent);
    color: var(--on-accent);

    .dim {
      color: inherit;
    }
  }

  .settings,
  .settings:hover {
    display: block;
    height: auto;
    padding: 0;
    background: none;
  }
</style>
