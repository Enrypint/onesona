<script lang="ts">
  // Deadlock's heroes, and beside them the avatar as it will look in the place of the chosen ones.
  import { untrack } from 'svelte';
  import { t } from '../words.svelte';
  import { studio } from '../studio.svelte';
  import Icon from '../ui/Icon.svelte';
  import Switch from '../ui/Switch.svelte';
  import Viewport from '../ui/Viewport.svelte';
  import Build from './Build.svelte';
  import { building } from './building.svelte';
  import { heroRest, icon, type Game, type Worn } from './computer';
  import { library } from './library.svelte';
  import Picture from './Picture.svelte';
  import { explain, megabytes } from './telling';

  let { game, ondress }: { game: Game; ondress: () => void } = $props();

  const work = $derived(building(game.id));
  const { cast, chosen } = $derived(work);
  const hasPictures = $derived(!!cast?.hasPictures);
  /** The preview shows the first of several. */
  const first = $derived(chosen[0]);
  let filter = $state('');
  let fitting = $state(false);
  const wanted = $derived(filter.trim().toLowerCase());
  const shown = $derived(work.characters.filter(({ name, english }) => `${name} ${english}`.toLowerCase().includes(wanted)));
  /** The small one of the missing programs, which takes pictures and bones out of the game. */
  const viewer = $derived(hasPictures ? undefined : cast?.programs[0]);
  const isEverybody = $derived(shown.length > 0 && shown.every(({ id }) => chosen.includes(id)));
  const names = (ids: string[]) => ids.map((id) => work.called(id)).join(', ');

  /** Who is chosen when the page opens comes into view. */
  const reveal = (id: string) => (card: HTMLElement) => {
    if (untrack(() => work.chosen.includes(id))) card.scrollIntoView({ block: 'nearest' });
  };

  /** What happens to a hero now, or who it is. */
  function now(id: string): string {
    if (work.queue[0]?.character === id) return t('Building');
    if (work.isQueued(id)) return t('In the queue');
    if (id in work.failures) return t('Did not work');
    if (cast?.waiting.includes(id)) return t('Close the game');
    return id in (cast?.worn ?? {}) ? (cast!.worn[id]?.name ?? t('Avatar')) : '';
  }

  function pick(event: MouseEvent, id: string) {
    if (event.ctrlKey || event.shiftKey) work.include(id);
    else work.choose(id);
  }

  $effect(() => void library.look(true).then(() => work.settle()));

  // One after the other: the first takes all pictures out of the game.
  $effect(() => {
    if (hasPictures) work.characters.reduce((before, { id }) => before.then(() => work.face(id)), Promise.resolve());
  });

  $effect(() => {
    const { entry } = work;
    if (entry) untrack(() => work.preview(entry));
  });

  // The avatar takes the hero's proportions. Without them it shows its own.
  $effect(() => {
    if (!first || !hasPictures) return studio.stand();
    let left = false;
    fitting = true;
    heroRest(first)
      .then((rest) => left || studio.stand({ rest, name: first }), () => left || studio.stand())
      .finally(() => left || (fitting = false));
    return () => (left = true);
  });
  $effect(() => () => studio.stand());
</script>

