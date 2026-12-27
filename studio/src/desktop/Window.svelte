<script lang="ts">
  import { onMount } from 'svelte';
  import { t, type Words } from '../words.svelte';
  import { studio } from '../studio.svelte';
  import App from '../ui/App.svelte';
  import Opening from '../ui/Opening.svelte';
  import Avatars from './Avatars.svelte';
  import { chosen } from './chosen.svelte';
  import { open } from './computer';
  import Games from './Games.svelte';
  import { games } from './installing.svelte';
  import { renewal } from './renewal.svelte';
  import Settings from './Settings.svelte';

  const PLACES: Words[] = ['Avatars', 'Games', 'Settings'];
  const { place, newer, isDone, isLeaving } = $derived(renewal);

  onMount(() => void renewal.start());

  $effect(() => {
    if (chosen.asksForUpdates) renewal.ask();
  });

  function onkeydown(event: KeyboardEvent) {
    renewal.touch();
    const next = PLACES[Number(event.key) - 1];
    if (!event.ctrlKey || !next || studio.host) return;
    event.preventDefault();
    renewal.place = next;
  }
</script>

<svelte:window {onkeydown} onpointerdowncapture={() => renewal.touch()} onfocus={() => games.list && games.renew()} />

{#if studio.host}
  <App />
{:else}
  <div class="window">
    <header>
      <nav aria-label={t('Places')}>
        {#each PLACES as name, i (name)}
          <button aria-current={name === place ? 'page' : undefined} title="Ctrl {i + 1}" onclick={() => (renewal.place = name)}>{t(name)}</button>
        {/each}
      </nav>
      {#if isDone || isLeaving}
        <span class="ask" role="status">{isLeaving ? t('Onesona is updating and opens again in a moment') : t('Onesona was updated')}</span>
      {:else if chosen.asksForUpdates === null}
        <span class="ask">
          {t('Update automatically?')}
          <button onclick={() => chosen.change({ asksForUpdates: true })}>{t('Yes')}</button>
          <button onclick={() => chosen.change({ asksForUpdates: false })}>{t('No')}</button>
        </span>
      {:else if newer}
        <button class="ask" onclick={() => open('releases')}>{t('Download version {newer}', { newer })}</button>
      {/if}
    </header>
    {#if place === 'Games'}
      <Games ondress={() => (renewal.place = 'Avatars')} />
    {:else if place === 'Avatars'}
      <Avatars />
    {:else if place === 'Settings'}
      <Settings />
    {/if}
  </div>
{/if}
<Opening />

<style>
  .window {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    height: 100dvh;
  }

  header {
    display: flex;
    justify-content: space-between;
    align-items: stretch;
    height: 40px;
    padding: 0 12px;
    border-bottom: 1px solid var(--line);
  }

  nav {
    display: flex;
    gap: 4px;
  }

  nav button {
    height: 100%;
    padding: 0 12px;
    border-radius: 0;
    border-bottom: 2px solid transparent;
    color: var(--dim);
    font-size: var(--title);

    &:hover {
      background: none !important;
    }
    &[aria-current] {
      border-color: var(--text);
      color: var(--text);
      font-weight: 600;
    }
  }

  .ask {
    align-self: center;

    button {
      text-decoration: underline;
      text-underline-offset: 2px;
    }
  }
</style>
