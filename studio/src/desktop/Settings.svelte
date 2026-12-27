<script lang="ts">
  import { t } from '../words.svelte';
  import Choice from '../ui/Choice.svelte';
  import Slider from '../ui/Slider.svelte';
  import Switch from '../ui/Switch.svelte';
  import Audience from './Audience.svelte';
  import { chosen } from './chosen.svelte';
  import { changeSettings, open, settings, type Settings } from './computer';
  import Met from './Met.svelte';

  let now = $state.raw<Settings>();
  let isMetOpen = $state(false);

  settings().then((read) => (now = read));

  async function change(patch: Partial<Settings>) {
    now = await changeSettings(patch);
  }
</script>

<main>
  <div class="page">
    {#if now}
      <section>
        <h2>{t('Avatars in games')}</h2>
        <div class="row">
          <span>{t("As tall as the game's character")}</span>
          <Switch label={t("As tall as the game's character")} on={now.height === 'game'} onchange={(on) => change({ height: on ? 'game' : 'own' })} />
        </div>
        <div class="row">
          <span>{t('Sound volume')}</span>
          <Slider label={t('Sound volume')} value={now.volume} onchange={(volume) => change({ volume })} />
        </div>
        <div class="row">
          <span>{t('Mouth moves with my microphone')}</span>
          <Switch label={t('Mouth moves with my microphone')} on={now.microphone} onchange={(microphone) => change({ microphone })} />
        </div>
        <div class="row">
          <span>{t('Texture size')}</span>
          <Choice
            label={t('Texture size')}
            value={String(now.maxTexture)}
            options={{ '512': '512', '1024': '1024', '2048': '2048', '4096': '4096' }}
            onchange={(size) => change({ maxTexture: Number(size) })}
          />
        </div>
      </section>
      <section>
        <h2>{t('Playing with others')}</h2>
        <div class="row">
          <span>{t('My avatar is visible to')}</span>
          <Audience {now} {change} />
        </div>
        {#if now.online}
          <div class="row">
            <span>{t('Show the avatars of others')}</span>
            <Switch label={t('Show the avatars of others')} on={now.showOthers} onchange={(showOthers) => change({ showOthers })} />
          </div>
        {/if}
        <div class="row">
          <span>{t('Avatars of players you met')}</span>
          {#if isMetOpen}<Met {now} {change} />{:else}<button class="open" onclick={() => (isMetOpen = true)}>{t('Open')}</button>{/if}
        </div>
      </section>
    {/if}
    <section>
      <h2>{t('Program')}</h2>
      <div class="row">
        <span>{t('Language')}</span>
        <Choice
          label={t('Language')}
          value={chosen.language}
          options={{ '': t('System'), en: 'English', ru: 'Русский' }}
          onchange={(language) => chosen.change({ language })}
        />
      </div>
      <div class="row">
        <span>{t('Theme')}</span>
        <Choice label={t('Theme')} value={chosen.theme} options={{ '': t('System'), light: t('Light'), dark: t('Dark') }} onchange={(theme) => chosen.change({ theme })} />
      </div>
      <div class="row">
        <span>{t('Update automatically')}</span>
        <Switch label={t('Update automatically')} on={chosen.asksForUpdates === true} onchange={(asksForUpdates) => chosen.change({ asksForUpdates })} />
      </div>
      <div class="row">
        <span>{t('Avatars folder')}</span>
        <button class="open" onclick={() => open('avatars')}>{t('Open')}</button>
      </div>
    </section>
  </div>
</main>

<style>
  main {
    overflow-y: auto;
    scrollbar-gutter: stable both-edges;
  }

  .page {
    max-width: 700px;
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

  .row {
    display: grid;
    grid-template-columns: 230px minmax(0, 1fr);
    align-items: start;
    padding: 9px 0;
    border-top: 1px solid var(--line);
    line-height: 22px;

    > span {
      color: var(--dim);
    }
    > :global([role='switch']) {
      margin-top: 3px;
    }
    > :global([role='group']),
    > :global(div > [role='group']) {
      margin-left: -7px;
    }
  }

  .open {
    justify-self: start;
    box-shadow: inset 0 0 0 1px var(--faint);
  }
</style>
