<script lang="ts">
  import { GAMES, gameIds, type Game } from '../document';
  import { overrideCount, studio } from '../studio.svelte';
  import Details from './Details.svelte';
  import Picker from './Picker.svelte';
  import Props from './Props.svelte';
  import Reactions from './Reactions.svelte';
  import Springs from './Springs.svelte';
  import Toggles from './Toggles.svelte';

  const changes = (count: number) => (count ? `${count} ${count === 1 ? 'change' : 'changes'}` : '');
  const count = $derived(studio.game ? overrideCount(studio.doc, studio.game) : 0);
  const options = $derived([
    { value: '', label: 'All games' },
    ...gameIds.map((game) => ({ value: game, label: GAMES[game], note: changes(overrideCount(studio.doc, game)) })),
  ]);
</script>

<aside aria-label="Settings">
  <header>
    <span class="dim">Settings for</span>
    <Picker label="Game" value={studio.game} {options} onpick={(game) => studio.choose(game as Game | '')} />
  </header>
  {#if studio.game}
    <p>
      <span>{count ? `${changes(count)} for ${GAMES[studio.game]}` : `Edits now apply to ${GAMES[studio.game]} only`}</span>
      {#if count}<button onclick={() => studio.reset([])}>Reset all</button>{/if}
    </p>
  {/if}
  <Details />
  <Toggles />
  <Reactions />
  <Props />
  <Springs />
</aside>

<style>
  aside {
    overflow-y: auto;
    scrollbar-gutter: stable;
  }

  header {
    display: grid;
    grid-template-columns: 76px 1fr;
    align-items: center;
    padding: 7px var(--pad);
  }

  p {
    display: flex;
    justify-content: space-between;
    align-items: center;
    min-height: 26px;
    padding: 0 2px 0 var(--pad);
    background: var(--text);
    color: var(--panel);
  }

  p button:hover {
    background: light-dark(#fff3, #0002) !important;
  }
</style>
