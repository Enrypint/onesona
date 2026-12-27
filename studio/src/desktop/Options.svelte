<script lang="ts">
  // What the mod of one game can be told. The game takes it over within a second, even while it runs.
  import { t } from '../words.svelte';
  import Choice from '../ui/Choice.svelte';
  import Slider from '../ui/Slider.svelte';
  import Switch from '../ui/Switch.svelte';
  import { changeSettings, settings, type Game, type Options } from './computer';

  let { game }: { game: Game } = $props();
  let saved = $state.raw<Options>({});
  const now = $derived({ ...game.options, ...saved });

  $effect(() => void settings().then(({ games }) => (saved = games[game.id] ?? {})));

  async function set(options: Options) {
    saved = (await changeSettings({ games: { [game.id]: options } })).games[game.id] ?? {};
  }
</script>

<div class="options">
  {#if now.firstPerson}
    <span>{t('First person')}</span>
    <Choice
      label={t('First person')}
      value={now.firstPerson}
      options={{ body: t('Whole body'), arms: t('Arms only') }}
      onchange={(firstPerson) => set({ firstPerson })}
    />
  {/if}
  {#if now.animations}
    <span>{t('Animations')}</span>
    <Choice
      label={t('Animations')}
      value={now.animations}
      options={{ game: t('From the game'), own: t("The avatar's own") }}
      onchange={(animations) => set({ animations })}
    />
  {/if}
  {#each [['headItems', 'Items on the head'], ['armour', 'Armour'], ['items', 'Items on the avatar']] as const as [option, name] (option)}
    {#if now[option] !== undefined}
      <span>{t(name)}</span>
      <Switch label={t(name)} on={now[option]} onchange={(on) => set({ [option]: on })} />
    {/if}
  {/each}
  {#if now.holdScore !== undefined}
    <span>{t('Do not send scores with an avatar')}</span>
    <Switch label={t('Do not send scores with an avatar')} on={now.holdScore} onchange={(holdScore) => set({ holdScore })} />
    <p class="dim">{t('Sending scores with a mod can get you banned')}</p>
  {/if}
  {#if now.doll !== undefined}
    <span>{t('Doll on the screen')}</span>
    <Switch label={t('Doll on the screen')} on={now.doll} onchange={(doll) => set({ doll })} />
    {#if now.doll}
      <span>{t('Corner')}</span>
      <Choice
        label={t('Corner')}
        value={now.dollCorner ?? 'topLeft'}
        options={{ topLeft: t('Top left'), topRight: t('Top right'), bottomLeft: t('Bottom left'), bottomRight: t('Bottom right') }}
        onchange={(dollCorner) => set({ dollCorner })}
      />
      <span>{t('Doll size')}</span>
      <Slider label={t('Doll size')} value={(now.dollSize ?? 25) / 100} min={0.15} max={0.8} onchange={(size) => set({ dollSize: Math.round(size * 100) })} />
    {/if}
  {/if}
</div>

<style>
  .options {
    display: grid;
    grid-template-columns: minmax(150px, max-content) minmax(0, 1fr);
    align-items: center;
    gap: 6px 12px;

    &:empty {
      display: none;
    }
  }

  span {
    line-height: 22px;
    color: var(--dim);
  }

  p {
    grid-column: 1 / -1;
    margin-top: -6px;
  }

  .options :global([aria-pressed]:first-child) {
    margin-left: -7px;
  }
</style>
