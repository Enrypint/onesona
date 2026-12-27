<script lang="ts">
  // Choose an avatar on the left, see it in the middle, change what it wears on the right. The chosen one is worn in all games.
  import { t } from '../words.svelte';
  import { onMount } from 'svelte';
  import { opening } from '../opening.svelte';
  import Icon from '../ui/Icon.svelte';
  import Section from '../ui/Section.svelte';
  import Slider from '../ui/Slider.svelte';
  import Switch from '../ui/Switch.svelte';
  import Viewport from '../ui/Viewport.svelte';
  import { groupName } from '../document';
  import Picker from '../ui/Picker.svelte';
  import { icon, type Entry } from './computer';
  import { library, OWN_BODY } from './library.svelte';
  import Picture from './Picture.svelte';
  import { explain } from './telling';

  let deleting = $state(false);

  const { list, entry } = $derived(library);
  const body = $derived(entry && library.body(entry));
  const on = $derived(entry ? library.toggles(entry) : {});
  /** Toggles of which only one is on are one choice. */
  const groups = $derived.by(() => {
    const byGroup = new Map<string, string[]>();
    for (const [name, { group }] of Object.entries(entry?.toggles ?? {})) if (group) byGroup.set(group, [...(byGroup.get(group) ?? []), name]);
    return [...byGroup];
  });
  const alone = $derived(Object.entries(entry?.toggles ?? {}).flatMap(([name, { group }]) => (group ? [] : name)));
  const isChanged = $derived(!!body && JSON.stringify(body) !== JSON.stringify(OWN_BODY));

  onMount(() => {
    library.look();
    return opening.listen(async (paths) => void ((await opening.open(paths, true)) && library.add()));
  });
</script>

{#snippet choice(entry: Entry, group: string, names: string[])}
  <li class="row choice">
    <span class="cut">{groupName(group)}</span>
    <Picker
      label={groupName(group)}
      value={names.find((name) => on[name]) ?? ''}
      options={[{ value: '', label: t('None') }, ...names.map((value) => ({ value }))]}
      onpick={(name) => library.toggle(entry, name || names.find((name) => on[name]) || names[0]!, !!name)}
    />
  </li>
{/snippet}

<div class="page">
  <aside aria-label={t('Avatars')}>
    <ul>
      {#each list ?? [] as one (one.file)}
        <li>
          <button class={{ selected: one.file === library.shown }} aria-current={one.file === library.shown} onclick={() => ((deleting = false), library.choose(one))}>
            <Picture load={one.error ? undefined : () => icon(one.file)} name={one.name} size={34} />
            <span class="texts">
              <span class="cut">{one.name}</span>
              <span class="cut dim">{one.error ? t('Cannot be read') : one.authors.join(', ')}</span>
            </span>
          </button>
        </li>
      {/each}
      <li>
        <button class={{ bare: true, selected: !library.shown }} onclick={() => library.choose()}>{t('No avatar')}</button>
      </li>
    </ul>
    <div class="add">
      <button onclick={async () => (await opening.pick(true)) && library.add()}><Icon name="plus" />{t('Add an avatar')}</button>
      <p class="dim">{t('.sona, .vrm, .glb, .fbx, .blend, .unitypackage, .zip, .7z or .rar. You can also drop a file or a folder here.')}</p>
    </div>
  </aside>

  {#if entry && !entry.error}
    <Viewport turns />
  {:else}
    <p class="empty">{entry ? entry.error : t('Games show their own characters.')}</p>
  {/if}

  <aside>
    {#if library.trouble}<p class="bad" role="alert">{explain(library.trouble)}</p>{/if}
    {#if entry}
      <header>
        <h1 class="cut">{entry.name}</h1>
        {#if !entry.error}<button class="action" onclick={() => library.edit(entry)}>{t('Edit')}</button>{/if}
      </header>
      {#if !entry.error}
        <Section title={t('Toggles')}>
          {#snippet actions()}
            <button class="icon" title={t('Add a toggle')} aria-label={t('Add a toggle')} onclick={() => library.edit(entry, 'toggles')}><Icon name="plus" /></button>
          {/snippet}
          <ul>
            {#each alone as name (name)}
              <li><label class="row"><span class="cut">{name}</span><Switch on={on[name]!} onchange={(on) => library.toggle(entry, name, on)} /></label></li>
            {/each}
            {#each groups as [group, names] (group)}
              {@render choice(entry, group, names)}
            {/each}
            {#if !alone.length && !groups.length}<li class="hint dim">{t('Clothes, props and faces that you switch in the game.')}</li>{/if}
          </ul>
        </Section>
        {#if body}
          <Section title={t('Body')}>
            {#snippet actions()}
              {#if isChanged}<button onclick={() => library.reshape(entry, OWN_BODY)}>{t('Reset')}</button>{/if}
            {/snippet}
            {#each [['size', 'Size', 0.5, 2], ['head', 'Head', 0.5, 2], ['swing', 'Physics', 0, 1]] as const as [key, name, min, max] (key)}
              <div class="row">
                <span>{t(name)}</span>
                <Slider
                  label={t(name)}
                  value={body[key]}
                  {min}
                  {max}
                  oninput={(value) => library.tune({ ...body, [key]: value })}
                  onchange={(value) => library.reshape(entry, { [key]: value })}
                />
              </div>
            {/each}
          </Section>
        {/if}
        <Section title={t('Playing with others')}>
          <label class="row"><span>{t('Show to other players')}</span><Switch on={!library.isPrivate(entry)} onchange={(on) => library.keepPrivate(entry, !on)} /></label>
          {#if library.isPrivate(entry)}<p class="hint dim">{t('Other players see the game’s own character. This avatar is not sent to anybody.')}</p>{/if}
        </Section>
      {/if}
      <footer>
        {#if deleting}
          <button class="action" onclick={() => ((deleting = false), library.delete(entry))}>{t('Move to the recycle bin')}</button>
          <button onclick={() => (deleting = false)}>{t('Cancel')}</button>
        {:else}
          <button class="dim" onclick={() => (deleting = true)}>{t('Delete the avatar')}</button>
        {/if}
      </footer>
    {/if}
  </aside>
</div>

{#if opening.under !== undefined}<div class="drop">{t('Drop to add')}</div>{/if}

<style>
  .row.choice {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 150px;
  }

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
    &.selected {
      background: var(--accent);
      color: var(--on-accent);

      .dim {
        color: inherit;
      }
    }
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

  .empty {
    display: grid;
    place-items: center;
    padding: 40px;
    background: var(--stage);
    text-align: center;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 14px var(--pad) 14px;
  }

  h1 {
    font-size: var(--display);
    font-weight: 600;
    line-height: 26px;
    letter-spacing: -0.01em;
  }

  .action {
    flex: none;
    height: 26px;
    padding: 0 14px;
    background: var(--field);
    box-shadow: inset 0 0 0 1px var(--faint);
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    height: 28px;
    padding: 0 var(--pad) 0 22px;

    > :global(div) {
      width: 156px;
    }
  }

  label.row:hover {
    background: var(--hover);
  }

  .hint {
    padding: 0 var(--pad) 4px 22px;
  }

  footer {
    display: flex;
    gap: 4px;
    margin-top: auto;
    padding: 12px var(--pad) 12px 14px;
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
