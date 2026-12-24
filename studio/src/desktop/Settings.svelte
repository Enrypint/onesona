<script lang="ts">
  import { t } from '../words.svelte';
  import Choice from '../ui/Choice.svelte';
  import { chosen } from './chosen.svelte';
  import { changeSettings, open, settings, type Settings } from './computer';
  import Relay from './Relay.svelte';

  let now = $state.raw<Settings>();

  settings().then((read) => (now = read));

  async function change(patch: Partial<Settings>) {
    now = await changeSettings(patch);
  }

  const YES = $derived({ yes: t('On'), no: t('Off') });
  const word = (on: boolean) => (on ? 'yes' : 'no');
</script>

<main>
  <div class="page">
  {#if now}
    <section>
      <h2>{t('Playing together')}</h2>
      <Relay address={now.relay} onchange={(relay) => change({ relay })} />
      <div class="row">
        <span>{t('Avatars of others')}</span>
        <Choice label={t('Avatars of others')} value={word(now.showOthers)} options={YES} onchange={(on) => change({ showOthers: on === 'yes' })} />
      </div>
    </section>
    <section>
      <h2>{t('In every game')}</h2>
      <div class="row">
        <span>{t('Height')}</span>
        <Choice
          label={t('Height')}
          value={now.height}
          options={{ own: t("The avatar's own"), game: t("The game character's") }}
          onchange={(height) => change({ height })}
        />
      </div>
      <div class="row">
        <span>{t('Reaction sounds')}</span>
        <input
          class="slider"
          type="range"
          min="0"
          max="1"
          step="0.05"
          aria-label={t('Reaction sounds')}
          value={now.volume}
          onchange={(event) => change({ volume: event.currentTarget.valueAsNumber })}
        />
      </div>
      <div class="row">
        <span>{t('Texture limit')}</span>
        <Choice
          label={t('Texture limit')}
          value={String(now.maxTexture)}
          options={{ '512': '512', '1024': '1024', '2048': '2048', '4096': '4096' }}
          onchange={(size) => change({ maxTexture: Number(size) })}
        />
      </div>
    </section>
  {/if}
  <section>
    <h2>{t('This program')}</h2>
    <div class="row">
      <span>{t('Language')}</span>
      <Choice
        label={t('Language')}
        value={chosen.language}
        options={{ '': t('As the system'), en: 'English', ru: 'Русский' }}
        onchange={(language) => chosen.change({ language })}
      />
    </div>
    <div class="row">
      <span>{t('Look')}</span>
      <Choice
        label={t('Look')}
        value={chosen.theme}
        options={{ '': t('As the system'), light: t('Light'), dark: t('Dark') }}
        onchange={(theme) => chosen.change({ theme })}
      />
    </div>
    <div class="row">
      <span>{t('New versions')}</span>
      <div>
        <Choice
          label={t('New versions')}
          value={word(chosen.asksForUpdates === true)}
          options={YES}
          onchange={(on) => chosen.change({ asksForUpdates: on === 'yes' })}
        />
        <p class="dim">{t('Asks GitHub once when this window opens. Nothing is installed by itself.')}</p>
      </div>
    </div>
    <div class="row">
      <span>{t('Avatars folder')}</span>
      <button class="open" onclick={() => open('avatars')}>{t('Open')}</button>
    </div>
  </section>
  </div>
</main>

<style>
  /* Shared with the parts of this page that are files of their own. */
  .page :global(.row) {
    display: grid;
    grid-template-columns: 170px minmax(0, 1fr);
    align-items: start;
    padding: 9px 0;
    border-top: 1px solid var(--line);
    line-height: 22px;

    > :global(span) {
      color: var(--dim);
    }
  }

  main {
    overflow-y: auto;
    scrollbar-gutter: stable both-edges;
  }

  .page {
    max-width: 780px;
    margin: 0 auto;
    padding: 26px 24px 40px;
  }

  section {
    margin-bottom: 30px;
  }

  h2 {
    margin-bottom: 6px;
    font-size: 14px;
    font-weight: 600;
    line-height: 20px;
  }

  p {
    max-width: 62ch;
    margin-top: 6px;
    line-height: 16px;
  }

  .slider {
    max-width: 220px;
    padding: 0;
    box-shadow: none;
    background: none;
    accent-color: var(--text);
  }

  .open {
    justify-self: start;
    box-shadow: inset 0 0 0 1px var(--faint);
  }
</style>
