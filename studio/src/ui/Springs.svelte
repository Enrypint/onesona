<script lang="ts">
  import type { Along, Limit, Spring } from '../engine';
  import { mirrored } from '../bones';
  import { blank } from '../document';
  import { studio } from '../studio.svelte';
  import AlongField from './AlongField.svelte';
  import BonePicker from './BonePicker.svelte';
  import Entries from './Entries.svelte';
  import Icon from './Icon.svelte';
  import NumberField from './NumberField.svelte';
  import Picker from './Picker.svelte';
  import Row from './Row.svelte';
  import Switch from './Switch.svelte';
  import { t, type Words } from '../words.svelte';

  type Number = 'stiffness' | 'drag' | 'gravity' | 'radius' | 'hold' | 'falloff';
  const USUAL: [key: Number, label: Words, range: [number, number], step: number][] = [
    ['stiffness', 'Stiffness', [0, 1], 0.01],
    ['drag', 'Drag', [0, 1], 0.01],
    ['gravity', 'Gravity', [-1, 1], 0.01],
    ['radius', 'Thickness', [0, 0.2], 0.001],
  ];
  const RARE: typeof USUAL = [
    ['hold', 'Keeps direction', [0, 1], 0.01],
    ['falloff', 'No gravity at rest', [0, 1], 0.01],
  ];
  /** What both sides of the body share. */
  const SHARED = ['stiffness', 'drag', 'gravity', 'radius', 'hold', 'falloff', 'calm', 'follow'] as const;

  const LIMITS = $derived({ '': t('None'), cone: t('To all sides'), hinge: t('Back and forth'), window: t('Up and sideways') });
  const FORKS = $derived({ first: t('Follows the first branch'), still: t('Stays still'), middle: t('Follows the middle') });

  const own = $derived(studio.physics.springs.filter((chain) => chain.name === null).map((chain) => ({ chain, root: studio.rootOf(chain) })));
  /** Pairs that the author wants to change one by one. */
  let apart = $state.raw<string[]>([]);
  let more = $state(false);

  const springs = $derived(studio.manifest!.springs);
  const twinOf = (name: string) => Object.keys(springs).find((other) => other !== name && springs[other]!.bone === mirrored(springs[name]!.bone));
  const shared = (spring: Spring) => JSON.stringify([SHARED.map((key) => spring[key]), spring.limit && [spring.limit.shape, spring.limit.angle, spring.limit.side]]);
  const isPair = (name: string, twin?: string) => !!twin && !apart.includes(name) && shared(springs[name]!) === shared(springs[twin]!);

  const editOne = (name: string, change: (spring: Spring) => void, gesture?: string) =>
    studio.edit((manifest) => change(manifest.springs[name]!), gesture && `${name} ${gesture}`);

  /** Changes a chain, and the same one on the other side of the body if they are alike. */
  function edit(name: string, change: (spring: Spring) => void, gesture?: string) {
    const twin = twinOf(name);
    const both = isPair(name, twin) ? [name, twin!] : [name];
    studio.edit((manifest) => both.forEach((name) => change(manifest.springs[name]!)), gesture && `${name} ${gesture}`);
  }

  function pair(name: string, twin: string, together: boolean) {
    apart = together ? apart.filter((other) => other !== name && other !== twin) : [...apart, name, twin];
    if (!together) return;
    studio.edit(({ springs }) => {
      const [from, to] = [springs[name]!, springs[twin]!];
      for (const key of SHARED) Object.assign(to, { [key]: structuredClone(from[key]) });
      to.limit = from.limit && { ...structuredClone(from.limit), rotation: to.limit?.rotation ?? mirrorTurn(from.limit) };
    });
  }
  const minus = (angle: Along): Along => (Array.isArray(angle) ? angle.map((one) => -one || 0) : -angle || 0);
  const mirrorTurn = ({ rotation: [x, y, z] }: Limit): Limit['rotation'] => [x, minus(y), minus(z)];

  function setShape(spring: Spring, shape: string) {
    const usual: Limit = { shape: 'cone', angle: 45, side: 45, rotation: [0, 0, 0] };
    spring.limit = shape ? { ...(spring.limit ?? usual), shape: shape as Limit['shape'] } : null;
  }

  const add = (bone: string) => studio.add('springs', bone, { bone });
  const point = (name?: string) => studio.point(name === undefined ? undefined : 'chain', name && springs[name]!.bone);
  const options = (names: string[], used: string[]) => names.filter((name) => !used.includes(name)).map((value) => ({ value }));
</script>

