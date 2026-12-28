<script lang="ts">
  // Everything about one game: whether it has the mod, how to open the menu there, the avatars built for it, and its options.
  import { t } from '../words.svelte';
  import type { Snippet } from 'svelte';
  import Icon from '../ui/Icon.svelte';
  import { building } from './building.svelte';
  import Characters from './Characters.svelte';
  import { open as show, picture, type Game } from './computer';
  import Heroes from './Heroes.svelte';
  import { games } from './installing.svelte';
  import Options from './Options.svelte';
  import Picture from './Picture.svelte';
  import Postal from './Postal.svelte';
  import { advise, explain, megabytes, pick, status } from './telling';

  interface Props {
    game: Game;
    oninstall: () => void;
    /** The player wants another avatar. */
    ondress: () => void;
    /** What is asked before a download. */
    children: Snippet;
  }
  let { game, oninstall, ondress, children }: Props = $props();

  let leaving = $state(false);
  let withSettings = $state(false);
  let left = $state.raw<{ changed: string[]; sharedWith: string[] }>();

  const busy = $derived(games.queue[0] === game.id);
  const step = $derived(busy ? games.step : undefined);
  const trouble = $derived(games.troubles[game.id]);
  const isBlocked = $derived(game.isRunning || games.queue.length > 0);
  const isInstalled = $derived(['ready', 'old', 'broken'].includes(game.state));
  /** Whether avatars can be built now. */
  const canBuild = $derived(game.builds && (game.onlyBuilds ? game.state !== 'notFound' : game.isWritable && game.state === 'ready'));
  const needsRight = $derived(!game.isWritable && (game.onlyBuilds || game.state !== 'ready'));
  const action = $derived(game.need ? '' : { without: t('Install'), old: t('Update'), broken: t('Repair'), ready: '', notFound: '' }[game.state]);

  const remove = $derived(game.onlyBuilds ? t('Remove all avatars') : t('Remove the mod'));

  async function leave() {
    leaving = false;
    left = await games.remove(game, withSettings);
    if (game.onlyBuilds) await building(game.id).look();
  }
</script>

