<script lang="ts">
  import { t } from '../words.svelte';
  import { onMount } from 'svelte';
  import type { Game } from './computer';
  import { chosen } from './chosen.svelte';
  import Downloads from './Downloads.svelte';
  import GameRow from './GameRow.svelte';
  import { games } from './installing.svelte';

  /** `onbuild` leads to the page where avatars are built. */
  let { onbuild }: { onbuild: () => void } = $props();

  /** Games whose downloads the player is asked about. */
  let asked = $state.raw<Game[]>([]);
  let opened = $state('');

  onMount(() => void games.look());

  // A game that runs is asked about again until it is closed.
  $effect(() => {
    if (!games.found.some((game) => game.isRunning)) return;
    const asking = setInterval(() => games.look(), 3000);
    return () => clearInterval(asking);
  });

  /** Asks once when something has to be downloaded, and goes ahead when not. */
  function install(list: Game[]) {
    if (games.downloads(list).length) asked = list;
    else start(list);
  }

  /** The row of a game that somebody set up by hand says that its files are replaced, so one press is enough. */
  function start(list: Game[]) {
    games.install(list, list.length === 1 && list[0]!.foreign.length > 0);
  }

  function agree() {
    const list = asked;
    asked = [];
    start(list);
  }

  const { found, having, waiting } = $derived(games);
  const updates = $derived(waiting.every((game) => game.state !== 'without'));
  const summary = $derived.by(() => {
    const [all, some, game] = [found.length, having.length, found[0]?.name ?? ''];
    if (!all) return t('No game that Sona knows was found on this computer.');
    if (all === 1) return some ? t('Sona is in {game}.', { game }) : t('Sona is not in {game} yet.', { game });
    if (!some) return t('Sona is in none of your {all} games yet.', { all });
    return some === all ? t('Sona is in all of your games.') : t('Sona is in {some} of your {all} games.', { some, all });
  });
  const action = $derived.by(() => {
    const [count, game] = [waiting.length, waiting[0]!.name];
    if (count === 1) return updates ? t('Update {game}', { game }) : t('Install in {game}', { game });
    return updates ? t('Update {count} games', { count }) : t('Install in {count} games', { count });
  });
</script>

<svelte:window onfocus={() => games.look()} />

<main>
  <div>
  {#if games.list}
    <header>
      <h1>{summary}</h1>
      {#if waiting.length && !games.queue.length && !asked.length}
        <button class="primary" onclick={() => install(waiting)}>{action}</button>
      {/if}
    </header>
    {#if asked.length > 1}
      <Downloads games={asked} onagree={agree} oncancel={() => (asked = [])} />
    {/if}
    {#if chosen.asksForUpdates === null && !asked.length}
      <p class="ask">
        {t('May Onesona ask GitHub for a newer version when it opens? Nothing is installed by itself.')}
        <button onclick={() => chosen.change({ asksForUpdates: true })}>{t('Yes')}</button>
        <button onclick={() => chosen.change({ asksForUpdates: false })}>{t('No')}</button>
      </p>
    {/if}
    <ul>
      {#each found as game (game.id)}
        <GameRow
          {game}
          open={opened === game.id}
          onopen={() => (opened = opened === game.id ? '' : game.id)}
          oninstall={() => install([game])}
          {onbuild}
        >
          {#if asked.length === 1 && asked[0]!.id === game.id}
            <Downloads games={asked} onagree={agree} oncancel={() => (asked = [])} />
          {/if}
        </GameRow>
      {/each}
    </ul>
    {#if games.absent.length}
      <h2>{t('Not found')}</h2>
      <ul class="absent">
        {#each games.absent as game (game.id)}
          <li>
            <span>{game.name}</span>
            <button onclick={() => games.chooseFolder(game)}>{t('Choose its folder')}</button>
          </li>
          {#if games.troubles[game.id]?.kind === 'wrongFolder'}
            <li class="wrong" role="alert">{t('The game is not in this folder. Choose the one with its program file.')}</li>
          {/if}
        {/each}
      </ul>
    {/if}
  {:else}
    <p class="dim" role="status">{t('Looking for your games')}</p>
  {/if}
  </div>
</main>

<style>
  main {
    overflow-y: auto;
    scrollbar-gutter: stable both-edges;
  }

  main > div {
    max-width: 780px;
    margin: 0 auto;
    padding: 26px 24px 40px;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 24px;
    min-height: 32px;
    margin-bottom: 16px;
  }

  h1 {
    font-size: var(--display);
    font-weight: 600;
    line-height: 26px;
    letter-spacing: -0.01em;
  }

  .primary {
    height: 30px;
    padding: 0 16px;
    font-size: var(--title);
  }

  .ask {
    margin-bottom: 12px;
    color: var(--dim);

    button {
      color: var(--text);
      text-decoration: underline;
      text-underline-offset: 2px;
    }
  }

  ul {
    border-top: 1px solid var(--line);
  }

  h2 {
    margin: 28px 0 6px;
    color: var(--dim);
    font-size: var(--body);
    font-weight: 450;
  }

  .absent li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 32px;
    border-bottom: 1px solid var(--line);
    color: var(--dim);
  }

  .absent .wrong {
    color: var(--bad);
  }
</style>