{#snippet ownList()}
  <ul>
    {#each own as { chain, root } (chain.joints[0]!.bone)}
      <li data-chain={root} onpointerenter={() => studio.point('chain', root)} onpointerleave={() => studio.point()}>
        <span class="cut">{root}</span>
        <button title={t('Change the physics that the model came with')} onclick={() => studio.adopt(chain)}>{t('Set up')}</button>
      </li>
    {/each}
  </ul>
{/snippet}

{#snippet along(name: string, spring: Spring, rows: typeof USUAL)}
  {#each rows as [key, label, range, step] (key)}
    <Row label={t(label)} path={['springs', name, key]}>
      <AlongField label={t(label)} value={spring[key]} {range} {step} onchange={(value) => edit(name, (s) => void (s[key] = value), key)} />
    </Row>
  {/each}
{/snippet}

<!-- The author says how much a chain swings, and the engine wants to know how little it notices. -->
{#snippet swing(name: string, spring: Spring, key: 'calm' | 'follow', label: Words)}
  <Row label={t(label)} path={['springs', name, key]}>
    <NumberField label={t(label)} value={1 - spring[key]} range={[0, 1]} onchange={(value) => edit(name, (s) => void (s[key] = Number((1 - value).toFixed(3))), key)} />
  </Row>
{/snippet}

{#snippet angle(name: string, key: 'angle' | 'side', label: Words, value: Along)}
  <Row label={t(label)} path={['springs', name, 'limit', key]}>
    <AlongField label={t(label)} {value} range={[0, key === 'side' ? 90 : 180]} step={1} unit="°" onchange={(value) => edit(name, (s) => void (s.limit![key] = value), key)} />
  </Row>
{/snippet}

{#snippet named(label: Words, names: string[], remove: (name: string) => void)}
  {#each names as other (other)}
    <Row label={t(label)}>
      <span class="cut name">{other}</span>
      <button class="icon" title={t('Remove')} aria-label={t('Remove {label}', { label: other })} onclick={() => remove(other)}><Icon name="remove" /></button>
    </Row>
  {/each}
{/snippet}

<Entries
  kind="springs"
  title={t('Physics')}
  empty={t('Ears, tails and hair that swing. Choose the first bone of a chain.')}
  more={own.length ? ownList : undefined}
  onpoint={point}
>
  {#snippet actions()}
    <BonePicker label={t('Add a chain')} caption="" loose onpick={add} />
  {/snippet}

  {#snippet side()}{/snippet}

  {#snippet body(name, spring)}
    <div class="chain">
      <Row label={t('First bone')} path={['springs', name, 'bone']}>
        <BonePicker label={t('First bone of the chain')} loose value={spring.bone} onpick={(bone) => editOne(name, (s) => void (s.bone = bone))} />
      </Row>
      {#each [twinOf(name) ?? []].flat() as twin (twin)}
        <Row label={t('Both sides')}>
          <Switch label={t('Change {name} as well', { name: twin })} on={isPair(name, twin)} onchange={(on) => pair(name, twin, on)} />
          <span class="cut dim name">{twin}</span>
        </Row>
      {/each}
      {@render along(name, spring, USUAL)}
      {@render swing(name, spring, 'calm', 'Swings from walking')}
      <Row label={t('Limit')} path={['springs', name, 'limit', 'shape']}>
        <Picker
          label={t('Limit')}
          value={spring.limit?.shape ?? ''}
          options={Object.entries(LIMITS).map(([value, label]) => ({ value, label }))}
          onpick={(shape) => edit(name, (s) => setShape(s, shape))}
        />
      </Row>
      {#if spring.limit}
        {@render angle(name, 'angle', 'Angle', spring.limit.angle)}
        {#if spring.limit.shape === 'window'}{@render angle(name, 'side', 'Angle sideways', spring.limit.side)}{/if}
      {/if}
      {@render named('Collider', spring.colliders, (other) => editOne(name, (s) => void (s.colliders = s.colliders.filter((name) => name !== other))))}

      <button class="fold" aria-expanded={more} onclick={() => (more = !more)}><Icon name="caret" />{t('More')}</button>
      {#if more}
        {@render swing(name, spring, 'follow', 'Swings from turns')}
        {@render along(name, spring, RARE)}
        {#if spring.limit}
          {#each ['X', 'Y', 'Z'] as axis, i (axis)}
            <Row label={`${t('Limit turned')} ${axis}`} path={['springs', name, 'limit', 'rotation', String(i)]}>
              <AlongField
                label={`${t('Limit turned')} ${axis}`}
                value={spring.limit.rotation[i]!}
                range={[-180, 180]}
                step={1}
                unit="°"
                onchange={(value) => editOne(name, (s) => void (s.limit!.rotation[i] = value), `rotation ${axis}`)}
              />
            </Row>
          {/each}
        {/if}
        <Row label={t('Where it forks')} path={['springs', name, 'fork']}>
          <Picker
            label={t('Where it forks')}
            value={spring.fork}
            options={Object.entries(FORKS).map(([value, label]) => ({ value, label }))}
            onpick={(fork) => editOne(name, (s) => void (s.fork = fork as Spring['fork']))}
          />
        </Row>
        <Row label={t('Last bone')} path={['springs', name, 'end']}>
          <Switch
            label={t('The last bone swings')}
            on={!spring.end || spring.end.some((axis) => axis !== 0)}
            onchange={(on) => editOne(name, (s) => void (s.end = on ? blank('springs').end : [0, 0, 0]))}
          />
          <span class="dim name">{t('swings')}</span>
        </Row>
        {@render named('Stays out', spring.skip, (other) => editOne(name, (s) => void (s.skip = s.skip.filter((name) => name !== other))))}
      {/if}
      <div class="add">
        {#if Object.keys(studio.manifest!.colliders).length}
          <Picker
            label={t('Add a collider')}
            caption={t('Collider')}
            options={options(Object.keys(studio.manifest!.colliders), spring.colliders)}
            onpick={(other) => editOne(name, (s) => void s.colliders.push(other))}
            onpoint={(other) => studio.point(other ? 'collider' : undefined, other)}
          />
        {/if}
        <BonePicker label={t('Leave a bone out')} caption={t('Leave a bone out')} loose onpick={(bone) => editOne(name, (s) => void s.skip.push(bone))} />
      </div>
    </div>
  {/snippet}
</Entries>

<style>
  .chain {
    --label: 118px;
  }

  li {
    display: flex;
    align-items: center;
    height: var(--row);
    padding: 0 2px 0 26px;
  }

  li:hover {
    background: var(--hover);
  }

  li .cut {
    flex: 1;
  }

  li button {
    color: var(--dim);
  }

  .name {
    flex: 1;
    padding-left: 4px;
  }

  .fold {
    width: 100%;
    gap: 0;
    padding-left: 2px;
    color: var(--dim);
  }

  .fold[aria-expanded='true'] :global(svg) {
    transform: rotate(90deg);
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