{#snippet avatar({ file, name, stamp }: Worn)}
  <span class="avatar">{#key stamp}<Picture load={() => icon(file)} {name} size={30} />{/key}</span>
{/snippet}

<section>
  <div class="heroes">
    <div class="bar">
      <input placeholder={t('Search')} aria-label={t('Search')} bind:value={filter} />
      <button onclick={() => (work.chosen = isEverybody ? [] : shown.map(({ id }) => id))}>{isEverybody ? t('Choose nobody') : t('Choose all')}</button>
      {#if Object.keys(cast?.worn ?? {}).length}
        <label><span>{t('Avatars in the game')}</span><Switch on={!game.isOff} disabled={game.isRunning} onchange={(on) => work.show(on)} /></label>
      {/if}
    </div>
    {#if viewer}
      <p>
        <button class="action" disabled={!!work.arriving} onclick={() => work.equip(true)}>{t('Load the pictures, {size}', { size: megabytes(viewer.size) })}</button>
      </p>
    {/if}
    {#if work.outdated.length}
      <p class="news">
        <span>{t('Changed since they were built: {names}', { names: names(work.outdated) })}</span>
        <button class="action" onclick={() => work.renew()}>{t('Build again')}</button>
      </p>
    {/if}
    <ul class={{ plain: !!viewer }}>
      {#each shown as { id, name, english } (id)}
        <li>
          <button aria-pressed={chosen.includes(id)} title={english || undefined} onclick={(event) => pick(event, id)} {@attach reveal(id)}>
            {#if !viewer}
              <span class="face">
                {#if work.faces[id]}<img src={work.faces[id]} alt="" />{/if}
                {#if cast?.worn[id]}{@render avatar(cast.worn[id])}{/if}
              </span>
            {/if}
            <span class="cut">{name}</span>
            <span class="cut now">{now(id)}</span>
          </button>
          <input class={{ several: chosen.length > 1 }} type="checkbox" aria-label={t('Choose {name}, too', { name })} checked={chosen.includes(id)} onchange={() => work.include(id)} />
        </li>
      {:else}
        <li class="dim nobody">
          {#if cast}{t('Nothing found')}{:else if work.trouble}<button class="action" onclick={() => work.look()}>{t('Try again')}</button>{:else}{t('One moment')}{/if}
        </li>
      {/each}
    </ul>
    {#if cast?.strays.length}
      <div class="strays">
        <h2>{t('Files of Onesona among other mods')}</h2>
        {#each cast.strays as { file, character, size } (file)}
          <div class="stray">
            <span class="cut" title={file}>{file}</span>
            <span class="dim">{[character && work.called(character), megabytes(size)].filter(Boolean).join(', ')}</span>
            <button disabled={game.isRunning} onclick={() => work.deleteStray(file)}>{t('Delete')}</button>
          </div>
        {/each}
      </div>
    {/if}
  </div>
  <div class="result">
    {#if work.entry}
      <div class="view">
        <Viewport plain />
        {#if fitting}<p class="fitting" role="status">{t('Fitting the avatar')}</p>{/if}
      </div>
      <h2 class="cut" title={names(chosen)}>{chosen.length ? names(chosen) : t('Choose a hero')}</h2>
      <Build {game} />
    {:else if library.list}
      <button class="action" onclick={ondress}>{t('Choose an avatar')}</button>
      {#if work.trouble}<p class="bad">{explain(work.trouble)}</p>{/if}
    {/if}
  </div>
</section>

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: 24px;
    height: max(420px, 100dvh - 210px);
    margin-bottom: 20px;
  }

  .heroes,
  .result {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .heroes {
    gap: 10px;
  }

  .bar {
    display: flex;
    flex: none;
    align-items: center;
    gap: 8px;

    input:first-child {
      width: 200px;
      height: 26px;
    }
    label {
      display: flex;
      align-items: center;
      gap: 8px;
      margin-left: auto;
    }
  }

  .news {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  ul {
    display: grid;
    flex: 1;
    grid-template-columns: repeat(auto-fill, minmax(96px, 1fr));
    gap: 8px;
    align-content: start;
    min-height: 0;
    overflow-y: auto;
  }

  li {
    position: relative;

    > button {
      display: block;
      width: 100%;
      height: auto;
      padding: 0 0 4px;
      overflow: hidden;
      text-align: left;

      &[aria-pressed='true'] {
        background: var(--accent);
        color: var(--on-accent);
      }
    }
    > input {
      position: absolute;
      top: 6px;
      left: 6px;
      width: 16px;
      height: 16px;
      margin: 0;
      accent-color: var(--on-accent);
      opacity: 0;

      &.several,
      &:focus-visible {
        opacity: 1;
      }
    }
    &:hover > input {
      opacity: 1;
    }
  }

  .plain li > button {
    padding: 5px 6px 5px 28px;
  }

  .nobody {
    grid-column: 1 / -1;
  }

  .face {
    position: relative;
    display: block;
    aspect-ratio: 280 / 380;
    margin-bottom: 4px;
    background: var(--fill);
  }

  .avatar {
    position: absolute;
    right: 4px;
    bottom: 4px;
    outline: 2px solid var(--panel);
    border-radius: 2px;
  }

  img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  li .cut {
    display: block;
    padding: 0 6px;
  }

  .plain .cut {
    padding: 0;
  }

  .now {
    min-height: 16px;
    opacity: 0.75;
  }

  h2 {
    font-size: var(--title);
    font-weight: 600;
  }

  .strays {
    flex: none;
    max-height: 130px;
    overflow-y: auto;
  }

  .stray {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 12px;
    height: 26px;
  }

  .view {
    position: relative;
    display: grid;
    flex: 1 0 170px;
    margin-bottom: 10px;
  }

  .fitting {
    position: absolute;
    left: 8px;
    bottom: 8px;
    padding: 5px 9px;
    background: var(--panel);
  }

  .result h2 {
    margin-bottom: 6px;
  }
</style>
