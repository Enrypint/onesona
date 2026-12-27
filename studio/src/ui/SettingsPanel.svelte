<script lang="ts">
  import { GAMES, gameIds, type Game } from '../document';
  import { overrideCount, studio } from '../studio.svelte';
  import Colliders from './Colliders.svelte';
  import Details from './Details.svelte';
  import Picker from './Picker.svelte';
  import Props from './Props.svelte';
  import Reactions from './Reactions.svelte';
  import Springs from './Springs.svelte';
  import Toggles from './Toggles.svelte';
  import { t } from '../words.svelte';

  const changes = (count: number) => (count ? t('Changes: {count}', { count }) : '');
  const count = $derived(studio.game ? overrideCount(studio.doc, studio.game) : 0);
  const options = $derived([
    { value: '', label: t('All games') },
    ...gameIds.map((game) => ({ value: game, label: GAMES[game], note: changes(overrideCount(studio.doc, game)) })),
  ]);
</script>

<aside aria-label={t('Settings')}>
  <header>
    <span class="dim">{t('Edits for')}</span>
    <Picker label={t('Game')} value={studio.game} {options} onpick={(game) => studio.choose(game as Game | '')} />
  </header>
  {#if studio.game}
    <p>
      <span>{count ? changes(count) : t('For {game} only', { game: GAMES[studio.game]! })}</span>
      {#if count}<button onclick={() => studio.reset([])}>{t('Reset all')}</button>{/if}
    </p>
  {/if}
  <Toggles />
  <Reactions />
  <Props />
  <Springs />
  <Colliders />
  <Details />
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
