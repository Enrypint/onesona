<script lang="ts">
  // One game: what it has, what is missing, and the button that changes it.
  import { t } from '../words.svelte';
  import type { Snippet } from 'svelte';
  import Icon from '../ui/Icon.svelte';
  import { open as show, picture, type Game } from './computer';
  import { games } from './installing.svelte';
  import Picture from './Picture.svelte';
  import { explain, megabytes, pick } from './telling';

  interface Props {
    game: Game;
    open: boolean;
    onopen: () => void;
    oninstall: () => void;
    /** The player wants to build an avatar for the game. */
    onbuild: () => void;
    children: Snippet;
  }
  let { game, open, onopen, oninstall, onbuild, children }: Props = $props();

  let leaving = $state(false);
  let withSettings = $state(false);
  let left = $state.raw<{ changed: string[]; sharedWith: string[] }>();

  const busy = $derived(games.queue[0] === game.id);
  const waits = $derived(!busy && games.queue.includes(game.id));
  const step = $derived(busy ? games.step : undefined);
  const trouble = $derived(games.troubles[game.id]);
  const size = $derived(game.loaders.reduce((sum, loader) => sum + loader.size, 0));

  const line = $derived.by(() => {
    if (waits) return t('Waits for its turn');
    if (step?.kind === 'download') {
      return t('Downloading {name}: {done} of {size}', { name: step.name, done: megabytes(step.done), size: megabytes(step.size) });
    }
    if (busy) return t('Working on it');
    if (game.isRunning && game.state !== 'ready' && !game.onlyBuilds) return t('The game is running. Close it first.');
    if (game.state === 'ready' || game.onlyBuilds) return pick(game.open);
    if (game.foreign.length) return t('Another version, put in by hand. Updating replaces {count} files.', { count: game.foreign.length });
    if (game.state === 'old') return t('A newer version of the mod is ready.');
    if (game.state === 'broken') return t('Something is missing, probably since an update of the game.');
    const names = game.loaders.filter((loader) => loader.size).map((loader) => loader.name);
    return names.length ? t('Needs {names}, {size}', { names: names.join(', '), size: megabytes(size) }) : t('Not installed');
  });
  const action = $derived({ without: t('Install'), old: t('Update'), broken: t('Repair'), ready: '', notFound: '' }[game.state]);

  async function leave() {
    leaving = false;
    left = await games.remove(game, withSettings);
  }
</script>

