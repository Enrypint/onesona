<script lang="ts">
  import { onMount, type Component } from 'svelte';
  import { deleteSelected, drop, openFile, saveAvatar, trySelected, type DropTarget } from '../commands';
  import { POSE_NAMES, type PoseName } from '../poses';
  import { studio, type View } from '../studio.svelte';
  import ModelPanel from './ModelPanel.svelte';
  import SettingsPanel from './SettingsPanel.svelte';
  import StatusBar from './StatusBar.svelte';
  import TopBar from './TopBar.svelte';
  import Viewport from './Viewport.svelte';
  import { t, type Words } from '../words.svelte';

  const DROPS: [target: DropTarget, title: Words][] = [
    ['avatar', 'Open as another avatar'],
    ['model', 'Replace the model'],
    ['prop', 'Add as a prop'],
  ];
  const POSES = Object.keys(POSE_NAMES) as PoseName[];
  const VIEWS: View[] = ['full', 'eyes', 'arms'];

  /** `start` is what the viewport shows before an avatar is open. */
  let { start }: { start?: Component } = $props();

  let viewport: Viewport;
  let dragging = $state(false);

  onMount(() => {
    if (studio.host) return;
    studio.theme = localStorage.getItem('theme') ?? '';
    studio.resume();
  });

  const withControl: Record<string, () => void> = {
    o: openFile,
    s: saveAvatar,
    z: () => studio.undo(),
    y: () => studio.redo(),
    'shift+z': () => studio.redo(),
  };
  const alone: Record<string, () => void> = {
    ' ': trySelected,
    delete: deleteSelected,
    escape: () => studio.deselect(),
    v: () => (studio.view = VIEWS[(VIEWS.indexOf(studio.view) + 1) % VIEWS.length]!),
    f: () => viewport.frame(),
    g: () => (studio.gizmo = 'translate'),
    r: () => (studio.gizmo = 'rotate'),
    s: () => (studio.gizmo = 'scale'),
    ...Object.fromEntries(POSES.map((pose, i) => [String(i + 1), () => (studio.pose = pose)])),
  };

  function onkeydown(event: KeyboardEvent) {
    const typing = event.target instanceof HTMLInputElement;
    const control = event.ctrlKey || event.metaKey;
    // On keyboards without Latin letters the place of the key counts.
    const name = event.key.length === 1 && event.key > '~' ? event.code.replace('Key', '') : event.key;
    const key = (event.shiftKey ? 'shift+' : '') + name.toLowerCase();
    const act = control ? withControl[key] : typing || event.altKey ? undefined : alone[key];
    // Space presses the button that has the focus, unless it only selects an entry.
    const button = event.target instanceof HTMLButtonElement && !event.target.classList.contains('name');
    if (!act || event.defaultPrevented || (key === ' ' && button)) return;
    if (control && typing) (event.target as HTMLElement).blur();
    event.preventDefault();
    act();
  }

  function ondragover(event: DragEvent) {
    if (!event.dataTransfer?.types.includes('Files')) return;
    event.preventDefault();
    dragging = true;
  }

  function ondrop(event: DragEvent) {
    if (!event.dataTransfer?.types.includes('Files')) return;
    event.preventDefault();
    dragging = false;
    const zone = (event.target as HTMLElement).closest<HTMLElement>('[data-drop]');
    drop(event.dataTransfer, (zone?.dataset.drop as DropTarget) ?? 'avatar');
  }
</script>

<svelte:window
  {onkeydown}
  onpointerdowncapture={() => studio.settle()}
  onfocusout={() => studio.settle()}
  {ondragover}
  {ondrop}
  ondragleave={(event) => !event.relatedTarget && (dragging = false)}
/>

<div class={["app", { empty: !studio.model }]}>
  <TopBar />
  {#if studio.model}<ModelPanel />{/if}
  <Viewport bind:this={viewport} {start} />
  {#if studio.model}
    <SettingsPanel />
    <StatusBar />
  {/if}
</div>

{#if dragging}
  <div class="drops">
    {#each studio.doc ? DROPS : DROPS.slice(0, 1) as [target, title] (target)}
      <div data-drop={target}>{studio.doc ? t(title) : t('Drop to open')}</div>
    {/each}
  </div>
{/if}

<style>
  .app {
    display: grid;
    grid-template: 'top top top' auto 'model view settings' minmax(0, 1fr) 'status status status' auto / 244px minmax(0, 1fr) 320px;
    height: 100dvh;

    > :global(header) {
      grid-area: top;
    }
    > :global(aside:first-of-type) {
      grid-area: model;
      border-right: 1px solid var(--line);
    }
    > :global(section) {
      grid-area: view;
    }
    > :global(aside:last-of-type) {
      grid-area: settings;
      border-left: 1px solid var(--line);
    }
    > :global(footer) {
      grid-area: status;
    }
  }

  .empty {
    grid-template: 'top' auto 'view' minmax(0, 1fr) / minmax(0, 1fr);
  }

  @media (max-width: 1000px) {
    .app:not(.empty) {
      grid-template:
        'top top' auto
        'view view' minmax(0, 5fr)
        'model settings' minmax(0, 6fr)
        'status status' auto / minmax(0, 2fr) minmax(0, 3fr);

      > :global(aside) {
        border-top: 1px solid var(--line);
      }
    }
  }

  .drops {
    position: fixed;
    z-index: 2;
    inset: 37px 0 0;
    display: flex;
    gap: 1px;
    background: var(--line);

    div {
      flex: 1;
      display: flex;
      align-items: end;
      padding: 24px;
      background: var(--panel);
      font-size: var(--display);
      font-weight: 600;
      line-height: 26px;
    }

    div:hover {
      background: var(--accent);
      color: var(--on-accent);
    }
  }
</style>
