<script lang="ts">
  import { onMount } from 'svelte';
  import { POSE_NAMES } from '../poses';
  import { Stage } from '../stage';
  import { studio, type Gizmo, type View } from '../studio.svelte';
  import Choice from './Choice.svelte';
  import Icon from './Icon.svelte';
  import Start from './Start.svelte';

  const VIEWS: Record<View, string> = { full: 'Full', eyes: 'First person', arms: 'Arms only' };
  const GIZMOS: [mode: Gizmo, title: string][] = [
    ['translate', 'Move (G)'],
    ['rotate', 'Rotate (R)'],
    ['scale', 'Scale (S)'],
  ];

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
    document.documentElement.style.colorScheme = studio.theme || 'light dark';
    stage?.paint();
  });
  $effect(() => stage?.setView(studio.view));
  $effect(() => stage?.setGizmo(studio.gizmo));
  $effect(() => void (studio.model, stage?.carry(prop)));
  $effect(() => void (studio.model, stage?.setHighlight(studio.highlight)));

  export function frame() {
    stage?.frame();
  }
</script>

<section aria-label="Preview">
  <canvas bind:this={canvas}></canvas>
  {#if unsupported}
    <p class="note">This browser cannot draw 3D here. Turn on hardware acceleration in its settings and reload the page.</p>
  {:else if studio.reading}
    <p class="note" role="status">Reading {studio.reading}</p>
  {:else if !studio.doc}
    <Start />
  {/if}
  {#if studio.failure}
    <p class="note failure" role="alert">
      <Icon name="problem" />{studio.failure}
      <button class="icon" aria-label="Close" onclick={() => (studio.failure = '')}><Icon name="remove" /></button>
    </p>
  {/if}
  {#if studio.doc}
    <div class="bar top">
      <Choice label="View" value={studio.view} options={VIEWS} onchange={(view) => (studio.view = view)} />
      <span class="tools">
        {#if prop}
          {#each GIZMOS as [mode, title] (mode)}
            <button class="icon" {title} aria-label={title} aria-pressed={studio.gizmo === mode} onclick={() => (studio.gizmo = mode)}>
              <Icon name={mode} />
            </button>
          {/each}
        {/if}
        <button class="icon" title="Show the whole avatar (F)" aria-label="Show the whole avatar" onclick={frame}><Icon name="frame" /></button>
      </span>
    </div>
    <div class="bar bottom">
      <Choice label="Pose" value={studio.pose} options={POSE_NAMES} onchange={(pose) => (studio.pose = pose)} />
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