<li class={{ open }}>
  <div class="row">
    <button class="name" aria-expanded={open} onclick={onopen}>
      <Picture load={() => picture(game.id)} name={game.name} />
      <span class="texts">
        <strong>{game.name}</strong>
        <span class="line dim">{line}</span>
      </span>
    </button>
    {#if busy && step?.kind === 'download'}
      <button onclick={() => games.cancel()}>{t('Cancel')}</button>
    {:else if game.state === 'ready'}
      <span class="ready"><Icon name="good" />{t('Ready')}</span>
    {:else if !game.isWritable}
      <button class="action" disabled={games.queue.length > 0} onclick={() => games.allow(game)}>
        {game.onlyBuilds ? t('Allow') : t('Allow and install')}
      </button>
    {:else if game.onlyBuilds}
      <button class="action" onclick={onbuild}>{t('Build an avatar')}</button>
    {:else if action}
      <button class="action" disabled={games.queue.length > 0 || game.isRunning} onclick={oninstall}>{action}</button>
    {/if}
  </div>
  {#if step?.kind === 'download'}
    <progress value={step.done} max={step.size}></progress>
  {/if}

  {#if game.tooOld}
    <p class="notice">
      <Icon name="problem" />{t('The mod was made for {madeFor} and yours is {found}. Update the game first.', { madeFor: game.tooOld[1], found: game.tooOld[0] })}
    </p>
  {/if}
  {#if !game.isWritable && game.state !== 'ready'}
    <p class="notice">
      <Icon name="problem" />{t('Windows protects the folder of this game. Windows will ask whether you may write into it; nothing else changes.')}
    </p>
  {/if}
  {#if trouble?.kind === 'foreign'}
    <p class="notice" role="alert">
      <Icon name="problem" />
      <span>
        {t('These files are not from this program. They are kept and come back when you remove Sona: {files}', { files: trouble.files.join(', ') })}
        <button class="action" onclick={() => games.install([game], true)}>{t('Replace them')}</button>
      </span>
    </p>
  {:else if trouble && trouble.kind !== 'cancelled'}
    <p class="notice bad" role="alert"><Icon name="problem" />{explain(trouble)}</p>
  {/if}
  {#if left?.changed.length}
    <p class="notice"><Icon name="problem" />{t('Somebody changed these files, so they stay: {files}', { files: left.changed.join(', ') })}</p>
  {/if}
  {@render children()}

  {#if open}
    <dl>
      {#if game.state !== 'ready' && !game.onlyBuilds}
        <dt>{t('In the game')}</dt>
        <dd>{pick(game.open)}</dd>
      {/if}
      {#if game.note}
        <dt>{t('Good to know')}</dt>
        <dd>{pick(game.note)}</dd>
      {/if}
      {#each game.loaders as loader (loader.name)}
        <dt>{loader.name}</dt>
        <dd>
          {#if loader.state === 'missing'}
            {t('Missing. Version {version} comes with the installation.', { version: loader.version })}
          {:else if loader.state === 'tooOld'}
            {t('Version {found} is too old. Installing replaces it with {version}.', { found: loader.found ?? '', version: loader.version })}
          {:else if loader.state === 'unplugged'}
            {t('It is there, but the game does not start it. Repairing helps.')}
          {:else}
            {t('Version {found} is there.', { found: loader.found?.split('+')[0] ?? loader.version })}
          {/if}
          {#if loader.sharedWith.length}
            {t('It stays when you remove Sona, because {mods} needs it.', { mods: loader.sharedWith.join(', ') })}
          {/if}
        </dd>
      {/each}
      {#if game.foreign.length}
        <dt>{t('Replaced')}</dt>
        <dd>{game.foreign.join(', ')}</dd>
      {/if}
      <dt>{t('Folder')}</dt>
      <dd class="folder">
        <span class="path">{game.folder}</span>
        <button onclick={() => show(game.id)}>{t('Open')}</button>
        {#if game.state === 'without'}
          <button onclick={() => games.chooseFolder(game)}>{t('Choose another')}</button>
          {#if game.wasAllowed}<button onclick={() => games.forbid(game)}>{t('Protect it again')}</button>{/if}
        {/if}
      </dd>
    </dl>
    {#if game.state !== 'without'}
      {#if leaving}
        <div class="leave">
          <p>{t('Everything that this program put into the game goes. Your avatars stay.')}</p>
          {#if game.leaves.length}
            <label><input type="checkbox" bind:checked={withSettings} />{t('Also delete the settings of the mod')}</label>
          {/if}
          <button class="action" disabled={game.isRunning} onclick={leave}>{t('Remove Sona from {game}', { game: game.name })}</button>
          <button onclick={() => (leaving = false)}>{t('Keep it')}</button>
        </div>
      {:else}
        <button class="quiet" disabled={games.queue.length > 0 || game.isRunning} onclick={() => (leaving = true)}>
          {game.isRunning ? t('Close the game to remove Sona') : t('Remove Sona')}
        </button>
      {/if}
    {/if}
  {/if}
</li>

<style>
  li {
    padding-bottom: 1px;
    border-bottom: 1px solid var(--line);
  }

  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding-right: 6px;

    &:hover {
      background: var(--hover);
    }
  }

  .name {
    flex: 1;
    gap: 14px;
    min-width: 0;
    height: auto;
    min-height: 62px;
    padding: 8px 0 8px 6px;
    text-align: left;

    &:hover {
      background: none !important;
    }
  }

  .texts {
    display: grid;
    gap: 2px;
    min-width: 0;
  }

  .line {
    max-width: 66ch;
    white-space: normal;
  }

  strong {
    font-size: 14px;
    font-weight: 600;
    line-height: 18px;
  }

  .action {
    height: 26px;
    min-width: 92px;
    justify-content: center;
    padding: 0 14px;
    background: var(--field);
    box-shadow: inset 0 0 0 1px var(--faint);
  }

  .ready {
    display: flex;
    align-items: center;
    gap: 6px;
    padding-right: 8px;
    color: var(--dim);
  }

  progress {
    display: block;
    width: 100%;
    height: 2px;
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
    margin: 0 6px 12px 66px;
    max-width: 66ch;
    overflow-wrap: anywhere;
    user-select: text;

    :global(svg) {
      flex: none;
    }
  }

  .notice .action {
    display: flex;
    margin-top: 8px;
  }

  .bad {
    color: var(--bad);
  }

  dl {
    display: grid;
    grid-template-columns: 110px minmax(0, 1fr);
    gap: 6px 12px;
    margin: 4px 6px 12px 66px;
  }

  dt {
    color: var(--dim);
  }

  dd {
    max-width: 62ch;
    margin: 0;
    user-select: text;
  }

  .folder {
    display: flex;
    align-items: start;
    gap: 4px;
  }

  .folder button {
    height: 16px;
    color: var(--dim);
    text-decoration: underline;
    text-underline-offset: 2px;

    &:hover {
      background: none;
    }
  }

  .path {
    overflow-wrap: anywhere;
  }

  .leave {
    margin: 0 6px 14px 66px;

    p,
    label {
      margin-bottom: 8px;
    }
  }

  label {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  label input {
    width: 14px;
    height: 14px;
    accent-color: var(--text);
  }

  .quiet {
    margin: 0 0 12px 58px;
    color: var(--dim);
  }
</style>
