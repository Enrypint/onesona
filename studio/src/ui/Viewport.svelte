<script lang="ts">
  import { onMount, type Component } from 'svelte';
  import { POSE_NAMES, type PoseName } from '../poses';
  import { Stage } from '../stage';
  import { studio, type Gizmo, type View } from '../studio.svelte';
  import Choice from './Choice.svelte';
  import Icon from './Icon.svelte';
  import { t, type Words } from '../words.svelte';

  const VIEWS = $derived<Record<View, string>>({ full: t('Full'), eyes: t('First person'), arms: t('Arms only') });
  const GIZMOS: [mode: Gizmo, title: Words][] = [
    ['translate', 'Move (G)'],
    ['rotate', 'Rotate (R)'],
    ['scale', 'Scale (S)'],
  ];

  /** `turns` walks the camera around the avatar until somebody touches it. `start` is shown while no avatar is open. */
  let { turns = false, start: Start }: { turns?: boolean; start?: Component } = $props();

  const poses = $derived(Object.fromEntries(Object.entries(POSE_NAMES).map(([pose, name]) => [pose, t(name)])) as Record<PoseName, string>);

  let canvas: HTMLCanvasElement;
  let stage = $state.raw<Stage>();
  let unsupported = $state(false);
  const prop = $derived(studio.selected?.kind === 'props' ? studio.manifest?.props[studio.selected.name] : undefined);

  onMount(() => {
    try {
      stage = new Stage(canvas, studio);
    } catch {
      unsupported = true;
      return;
    }
    stage.onplace = (place) => {
      const { name } = studio.selected!;
      studio.edit((manifest) => void Object.assign(manifest.props[name]!, place), `place ${name}`);
    };
    const system = matchMedia('(prefers-color-scheme: dark)');
    const paint = () => stage!.paint();
    system.addEventListener('change', paint);
    return () => {
      system.removeEventListener('change', paint);
      stage!.dispose();
    };
  });

  $effect(() => {
    if (!studio.host && !studio.browsing) document.documentElement.style.colorScheme = studio.theme || 'light dark';
    stage?.paint();
  });
  $effect(() => stage?.setView(studio.view));
  $effect(() => stage?.setGizmo(studio.gizmo));
  $effect(() => stage?.setTurning(turns));
  $effect(() => void (studio.model, stage?.carry(prop)));
  $effect(() => void (studio.model, stage?.setHighlight(studio.highlight)));

  export function frame() {
    stage?.frame();
  }
</script>

<section aria-label={t('Preview')}>
  <canvas bind:this={canvas}></canvas>
  {#if unsupported}
    <p class="note">{t('This browser cannot draw 3D here. Turn on hardware acceleration in its settings and reload the page.')}</p>
  {:else if studio.reading}
    <p class="note" role="status">{t('Reading {name}', { name: studio.reading })}</p>
  {:else if !studio.doc && Start}
    <Start />
  {/if}
  {#if studio.failure}
    <p class="note failure" role="alert">
      <Icon name="problem" />{studio.failure}
      <button class="icon" aria-label={t('Close')} onclick={() => (studio.failure = '')}><Icon name="remove" /></button>
    </p>
  {/if}
  {#if studio.doc}
    <div class="bar top">
      <Choice label={t('View')} value={studio.view} options={VIEWS} onchange={(view) => (studio.view = view)} />
      <span class="tools">
        {#if prop}
          {#each GIZMOS as [mode, title] (mode)}
            <button class="icon" title={t(title)} aria-label={t(title)} aria-pressed={studio.gizmo === mode} onclick={() => (studio.gizmo = mode)}>
              <Icon name={mode} />
            </button>
          {/each}
        {/if}
        <button class="icon" title={t('Show the whole avatar (F)')} aria-label={t('Show the whole avatar')} onclick={frame}><Icon name="frame" /></button>
      </span>
    </div>
    <div class="bar bottom">
      <Choice label={t('Pose')} value={studio.pose} options={poses} onchange={(pose) => (studio.pose = pose)} />
    </div>
  {/if}
</section>

<style>
  section {
    position: relative;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    background: var(--stage);
  }

  /* The stage reads its colours from here. */
  canvas {
    position: absolute;
    background-color: var(--stage);
    color: var(--stage-line);
    accent-color: var(--accent);
    touch-action: none;
    outline: none;
  }

  .bar {
    position: absolute;
    left: 8px;
    right: 8px;
    display: flex;
    justify-content: space-between;
    pointer-events: none;
  }

  .bar > :global(*) {
    padding: 2px;
    border-radius: 2px;
    background: var(--panel);
    pointer-events: auto;
  }

  .top {
    top: 8px;
  }

  .bottom {
    bottom: 8px;
  }

  .tools {
    display: flex;
    gap: 1px;
  }

  .note {
    position: absolute;
    left: 24px;
    bottom: 48px;
    max-width: 420px;
    padding: 6px 10px;
    background: var(--panel);
    user-select: text;
  }

  .failure {
    z-index: 1;
    top: 42px;
    left: 8px;
    bottom: auto;
    display: flex;
    gap: 8px;
    color: var(--bad);
  }

  .failure button {
    margin: -3px -6px;
    color: var(--text);
  }
</style>
