<script lang="ts">
  // One of Valve's older games, where the avatar takes the place of a character without a picture.
  import { t, translated } from '../words.svelte';
  import Picker from '../ui/Picker.svelte';
  import Build from './Build.svelte';
  import { building } from './building.svelte';
  import type { Game } from './computer';
  import { library } from './library.svelte';

  let { game, ondress }: { game: Game; ondress: () => void } = $props();
  const work = $derived(building(game.id));

  $effect(() => void library.look(true).then(() => work.settle()));
</script>

<!-- Whoever installs the compiler comes back to this window afterwards. -->
<svelte:window onfocus={() => work.isBlocked && work.look()} />

<section>
  {#if work.cast?.help && work.cast.isInSteam}
    <p>{t("The build needs Valve's model compiler, free on Steam.")}</p>
    <button class="action" onclick={() => work.askSteam()}>{t('Install from Steam')}</button>
  {:else if work.cast?.help}
    <p>{translated(work.cast.help)}</p>
  {:else if work.cast && library.list && !work.entry}
    <button class="action" onclick={ondress}>{t('Choose an avatar')}</button>
  {:else if work.cast}
    <div class="who">
      <span class="dim">{t('Character')}</span>
      <Picker
        label={t('Character')}
        value={work.chosen[0]}
        options={work.characters.map(({ id, name, english }) => ({ value: id, label: name, note: work.cast?.worn[id]?.name ?? english }))}
        onpick={(character) => work.choose(character)}
      />
    </div>
    <Build {game} />
  {/if}
</section>

<style>
  section {
    max-width: 370px !important;
    margin-bottom: 20px;
  }

  p {
    margin-bottom: 8px;
  }

  .who {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 150px;
    align-items: center;
    gap: 14px;
    height: 28px;
  }
</style>
