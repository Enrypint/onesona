<script lang="ts">
  // The avatars of other players that came to this computer. One can be hidden here or reported to whoever runs the server.
  import { language, t } from '../words.svelte';
  import { met, metIcon, report, type Settings } from './computer';
  import Picture from './Picture.svelte';

  let { now, change }: { now: Settings; change: (patch: Partial<Settings>) => Promise<void> } = $props();

  const isHidden = (one: { hash: string }) => now.hidden[one.hash] ?? false;
  const day = (time: number) => new Date(time).toLocaleDateString(language.now);
</script>

{#await met() then list}
  <ul>
    {#each list as one (one.hash)}
      <li>
        <Picture load={one.hasIcon ? () => metIcon(one.hash) : undefined} name={one.name} size={34} />
        <span class={['texts', { dim: isHidden(one) }]}>
          <span class="cut">{one.name}</span>
          <span class="cut dim">{[...one.authors, day(one.time)].join(', ')}</span>
        </span>
        <button onclick={() => change({ hidden: { [one.hash]: isHidden(one) ? null : true } })}>{isHidden(one) ? t('Show') : t('Hide')}</button>
        <button onclick={() => report(one.hash)}>{t('Report')}</button>
      </li>
    {:else}
      <li class="dim">{t('You have not met anybody yet.')}</li>
    {/each}
  </ul>
{/await}

<style>
  li {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
  }

  .texts {
    display: grid;
    flex: 1;
    min-width: 0;
    line-height: 16px;
  }
</style>
