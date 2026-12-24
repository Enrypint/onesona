<script lang="ts" generics="K extends Kind">
  // A named list of the avatar, such as its toggles: select, rename, reorder, delete.
  import type { Snippet } from 'svelte';
  import { reordered, unusedName, type Entry, type Kind } from '../document';
  import { studio } from '../studio.svelte';
  import Icon from './Icon.svelte';
  import Section from './Section.svelte';
  import { t } from '../words.svelte';

  interface Props {
    kind: K;
    title: string;
    /** Shown while the list is empty. */
    empty: string;
    actions: Snippet;
    side: Snippet<[string, Entry<K>]>;
    body: Snippet<[string, Entry<K>]>;
  }
  let { kind, title, empty, actions, side, body }: Props = $props();

  const entries = $derived(Object.entries(studio.manifest![kind]) as [string, Entry<K>][]);
  const names = $derived(entries.map(([name]) => name));
  /** Entries that the chosen game leaves out. */
  const removed = $derived(Object.keys(studio.doc!.manifest[kind]).filter((name) => !names.includes(name)));
  const selected = $derived(studio.selected?.kind === kind ? studio.selected.name : undefined);
  let renaming = $state('');
  let dragged = $state('');

  function toggle(name: string) {
    if (selected === name) studio.deselect();
    else studio.select(kind, name);
  }

  /** A name is what a game's changes refer to, so all games share it. */
  const startRenaming = (name: string) => (renaming = studio.game ? '' : name);

  function rename(from: string, wanted: string) {
    if (renaming !== from) return;
    renaming = '';
    const to = unusedName(wanted.trim(), studio.manifest![kind]);
    // Objects sort keys that are numbers, which would lose the order of the list.
    if (!wanted.trim() || wanted.trim() === from || /^\d+$/.test(to)) return;
    studio.edit((manifest) => {
      const renamed = Object.entries(manifest[kind]).map(([name, entry]) => [name === from ? to : name, entry]);
      manifest[kind] = Object.fromEntries(renamed);
      if (kind === 'props') for (const look of looks(manifest)) for (const list of [look.show, look.hide]) replace(list, from, to);
    });
    studio.select(kind, to);
  }

  const looks = (manifest: NonNullable<typeof studio.manifest>) => [...Object.values(manifest.toggles), ...Object.values(manifest.reactions)];
  const replace = (list: string[], from: string, to: string) => list.forEach((name, i) => name === from && (list[i] = to));

  function move(name: string, to: number) {
    const others = names.filter((other) => other !== name);
    if (to < 0 || to > others.length || names[to] === name) return;
    others.splice(to, 0, name);
    studio.edit((manifest) => void (manifest[kind] = reordered<never>(manifest[kind] as never, others) as never), `move ${name}`);
  }

  const remove = (name: string) => studio.edit((manifest) => void delete manifest[kind][name]);

  function onkeydown(event: KeyboardEvent, name: string) {
    const step = { ArrowUp: -1, ArrowDown: 1 }[event.key];
    if (step && event.altKey) move(name, names.indexOf(name) + step);
    else if (event.key === 'F2') startRenaming(name);
    else if (event.key === 'Delete') remove(name);
    else return;
    event.preventDefault();
  }

  const reveal = (body: HTMLElement) => body.scrollIntoView({ block: 'nearest' });
  const edited = (input: HTMLInputElement) => (input.focus(), input.select());
</script>

<Section {title} count={entries.length} {actions}>
  {#each entries as [name, entry], i (name)}
    <div class={{ selected: name === selected }} data-at={JSON.stringify([kind, name])}>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <header
        class={{ changed: studio.overrides([kind, name]), dragged: dragged === name }}
        ondragover={(event) => dragged in studio.manifest![kind] && (event.preventDefault(), move(dragged, i))}
      >
        <span
          class="grip"
          title={t('Drag to reorder, or press Alt and an arrow key')}
          draggable={!studio.game}
          ondragstart={(event) => ((dragged = name), (event.dataTransfer!.effectAllowed = 'move'))}
          ondragend={() => (dragged = '')}><Icon name="grip" /></span
        >
        {#if renaming === name}
          <input
            aria-label={t('New name')}
            value={name}
            {@attach edited}
            onblur={(event) => rename(name, event.currentTarget.value)}
            onkeydown={(event) => {
              event.stopPropagation();
              if (event.key === 'Enter') rename(name, event.currentTarget.value);
              if (event.key === 'Escape') renaming = '';
            }}
          />
        {:else}
          <button
            class="name"
            aria-expanded={name === selected}
            title={studio.game ? undefined : t('Double-click to rename')}
            onclick={() => toggle(name)}
            ondblclick={() => startRenaming(name)}
            onkeydown={(event) => onkeydown(event, name)}><span class="cut">{name}</span></button
          >
        {/if}
        {@render side(name, entry)}
        {#if studio.overrides([kind, name])}
          <button class="icon" title={t('Use the common values again')} aria-label={t('Reset {name}', { name })} onclick={() => studio.reset([kind, name])}>
            <Icon name="reset" />
          </button>
        {/if}
        <button class="icon" title={t('Delete')} aria-label={t('Delete {name}', { name })} onclick={() => remove(name)}><Icon name="remove" /></button>
      </header>
      {#if name === selected}<div class="body" {@attach reveal}>{@render body(name, entry)}</div>{/if}
    </div>
  {:else}
    {#if !removed.length}<p class="dim">{empty}</p>{/if}
  {/each}
  {#each removed as name (name)}
    <header class="changed">
      <s class="cut">{name}</s>
      <button class="icon" title={t('Bring it back for this game')} aria-label={t('Bring back {name}', { name })} onclick={() => studio.reset([kind, name])}>
        <Icon name="reset" />
      </button>
    </header>
  {/each}
</Section>

<style>
  header {
    position: relative;
    display: flex;
    align-items: center;
    height: var(--row);
    padding-right: 2px;

    &:hover {
      background: var(--hover);
    }
    &.dragged {
      opacity: 0.4;
    }
    &.changed .name {
      font-weight: 650;
    }
  }

  .selected header {
    background: var(--accent);
    color: var(--on-accent);

    :global(button:hover:not(:disabled)) {
      background: #0002;
    }
    :global(:is(.dim, .icon)) {
      color: inherit;
    }
  }

  .grip {
    margin-left: 6px;
    color: var(--faint);
  }

  .selected .grip {
    color: inherit;
  }

  .name {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0 4px;
  }

  .name:hover {
    background: none !important;
  }

  input {
    flex: 1;
    margin-left: -2px;
    color: var(--text);
  }

  s {
    flex: 1;
    padding-left: 26px;
    color: var(--dim);
  }

  .body {
    padding: 4px 0 8px;
    background: light-dark(#ececec, #1e1e1e);
  }

  p {
    padding: 0 var(--pad) 2px 22px;
  }
</style>
