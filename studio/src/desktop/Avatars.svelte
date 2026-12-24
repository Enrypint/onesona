<script lang="ts">
  import { t } from '../words.svelte';
  import { onMount } from 'svelte';
  import { dropped, gather, pick as pickFiles } from '../files';
  import { studio } from '../studio.svelte';
  import Icon from '../ui/Icon.svelte';
  import Section from '../ui/Section.svelte';
  import Viewport from '../ui/Viewport.svelte';
  import Builds from './Builds.svelte';
  import { icon } from './computer';
  import { games } from './installing.svelte';
  import { library } from './library.svelte';
  import Picture from './Picture.svelte';
  import { explain } from './telling';

  let dragging = $state(false);
  let deleting = $state(false);

  const { list, entry, worn, settings } = $derived(library);
  const isWorn = $derived(!!entry && worn === entry);

  studio.browsing = true;
  onMount(() => {
    library.look();
    if (!games.list) games.look();
  });

  async function add() {
    const files = await pickFiles('.sona,.vrm,.glb');
    if (files.length) await library.add(gather(files));
  }

  function ondrop(event: DragEvent) {
    event.preventDefault();
    dragging = false;
    if (event.dataTransfer?.files.length) library.add(dropped(event.dataTransfer));
  }
</script>

<svelte:window
  ondragover={(event) => event.dataTransfer?.types.includes('Files') && (event.preventDefault(), (dragging = true))}
  ondragleave={(event) => !event.relatedTarget && (dragging = false)}
  {ondrop}
/>

<div class="page">
  <aside aria-label={t('Your avatars')}>
    <ul>
      <li>
        <button class={{ bare: true, selected: !library.shown }} onclick={() => library.wear('')}>
          <span class="cut">{t("The games' own characters")}</span>
          {#if settings && !settings.avatar}<Icon name="good" />{/if}
        </button>
      </li>
      {#each list ?? [] as one (one.file)}
        <li>
          <button
            class={{ selected: one.file === library.shown }}
            aria-current={one.file === library.shown}
            onclick={() => ((deleting = false), library.show(one))}
          >
            <Picture load={one.hasIcon ? () => icon(one.file) : undefined} name={one.name} size={34} />
            <span class="texts">
              <span class="cut">{one.name}</span>
              <span class="cut dim">{one.error ? t('Cannot be read') : one.authors.join(', ')}</span>
            </span>
            {#if one === worn}<Icon name="good" />{/if}
          </button>
        </li>
      {/each}
    </ul>
    <div class="add">
      <button onclick={add}><Icon name="plus" />{t('Add an avatar')}</button>
      <p class="dim">{t('Or drop a .sona, .vrm or .glb file here.')}</p>
    </div>
  </aside>

  <Viewport turns />

  <aside aria-label={t('What it wears')}>
    {#if library.trouble}<p class="bad" role="alert">{explain(library.trouble)}</p>{/if}
    {#if entry}
      <header>
        <h1 class="cut">{entry.name}</h1>
        {#if entry.error}
          <p>{entry.error}</p>
        {:else if isWorn}
          <p class="worn"><Icon name="good" />{t('You wear this in every game.')}</p>
        {:else}
          <button class="primary" onclick={() => library.wear(entry.id)}>{t('Wear it in every game')}</button>
        {/if}
      </header>
      {#if !entry.error && Object.keys(entry.toggles).length}
        <Section title={t('Clothes and more')}>
          <ul class="toggles">
            {#each Object.entries(library.toggles(entry)) as [name, on] (name)}
              <li>
                <label><span class="cut">{name}</span><input type="checkbox" role="switch" checked={on} onchange={() => library.toggle(entry, name, !on)} /></label>
              </li>
            {/each}
          </ul>
        </Section>
      {/if}
      {#if !entry.error}<Builds {entry} />{/if}
      <Section title={t('This avatar')}>
        {#if deleting}
          <p class="ask">{t('It goes to the recycle bin.')}</p>
          <div class="acts">
            <button class="action" onclick={() => ((deleting = false), library.delete(entry))}>{t('Delete {name}', { name: entry.name })}</button>
            <button onclick={() => (deleting = false)}>{t('Keep it')}</button>
          </div>
        {:else}
          <div class="acts">
            {#if !entry.error}<button class="action" onclick={() => library.edit(entry)}>{t('Edit')}</button>{/if}
            <button onclick={() => (deleting = true)}>{t('Delete')}</button>
          </div>
        {/if}
      </Section>
    {:else if list}
      <p class="ask">{t('There is no avatar yet. Add one on the left.')}</p>
    {/if}
  </aside>
</div>

{#if dragging}<div class="drop">{t('Drop it to add it')}</div>{/if}

<style>
  .page {
    display: grid;
    grid-template-columns: 244px minmax(0, 1fr) 280px;
    min-height: 0;
  }

  aside {
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow-y: auto;
  }

  aside:first-child {
    border-right: 1px solid var(--line);
  }

  aside:last-child {
    border-left: 1px solid var(--line);
  }

  aside:first-child li button {
    justify-content: flex-start;
    gap: 10px;
    width: 100%;
    height: 48px;
    padding: 0 12px;
    border-radius: 0;
    text-align: left;

    &.bare {
      height: 34px;
      color: var(--dim);
    }
    &.selected:not(.bare) {
      background: var(--accent);
      color: var(--on-accent);

      .dim {
        color: inherit;
      }
    }
  }

  li :global(button > svg:last-child) {
    margin-left: auto;
  }

  .texts {
    display: grid;
    min-width: 0;
  }

  .add {
    margin-top: auto;
    padding: 12px;
    border-top: 1px solid var(--line);

    button {
      margin: 0 0 4px -8px;
    }
  }

  header {
    padding: 14px var(--pad) 16px;
  }

  h1 {
    margin-bottom: 10px;
    font-size: var(--display);
    font-weight: 600;
    line-height: 26px;
    letter-spacing: -0.01em;
  }

  .primary {
    justify-content: center;
    width: 100%;
    height: 30px;
    font-size: var(--title);
  }

  .worn {
    display: flex;
    gap: 6px;
  }

  .toggles label {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 28px;
    padding: 0 var(--pad) 0 22px;

    &:hover {
      background: var(--hover);
    }
  }

  [role='switch'] {
    flex: none;
    width: 28px;
    height: 16px;
    margin: 0;
    appearance: none;
    border-radius: 8px;
    background: var(--fill) radial-gradient(circle at 8px 8px, var(--panel) 5.5px, transparent 6px);

    &:checked {
      background: var(--text) radial-gradient(circle at 20px 8px, var(--panel) 5.5px, transparent 6px);
    }
  }

  .acts {
    display: flex;
    gap: 4px;
    padding: 2px var(--pad) 6px 22px;
  }

  .action {
    background: var(--field);
    box-shadow: inset 0 0 0 1px var(--faint);
    padding: 0 14px;
  }

  .ask {
    padding: 0 var(--pad) 8px 22px;
  }

  .bad {
    padding: 12px var(--pad);
    color: var(--bad);
    overflow-wrap: anywhere;
  }

  .drop {
    position: fixed;
    z-index: 2;
    inset: 41px 0 0;
    display: flex;
    align-items: end;
    padding: 28px;
    background: var(--accent);
    color: var(--on-accent);
    font-size: var(--display);
    font-weight: 600;
    pointer-events: none;
  }
</style>
