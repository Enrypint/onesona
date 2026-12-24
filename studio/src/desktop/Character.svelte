<script lang="ts">
  // A game where the avatar takes the place of a character: choose one, build, and it is in the game.
  import { language, t, translated, type Words } from '../words.svelte';
  import Picker from '../ui/Picker.svelte';
  import { building } from './building.svelte';
  import { open, portrait, type Entry, type Game } from './computer';
  import { library } from './library.svelte';
  import { explain } from './telling';

  let { game, entry }: { game: Game; entry: Entry } = $props();

  const STEPS: Words[] = ['Taking the character out of the game', "Putting the avatar on the character's bones", 'Compiling, this can take a few minutes', 'Packing'];
  /** What Deadlock's builds need, and how large it is. */
  const TOOLS = { viewer: ['Source 2 Viewer', ''], csdk: ['CSDK 13', '5 GB'] } as const;

  const work = $derived(building(game.id));
  const characters = $derived(
    (work.cast?.characters ?? [])
      .map(({ id, name, russian }) => ({ id, name, label: language.now === 'ru' ? (russian ?? translated(name)) : name }))
      .map(({ id, name, label }) => ({ value: id, label, note: label === name ? '' : name }))
      .sort((a, b) => a.label.localeCompare(b.label)),
  );
  const called = (id: string) => characters.find((character) => character.value === id)?.label ?? id;
  /** Somebody who is gone from the list cannot be built. */
  const chosen = $derived(characters.find((character) => character.value === work.character)?.value);
  let face = $state('');

  $effect(() => void (work.cast || work.look()));
  $effect(() => {
    face = '';
    if (game.id !== 'deadlock' || !chosen || work.isBlocked) return;
    portrait(chosen).then((bytes) => (face = URL.createObjectURL(new Blob([bytes]))), () => {});
  });

  function build() {
    const on = Object.entries(library.toggles(entry)).filter(([, on]) => on);
    work.build(entry, on.map(([name]) => name));
  }
</script>

<!-- Whoever installs a missing program comes back to this window afterwards. -->
<svelte:window onfocus={() => work.isBlocked && work.look()} />

{#if work.cast?.help}
  <p>{translated(work.cast.help)}</p>
{:else if work.cast?.tools.length}
  <p>{t('A build needs two free programs. Get them, unpack them, and show where they are.')}</p>
  {#each work.cast.tools as tool (tool)}
    <div class="tool">
      <button class="link" onclick={() => open(TOOLS[tool][0])}>{TOOLS[tool][0]}</button><span class="dim">{TOOLS[tool][1]}</span>
      <button class="action" onclick={() => work.nameTool(tool)}>{t('Choose its folder')}</button>
    </div>
  {/each}
{:else if work.cast}
  <div class="who">
    {#if face}<img src={face} alt="" />{/if}
    <Picker label={t('Character')} value={chosen} options={characters} onpick={(character) => work.choose(character)} />
  </div>
  {#if work.step !== undefined}
    <p role="status">{t(STEPS[work.step]!)} ({work.step + 1}/{STEPS.length})</p>
    <progress value={work.step + 0.5} max={STEPS.length}></progress>
  {:else if work.waiting}
    <p>{t('{avatar} as {character} is built. Close the game, then put it in.', { avatar: work.waiting.avatar, character: called(work.waiting.character) })}</p>
    <button class="action wide" onclick={() => work.install()}>{t('Put it into the game')}</button>
  {:else}
    <button class="action wide" disabled={!chosen} onclick={build}>
      {chosen ? t('Put {avatar} into the game', { avatar: entry.name }) : t('Choose a character')}
    </button>
    {#if chosen}<p class="dim">{t('The clothes that are on now are built in.')}</p>{/if}
  {/if}
  {#if work.installed}
    <p>{t('{avatar} is in the game as {character}.', { avatar: work.installed.avatar, character: called(work.installed.character) })}</p>
    {#each work.installed.rivals as [file, wins] (file)}
      <p>
        {#if wins}
          {t('{file} is another mod for this character and wins. Take it out of the addons folder to see your avatar.', { file })}
        {:else if wins === false}
          {t('{file} is another mod for this character. Yours wins.', { file })}
        {:else}
          {t('{file} is another mod for this character. Keep only one of them.', { file })}
        {/if}
      </p>
    {/each}
  {/if}
{/if}
{#if work.trouble}<p class="bad" role="alert">{explain(work.trouble)}</p>{/if}

<style>
  .who {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 6px;
  }

  img {
    width: 40px;
    height: 40px;
    object-fit: cover;
    border-radius: 2px;
  }

  .tool {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 30px;

    .action {
      margin-left: auto;
    }
  }

  .link {
    padding: 0;
    text-decoration: underline;
    text-underline-offset: 2px;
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
</style>