<main class={{ wide: canBuild && game.id === 'deadlock' }}>
  <header>
    <Picture load={() => picture(game.id)} name={game.name} size={52} />
    <div>
      <h1>{game.name}</h1>
      <p class="dim">{status(game)}</p>
    </div>
    {#if busy}
      <span class="dim" role="status">
        {step?.kind === 'download' ? t('{name}: {done} of {size}', { name: step.name, done: megabytes(step.done), size: megabytes(step.size) }) : t('Installing')}
      </span>
      {#if step?.kind === 'download'}<button onclick={() => games.cancel()}>{t('Cancel')}</button>{/if}
    {:else if game.state === 'notFound' || game.need === 'steam'}
      <button class="primary" onclick={() => games.chooseFolder(game)}>{t('Choose the folder')}</button>
    {:else if needsRight}
      <button class="primary" disabled={games.queue.length > 0} onclick={() => games.allow(game)}>{game.onlyBuilds ? t('Allow') : t('Install')}</button>
    {:else if action && (!game.onlyBuilds || game.state === 'broken') && !(game.isRunning && games.renews(game))}
      <button class="primary" disabled={isBlocked} onclick={oninstall}>{action}</button>
    {/if}
  </header>
  {#if step?.kind === 'download'}<progress value={step.done} max={step.size}></progress>{/if}

  {#if game.need}<p class="notice"><Icon name="problem" />{advise(game.need)}</p>{/if}
  {#if game.isRunning && action && !game.onlyBuilds && !games.renews(game)}<p class="notice"><Icon name="problem" />{t('Close the game first.')}</p>{/if}
  {#if game.tooOld}
    <p class="notice"><Icon name="problem" />{t('The mod needs version {madeFor}, yours is {found}. Update the game.', { madeFor: game.tooOld[1], found: game.tooOld[0] })}</p>
  {/if}
  {#if needsRight && game.state !== 'notFound'}
    <p class="notice"><Icon name="problem" />{t("Windows will ask whether you may write into the game's folder.")}</p>
  {/if}
  {#if game.foreign.length && action}
    <p class="notice"><Icon name="problem" />{t('Files from another version will be replaced: {files}', { files: game.foreign.join(', ') })}</p>
  {/if}
  {#if trouble?.kind === 'foreign'}
    <p class="notice" role="alert">
      <Icon name="problem" />
      <span>
        {t('Files of other mods are in the way: {files}. They come back when you remove this mod.', { files: trouble.files.join(', ') })}
        <button class="action" onclick={() => games.install([game], true)}>{t('Replace them')}</button>
      </span>
    </p>
  {:else if trouble && trouble.kind !== 'cancelled'}
    <p class="notice bad" role="alert">
      <Icon name="problem" />
      <span>
        {explain(trouble)}
        {#if trouble.kind === 'damaged' && game.store === 'steam'}<button class="action" onclick={() => show(`check ${game.id}`)}>{t('Check in Steam')}</button>{/if}
      </span>
    </p>
  {/if}
  {#if left?.changed.length}
    <p class="notice"><Icon name="problem" />{t('These files were changed and stay: {files}', { files: left.changed.join(', ') })}</p>
  {/if}
  {@render children()}

  {#if canBuild}
    {#if game.id === 'deadlock'}
      <Heroes {game} {ondress} />
    {:else if game.id === 'postal2'}
      <Postal />
    {:else}
      <Characters {game} {ondress} />
    {/if}
  {/if}

  {#if game.state !== 'notFound' && !game.need}
    <section class="about">
      <p>{pick(game.open)}</p>
      {#if game.note}<p class="dim">{pick(game.note)}</p>{/if}
    </section>
    {#if isInstalled}<Options {game} />{/if}

    <details>
      <summary>{t('Installation')}</summary>
      <dl>
        {#each game.loaders as loader (loader.name)}
          <dt>{loader.name}</dt>
          <dd>
            {#if loader.state === 'missing'}
              {t('{version}, comes with the mod', { version: loader.version })}
            {:else if loader.state === 'tooOld'}
              {t('{found}, will be updated to {version}', { found: loader.found ?? '', version: loader.version })}
            {:else if loader.state === 'unplugged'}
              {t('Installed, but the game does not start it. Press Repair.')}
            {:else}
              {loader.found?.split('+')[0] ?? loader.version}
            {/if}
          </dd>
        {/each}
        <dt>{t('Folder')}</dt>
        <dd class="folder">
          <span>{game.folder}</span>
          <button onclick={() => show(game.id)}>{t('Open')}</button>
          {#if game.state === 'without'}
            <button onclick={() => games.chooseFolder(game)}>{t('Change')}</button>
            {#if game.wasAllowed}<button onclick={() => games.forbid(game)}>{t('Forbid writing')}</button>{/if}
          {/if}
        </dd>
      </dl>
      {#if isInstalled}
        {#if leaving}
          <div class="leave">
            <p>{game.id === 'deadlock' ? t('The built avatars and the downloaded programs will be deleted.') : t('The mod will be deleted. Your avatars stay.')}</p>
            {#if game.leaves.length}
              <label><input type="checkbox" bind:checked={withSettings} />{t('Delete the settings, too')}</label>
            {/if}
            <button class="action" disabled={isBlocked} onclick={leave}>{remove}</button>
            <button onclick={() => (leaving = false)}>{t('Cancel')}</button>
          </div>
        {:else}
          <button class="quiet" disabled={isBlocked} onclick={() => (leaving = true)}>{remove}</button>
        {/if}
      {/if}
    </details>
  {/if}
</main>

<style>
  main {
    padding: 24px 28px 32px;
    overflow-y: auto;

    > :global(*) {
      max-width: 640px;
    }
    &.wide > :global(*) {
      max-width: none;
    }
  }

  header {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 18px;

    > div {
      flex: 1;
      min-width: 0;
    }
  }

  h1 {
    font-size: var(--display);
    font-weight: 600;
    line-height: 26px;
    letter-spacing: -0.01em;
  }

  .primary {
    height: 30px;
    padding: 0 18px;
    font-size: var(--title);
  }

  main :global(.action) {
    height: 26px;
    padding: 0 14px;
    background: var(--field);
    box-shadow: inset 0 0 0 1px var(--faint);
  }

  main :global(progress) {
    display: block;
    width: 100%;
    height: 2px;
    margin-bottom: 14px;
    border: 0;
    background: var(--line);

    &::-webkit-progress-bar {
      background: var(--line);
    }
    &::-webkit-progress-value {
      background: var(--text);
    }
  }

  .notice {
    display: flex;
    gap: 8px;
    margin-bottom: 14px;
    overflow-wrap: anywhere;
    user-select: text;
  }

  .notice .action {
    display: flex;
    margin-top: 8px;
  }

  main :global(.bad) {
    color: var(--bad);
  }

  .about {
    display: grid;
    gap: 4px;
    margin-bottom: 18px;
    user-select: text;

    p {
      max-width: 66ch;
    }
  }

  details {
    margin-top: 18px;
    border-top: 1px solid var(--line);
  }

  summary {
    padding: 10px 0;
    color: var(--dim);
  }

  dl {
    display: grid;
    grid-template-columns: 150px minmax(0, 1fr);
    gap: 6px 12px;
    margin: 0 0 12px;
  }

  dt {
    color: var(--dim);
  }

  dd {
    margin: 0;
    user-select: text;
  }

  .folder {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 8px;
    overflow-wrap: anywhere;

    button {
      height: 16px;
      padding: 0;
      color: var(--dim);
      text-decoration: underline;
      text-underline-offset: 2px;
    }
  }

  .leave {
    p,
    label {
      margin-bottom: 8px;
    }
  }

  label {
    display: flex;
    align-items: center;
    gap: 6px;

    input {
      width: 14px;
      height: 14px;
      accent-color: var(--text);
    }
  }

  .quiet {
    margin-left: -8px;
  }
</style>
