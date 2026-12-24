<script lang="ts">
  // The games on this computer that need an avatar in their own format before it can be worn there.
  import { t } from '../words.svelte';
  import Section from '../ui/Section.svelte';
  import Character from './Character.svelte';
  import type { Entry, Game } from './computer';
  import { games } from './installing.svelte';
  import Postal from './Postal.svelte';

  let { entry }: { entry: Entry } = $props();

  /** What has to happen under Games before a build is of use, if anything. */
  function firstOf({ state, isWritable, onlyBuilds }: Game): string {
    if (state === 'old') return t('Update Sona in this game first, under Games.');
    if (state === 'broken') return t('Repair Sona in this game first, under Games.');
    if (state === 'without' && !onlyBuilds) return t('Install Sona in this game first, under Games.');
    return isWritable ? '' : t('Windows protects the folder of this game. Allow writing into it first, under Games.');
  }
</script>

{#each games.found.filter((game) => game.builds) as game (game.id)}
  <Section title={game.name}>
    <div>
      {#if firstOf(game)}
        <p>{firstOf(game)}</p>
      {:else if game.id === 'postal2'}
        <Postal />
      {:else}
        <Character {game} {entry} />
      {/if}
    </div>
  </Section>
{/each}

<style>
  div {
    padding: 2px var(--pad) 8px 22px;
  }

  div :global(p) {
    margin: 6px 0;
    overflow-wrap: anywhere;
    user-select: text;
  }

  div :global(.action) {
    background: var(--field);
    box-shadow: inset 0 0 0 1px var(--faint);
  }

  div :global(.wide) {
    justify-content: center;
    width: 100%;
    height: 26px;
  }
</style>
