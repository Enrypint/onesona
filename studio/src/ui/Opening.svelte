<script lang="ts">
  // Lies over the window while a model opens, and asks what only the player can know.
  import { open } from '../desktop/computer';
  import { explain } from '../desktop/telling';
  import { opening } from '../opening.svelte';
  import { t } from '../words.svelte';
  import Offer from './Offer.svelte';

  const { shown } = $derived(opening);
  const show = (dialog: HTMLDialogElement) => dialog.showModal();
</script>

{#if shown}
  <dialog
    class={['popup', { busy: shown.kind === 'busy', wide: shown.kind === 'several' }]}
    aria-labelledby="opening"
    {@attach show}
    oncancel={(event) => (event.preventDefault(), opening.answer())}
    onclose={(event) => opening.shown && show(event.currentTarget)}
  >
    {#if shown.kind === 'busy'}
      <p id="opening" class="cut">{t('Reading {name}', { name: shown.name })}</p>
    {:else if shown.kind === 'several'}
      <h1 id="opening">{t('Which one?')}</h1>
      <Offer bundles={shown.bundles} models={shown.models} onpick={(bundle, model) => opening.answer({ bundle, model })} />
      <footer><button onclick={() => opening.answer()}>{t('Cancel')}</button></footer>
    {:else if shown.kind === 'missing'}
      <h1 id="opening">{t('Textures were not found')}</h1>
      <p>{shown.names.join(', ')}</p>
      <p>{t('Put them beside the model and open it again.')}</p>
      <footer><button class="primary" onclick={() => opening.answer()}>{t('OK')}</button></footer>
    {:else if shown.kind === 'noBody'}
      <h1 id="opening">{t('There is no body in it')}</h1>
      <p>{t('“{name}” has only a thing, or an addition to somebody else’s model. Games would show nothing but that.', { name: shown.name })}</p>
      <p>{t('To put a thing on your avatar, press Edit there and look for Props.')}</p>
      <footer>
        <button onclick={() => opening.answer('yes')}>{t('Add it anyway')}</button>
        <button class="primary" onclick={() => opening.answer()}>{t('Do not add')}</button>
      </footer>
    {:else if shown.kind === 'noBlender'}
      <h1 id="opening">{t('Blender is needed')}</h1>
      <p>{t('Only Blender opens .blend files, and it is not on this computer. It is free. Install it and try again.')}</p>
      <footer>
        <button onclick={() => opening.answer()}>{t('Cancel')}</button>
        <button class="primary" onclick={() => (open('blender'), opening.answer())}>{t('Download Blender')}</button>
      </footer>
    {:else}
      <h1 id="opening">{t('It did not open')}</h1>
      <p>{explain(shown.trouble)}</p>
      <footer><button class="primary" onclick={() => opening.answer()}>{t('OK')}</button></footer>
    {/if}
  </dialog>
{/if}

<style>
  dialog {
    inset: 0;
    margin: auto;
    width: 340px;
    max-height: 70vh;
    padding: 16px;
    overflow-y: auto;

    &::backdrop {
      background: #0006;
    }
    &.wide {
      display: flex;
      flex-direction: column;
      width: min(860px, 94vw);
      height: min(640px, 88vh);
      max-height: none;
      overflow: hidden;
    }
  }

  /* Most files open at once, and a flash would only disturb. */
  .busy,
  .busy::backdrop {
    animation: appear 0.1s 0.25s backwards;
  }

  @keyframes appear {
    from {
      opacity: 0;
    }
  }

  h1 {
    margin-bottom: 8px;
    font-size: var(--title);
    font-weight: 600;
  }

  p {
    overflow-wrap: anywhere;

    & + p {
      margin-top: 8px;
    }
  }

  footer {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
    margin-top: 16px;

    button {
      height: 26px;
      padding: 0 14px;
    }
  }
</style>
