<script lang="ts">
  import { t, type Words } from '../words.svelte';
  import { studio } from '../studio.svelte';
  import App from '../ui/App.svelte';
  import Avatars from './Avatars.svelte';
  import { chosen } from './chosen.svelte';
  import { newest, open } from './computer';
  import Games from './Games.svelte';
  import Settings from './Settings.svelte';

  const PLACES: Words[] = ['Games', 'Avatars', 'Settings'];
  let place = $state<Words>('Games');
  let newer = $state<string | null>(null);

  $effect(() => {
    if (chosen.asksForUpdates) newest().then((version) => (newer = version));
  });

  function onkeydown(event: KeyboardEvent) {
    const next = PLACES[Number(event.key) - 1];
    if (!event.ctrlKey || !next || studio.host) return;
    event.preventDefault();
    place = next;
  }
</script>

<svelte:window {onkeydown} />

{#if studio.host}
  <App />
{:else}
  <div class="window">
    <header>
      <nav aria-label={t('Places')}>
        {#each PLACES as name, i (name)}
          <button aria-current={name === place ? 'page' : undefined} title="Ctrl {i + 1}" onclick={() => (place = name)}>{t(name)}</button>
        {/each}
      </nav>
      {#if newer}<button class="new" onclick={() => open('releases')}>{t('Onesona {newer} is out', { newer })}</button>{/if}
    </header>
    {#if place === 'Games'}<Games onbuild={() => (place = 'Avatars')} />{:else if place === 'Avatars'}<Avatars />{:else}<Settings />{/if}
  </div>
{/if}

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

  .new {
    align-self: center;
  }
</style>
