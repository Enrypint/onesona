<script lang="ts">
  // Problems with the avatar, each with a link to its setting, and when the browser last kept the work.
  import { tick } from 'svelte';
  import { GAMES } from '../document';
  import type { Finding } from '../avatar';
  import { studio } from '../studio.svelte';
  import Icon from './Icon.svelte';
  import { t } from '../words.svelte';

  let open = $state(true);
  const { problems, keptAt } = $derived(studio);
  const time = $derived(keptAt?.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }));

  async function jump({ at, game }: Finding) {
    const [kind, name] = at as [string, string?];
    studio.choose(game ?? '');
    if (name && (kind === 'props' || kind === 'springs' || kind === 'toggles' || kind === 'reactions')) studio.select(kind, name);
    await tick();
    let place: HTMLElement | null = null;
    for (let path = at; path.length && !place; path = path.slice(0, -1)) {
      place = document.querySelector(`[data-at=${JSON.stringify(JSON.stringify(path))}]`);
    }
    if (!place) return;
    place.closest('details')?.setAttribute('open', '');
    place.scrollIntoView({ block: 'center' });
    (place.querySelector<HTMLElement>('.value input, .value button') ?? place).focus();
    place.animate([{ background: 'var(--accent)' }, {}], 700);
  }

  const where = ({ at, game }: Finding) =>
    [game && GAMES[game], at[0] === 'model' ? t('Model') : (at[1] ?? t('Details'))].filter(Boolean).join(', ');
</script>

<footer>
  {#if open && problems.length}
    <ul>
      {#each problems as problem, i (i)}
        <li>
          <button onclick={() => jump(problem)} title={t('Go there')}>
            <span class={{ fatal: problem.fatal }}><Icon name="problem" /></span>
            <span class="cut place">{where(problem)}</span>
            <span class="cut">{problem.message}</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  <div class="bar">
    {#if problems.length}
      <button aria-expanded={open} onclick={() => (open = !open)}>
        <Icon name="problem" />{t('Problems: {count}', { count: problems.length })}
      </button>
    {:else}
      <span class="good"><Icon name="good" />{t('No problems')}</span>
    {/if}
    {#if time}<span class="dim">{t('Kept in this browser at {time}', { time })}</span>{/if}
  </div>
</footer>

<style>
  footer {
    border-top: 1px solid var(--line);
  }

  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 26px;
    padding: 0 var(--pad) 0 2px;
  }

  .good {
    display: flex;
    gap: 6px;
    padding: 0 8px;
  }

  ul {
    max-height: 118px;
    padding: 4px 2px;
    overflow-y: auto;
    border-bottom: 1px solid var(--line);
  }

  li button {
    width: 100%;
    text-align: left;
  }

  .place {
    flex: 0 0 150px;
    color: var(--dim);
  }

  .fatal {
    color: var(--bad);
  }

  span:has(> :global(svg)) {
    display: inline-flex;
    align-items: center;
  }
</style>
