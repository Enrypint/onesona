<script lang="ts">
  // The avatar for the chosen characters and the button that builds it, what has to be downloaded first, and how it goes.
  import { t, type Words } from '../words.svelte';
  import Picker from '../ui/Picker.svelte';
  import { building } from './building.svelte';
  import { open, stopEquipping, type Game } from './computer';
  import { title } from './installing.svelte';
  import { library } from './library.svelte';
  import { explain, megabytes } from './telling';

  let { game }: { game: Game } = $props();

  const STEPS: Words[] = ['Reading the character', 'Fitting the avatar', 'Compiling', 'Packing'];
  const work = $derived(building(game.id));
  const { arriving, queue, chosen } = $derived(work);
  const worn = $derived(chosen.filter((id) => id in (work.cast?.worn ?? {})));
  const programs = $derived(work.cast?.programs ?? []);
  const size = $derived(programs.reduce((sum, program) => sum + program.size, 0));
  const add = $derived.by(() => {
    if (size) return t('Download {size} and build', { size: megabytes(size) });
    return chosen.length > 1 ? t('Add to the game ({count})', { count: chosen.length }) : t('Add to the game');
  });
</script>

<div class="avatar">
  <span class="dim">{t('Avatar')}</span>
  <Picker
    label={t('Avatar')}
    value={work.entry?.file}
    options={(library.list ?? []).filter(({ error }) => !error).map(({ file, name }) => ({ value: file, label: name }))}
    onpick={(file) => work.dress(file)}
  />
</div>
{#if programs.length && !arriving}
  <p>
    {t('The build needs')}
    {#each programs as program, i (program.name)}{i ? ', ' : ' '}<button class="link" onclick={() => open(title(program))}>{title(program)}</button>{/each}
  </p>
{/if}
<div class="buttons">
  <button class="primary" disabled={!chosen.length || !work.entry || !!arriving || !game.isWritable} onclick={() => work.add()}>{add}</button>
  {#if programs.length && !arriving}<button onclick={() => work.namePrograms()}>{t('Choose the folder')}</button>{/if}
  {#if worn.length}
    <button disabled={game.isRunning} onclick={() => work.takeOut()}>
      {worn.length > 1 ? t('Restore the characters ({count})', { count: worn.length }) : t('Restore the character')}
    </button>
  {/if}
</div>

{#if arriving}
  <p role="status">
    {#if arriving.kind === 'write'}
      {t('One moment')}
    {:else if arriving.kind === 'unpack'}
      {t('Unpacking {name}', { name: arriving.name })}
    {:else}
      {t('{name}: {done} of {size}', { name: arriving.name, done: megabytes(arriving.done), size: megabytes(arriving.size) })}
    {/if}
  </p>
  {#if arriving.kind !== 'write'}<progress value={arriving.done} max={arriving.size}></progress>{/if}
  <button onclick={() => stopEquipping()}>{t('Cancel')}</button>
{:else if queue.length}
  <p role="status">{work.called(queue[0]!.character)}: {t(STEPS[work.step]!)}</p>
  <progress value={work.done + (work.step + 0.5) / STEPS.length} max={work.done + queue.length}></progress>
  {#if queue.length > 1}
    <p class="left"><span class="dim">{t('In the queue: {count}', { count: queue.length - 1 })}</span><button onclick={() => work.cancel()}>{t('Clear the queue')}</button></p>
  {/if}
{:else if work.cast?.waiting.length}
  <p role="status">{t('The avatars are built. They go into the game when you close it.')}</p>
{/if}
{#each Object.entries(work.rivals) as [character, files] (character)}
  {#each files as file (file)}
    <p>{t('{character}: the mod {file} replaces the same character. Keep one of them.', { character: work.called(character), file })}</p>
  {/each}
{/each}
{#each Object.entries(work.failures) as [character, trouble] (character)}
  <p class="bad" role="alert">{work.called(character)}: {explain(trouble)}</p>
{/each}
{#if work.trouble}<p class="bad" role="alert">{explain(work.trouble)}</p>{/if}

<style>
  p {
    margin: 8px 0;
    overflow-wrap: anywhere;
    user-select: text;
  }

  .avatar {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 150px;
    align-items: center;
    gap: 14px;
    height: 28px;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 10px;

    button {
      height: 30px;
    }
  }

  .primary {
    padding: 0 18px;
    font-size: var(--title);
  }

  .left {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-top: 0;
  }

  .link {
    height: auto;
    padding: 0;
    text-decoration: underline;
    text-underline-offset: 2px;
  }
</style>
