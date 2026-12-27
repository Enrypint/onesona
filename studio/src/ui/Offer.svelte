<script lang="ts">
  // Packages on the left, and on the right a picture of every model in the chosen one. Names of files alone tell too little.
  import { onDestroy } from 'svelte';
  import type { Trouble } from '../desktop/computer';
  import { explain, megabytes } from '../desktop/telling';
  import { modelPicture, modelsIn, type Bundle, type Model } from '../opening.svelte';
  import { t } from '../words.svelte';
  import Icon from './Icon.svelte';

  /** Pictures that are drawn at the same time. */
  const PAINTERS = 3;
  const KINDS = { package: 'Unity package', project: 'Unity project', model: 'Model', blender: 'Blender file' } as const;

  let { bundles, models, onpick }: { bundles: Bundle[]; models: Model[]; onpick: (bundle: string, model: string) => void } = $props();

  // The dialog opens with one offer and closes with it.
  // svelte-ignore state_referenced_locally
  let chosen = $state.raw(bundles.find((bundle) => bundle.isLikely));
  let shown = $state.raw<Model[]>();
  let pictures = $state<Record<string, string>>({});
  let failure = $state('');
  let withOld = $state(false);
  /** Models that look like one before them. */
  let alike = $state.raw<Model[]>([]);
  let withAlike = $state(false);
  let run = 0;

  const old = $derived(bundles.filter((bundle) => bundle.isOld));
  const cards = $derived(shown?.filter((model) => withAlike || !alike.includes(model)) ?? []);
  const list = $derived([...bundles.filter((bundle) => !bundle.isOld), ...(withOld ? old : [])]);

  /** Shows the models of a bundle and then paints them one after the other. */
  async function show(bundle?: Bundle) {
    const own = ++run;
    const path = bundle?.path ?? '';
    [chosen, shown, failure, alike, withAlike] = [bundle, undefined, '', [], false];
    clear();
    try {
      const found = bundle ? await modelsIn(path) : models;
      if (own !== run) return;
      shown = found;
    } catch (trouble) {
      if (own === run) failure = explain(trouble as Trouble);
      return;
    }
    const all = shown;
    const sketches = new Map<Model, Uint8ClampedArray>();
    const waiting = [...all];
    const paint = async () => {
      for (let model = waiting.shift(); model && own === run; model = waiting.shift()) {
        const bytes = await modelPicture(path, model.path).catch(() => undefined);
        if (!bytes) continue;
        const picture = new Blob([bytes]);
        sketches.set(model, await sketch(picture));
        if (own !== run) return;
        pictures[model.path] = URL.createObjectURL(picture);
        // Authors keep variants that nobody can tell apart from a picture. The first of them speaks for all.
        const known = all.filter((one) => sketches.has(one));
        alike = known.filter((one, i) => known.slice(0, i).some((other) => isAlike(sketches.get(one)!, sketches.get(other)!)));
      }
    };
    for (let i = 0; i < PAINTERS; i++) paint();
  }

  /** The picture in a few pixels. */
  async function sketch(picture: Blob) {
    const canvas = new OffscreenCanvas(30, 40).getContext('2d')!;
    const image = await createImageBitmap(picture, { resizeWidth: 30, resizeHeight: 40, resizeQuality: 'medium' });
    canvas.drawImage(image, 0, 0);
    return canvas.getImageData(0, 0, 30, 40).data;
  }

  /** Whether two sketches differ by less than one step of 255 on average. */
  const isAlike = (a: Uint8ClampedArray, b: Uint8ClampedArray) => a.reduce((sum, value, i) => sum + Math.abs(value - b[i]!), 0) < a.length;

  function clear() {
    Object.values(pictures).forEach(URL.revokeObjectURL);
    pictures = {};
  }

  // svelte-ignore state_referenced_locally
  show(chosen);
  onDestroy(() => (run++, clear()));
</script>

<div class={['offer', { alone: !bundles.length }]}>
  {#if bundles.length}
    <ul class="bundles">
      {#each list as bundle (bundle.path)}
        <li>
          <button class={{ selected: bundle === chosen }} aria-current={bundle === chosen} onclick={() => show(bundle)}>
            <span class="cut">{bundle.name}</span>
            <span class="cut dim">{t(KINDS[bundle.kind])}{bundle.bytes ? `, ${megabytes(bundle.bytes)}` : ''}</span>
          </button>
        </li>
      {/each}
      {#if old.length}
        <li>
          <button class={['more', { open: withOld }]} aria-expanded={withOld} onclick={() => (withOld = !withOld)}>
            <Icon name="caret" />{t('Older versions, {count}', { count: old.length })}
          </button>
        </li>
      {/if}
    </ul>
  {/if}

  <div class="models" aria-busy={!shown && !failure}>
    {#if failure}
      <p class="dim">{failure}</p>
    {:else if !shown}
      <p class="dim">{t('Reading {name}', { name: chosen?.name ?? '' })}</p>
    {:else}
      <ul>
        {#each cards as model (model.path)}
          <li>
            <button title={model.name} onclick={() => onpick(chosen?.path ?? '', model.path)}>
              <span class="picture">{#if pictures[model.path]}<img src={pictures[model.path]} alt="" />{/if}</span>
              <span class="name">{model.short}</span>
              {#if chosen?.kind === 'blender'}<span class="dim">{t('Blender opens it, which takes longer')}</span>
              {:else if model.isLight}<span class="dim">{t('A simpler one for Quest')}</span>{/if}
            </button>
          </li>
        {/each}
      </ul>
      {#if alike.length}
        <button class={['more', { open: withAlike }]} aria-expanded={withAlike} onclick={() => (withAlike = !withAlike)}>
          <Icon name="caret" />{t('Similar ones, {count}', { count: alike.length })}
        </button>
      {/if}
    {/if}
  </div>
</div>

<style>
  .offer {
    display: grid;
    flex: 1;
    grid-template-columns: 232px minmax(0, 1fr);
    gap: 16px;
    min-height: 0;

    &.alone {
      grid-template-columns: minmax(0, 1fr);
    }
  }

  .bundles {
    overflow-y: auto;

    button {
      display: grid;
      justify-content: stretch;
      gap: 0;
      width: 100%;
      height: 42px;
      align-content: center;
      text-align: left;
    }

    .selected {
      background: var(--accent);
      color: var(--on-accent);

      .dim {
        color: inherit;
      }
    }

  }

  .offer .more {
    display: flex;
    justify-content: flex-start;
    gap: 4px;
    height: 30px;
    padding-left: 2px;
    color: var(--dim);

    &.open :global(svg) {
      rotate: 90deg;
    }
  }

  .models {
    overflow-y: auto;

    ul {
      display: grid;
      grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
      gap: 8px;
    }

    li button {
      display: grid;
      gap: 0;
      align-content: start;
      width: 100%;
      height: 100%;
      padding: 0 0 8px;
      white-space: normal;
      text-align: left;
      overflow-wrap: anywhere;
    }
  }

  .picture {
    aspect-ratio: 3 / 4;
    margin-bottom: 6px;
    border-radius: 2px;
    background: var(--stage);
    overflow: hidden;
  }

  img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
  }

  .name,
  .models .dim {
    padding: 0 6px;
  }
</style>
