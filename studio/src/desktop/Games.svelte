<script lang="ts">
  // The games on the left, and everything about the chosen one beside them.
  import { t } from '../words.svelte';
  import { onMount } from 'svelte';
  import { picture, type Game } from './computer';
  import Downloads from './Downloads.svelte';
  import GamePage from './GamePage.svelte';
  import { games } from './installing.svelte';
  import Picture from './Picture.svelte';
  import { status } from './telling';

  /** `ondress` leads to the page with the avatars. */
  let { ondress }: { ondress: () => void } = $props();

  /** Games whose downloads the player is asked about. */
  let asked = $state.raw<Game[]>([]);

  onMount(() => void games.look());

  // A game that runs is asked about again until it is closed.
  $effect(() => {
    if (!games.found.some((game) => game.isRunning)) return;
    const asking = setInterval(() => games.look(), 3000);
    return () => clearInterval(asking);
  });

  const { found, absent, waiting } = $derived(games);
  const shown = $derived([...found, ...absent].find((game) => game.id === games.shown) ?? found[0]);
  const isUpdate = $derived(waiting.every((game) => game.state !== 'without'));

  /** Asks once when something has to be downloaded, and goes ahead when not. */
  function install(list: Game[]) {
    if (games.downloads(list).length) asked = list;
    else start(list);
  }

  /** The page of a game that somebody set up by hand says that its files are replaced, so one press is enough. */
  function start(list: Game[]) {
    games.install(list, list.length === 1 && list[0]!.foreign.length > 0);
  }

  function agree() {
    const list = asked;
    asked = [];
    start(list);
  }

  function show(game: Game) {
    games.shown = game.id;
    asked = [];
  }
</script>

{#snippet row(game: Game)}
  <li>
    <button class={{ selected: game === shown, absent: game.state === 'notFound' }} aria-current={game === shown} onclick={() => show(game)}>
      <Picture load={() => picture(game.id)} name={game.name} size={game.state === 'notFound' ? 22 : 34} />
      <span class="texts">
        <span class="cut">{game.name}</span>
        {#if game.state !== 'notFound'}<span class="cut dim">{games.queue.includes(game.id) ? t('Installing') : status(game)}</span>{/if}
      </span>
    </button>
  </li>
{/snippet}

<div class="page">
  {#if games.list}
    <aside aria-label={t('Games')}>
      {#if waiting.length > 1 && !games.queue.length}
        <div class="all">
          <button class="primary" onclick={() => install(waiting)}>
            {isUpdate ? t('Update all ({count})', { count: waiting.length }) : t('Install in all ({count})', { count: waiting.length })}
          </button>
        </div>
      {/if}
      <ul>{#each found as game (game.id)}{@render row(game)}{/each}</ul>
      {#if absent.length}
        <details open={!found.length || absent.includes(shown!)}>
          <summary>{t('Not found ({count})', { count: absent.length })}</summary>
          <ul>{#each absent as game (game.id)}{@render row(game)}{/each}</ul>
        </details>
      {/if}
    </aside>
    {#if asked.length > 1}
      <main><Downloads games={asked} onagree={agree} oncancel={() => (asked = [])} /></main>
    {:else if shown}
      {#key shown.id}
        <GamePage game={shown} oninstall={() => install([shown])} {ondress}>
          {#if asked.length}<Downloads games={asked} onagree={agree} oncancel={() => (asked = [])} />{/if}
        </GamePage>
      {/key}
    {/if}
  {:else}
    <p class="dim" role="status">{t('Looking for games')}</p>
  {/if}
</div>

<style>
  .page {
    display: grid;
    grid-template-columns: 244px minmax(0, 1fr);
    min-height: 0;

    > p {
      padding: 24px;
    }
  }

  aside {
    min-height: 0;
    overflow-y: auto;
    border-right: 1px solid var(--line);
  }

  .all {
    padding: 12px;
  }

  .primary {
    justify-content: center;
    width: 100%;
    height: 30px;
  }

  li button {
    justify-content: flex-start;
    gap: 10px;
    width: 100%;
    height: 48px;
    padding: 0 12px;
    border-radius: 0;
    text-align: left;

    &.selected {
      background: var(--accent);
      color: var(--on-accent);

      .dim {
        color: inherit;
      }
    }
  }

  li .absent {
    height: 32px;
  }

  .texts {
    display: grid;
    min-width: 0;
  }

  summary {
    padding: 14px 12px 8px;
    color: var(--dim);
  }

  main {
    padding: 24px 28px;
    overflow-y: auto;
  }
</style>
