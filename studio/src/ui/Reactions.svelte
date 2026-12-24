<script lang="ts">
  import { blank, unusedName } from '../document';
  import type { Reaction, Trigger } from '../engine';
  import { pick } from '../files';
  import { isState, studio } from '../studio.svelte';
  import Choice from './Choice.svelte';
  import Entries from './Entries.svelte';
  import Icon from './Icon.svelte';
  import LookEditor from './LookEditor.svelte';
  import NumberField from './NumberField.svelte';
  import Picker from './Picker.svelte';
  import Row from './Row.svelte';
  import { t, type Words } from '../words.svelte';

  const TRIGGERS: Record<Trigger, Words> = {
    damaged: 'Damaged',
    dying: 'Dying',
    attacking: 'Attacking',
    killing: 'Killing',
    dead: 'Dead',
    lowHealth: 'Low health',
    burning: 'Burning',
    sleeping: 'Sleeping',
  };
  const triggers = $derived(
    Object.entries(TRIGGERS).map(([value, label]) => ({
      value,
      label: t(label),
      note: isState(value as Trigger) ? t('while it lasts') : t('once'),
    })),
  );

  const edit = (name: string, change: (reaction: Reaction) => void, gesture?: string) =>
    studio.edit((manifest) => change(manifest.reactions[name]!), gesture);

  function add(trigger: string) {
    const name = unusedName(t(TRIGGERS[trigger as Trigger]), studio.manifest!.reactions);
    studio.edit((manifest) => void (manifest.reactions[name] = { ...blank('reactions'), on: trigger as Trigger }));
    studio.select('reactions', name);
  }

  async function addSounds(name: string) {
    const picked = await pick('.ogg,.wav');
    const sounds = await Promise.all(picked.map(async (file) => [`sounds/${file.name}`, await file.bytes()] as const));
    if (!sounds.length) return;
    studio.edit((manifest, files) => {
      Object.assign(files, Object.fromEntries(sounds));
      const { play } = manifest.reactions[name]!;
      play.push(...sounds.map(([path]) => path).filter((path) => !play.includes(path)));
    });
  }

  const runs = ({ on }: Reaction) => studio.running.includes(on);
  /** What sets the reaction off, unless its name already says so. */
  const summary = (name: string, { on, tier }: Reaction) =>
    [name.toLowerCase() !== t(TRIGGERS[on]).toLowerCase() && t(TRIGGERS[on]), on === 'damaged' && tier && t(tier)].filter(Boolean).join(', ');
</script>

<Entries kind="reactions" title={t('Reactions')} empty={t('Looks and sounds that the game sets off, for example when you are hit.')}>
  {#snippet actions()}
    <Picker label={t('Add a reaction')} caption="" options={triggers} onpick={add} />
  {/snippet}

  {#snippet side(name, reaction)}
    <span class="dim">{summary(name, reaction)}</span>
    <button class="icon" title={runs(reaction) ? t('End it (Space)') : t('Try it (Space)')} aria-label={t('Try {name}', { name })} onclick={() => studio.react(reaction)}>
      <Icon name={runs(reaction) ? 'stop' : 'play'} />
    </button>
  {/snippet}

  {#snippet body(name, reaction)}
    <Row label={t('When')} path={['reactions', name, 'on']}>
      <Picker label={t('When')} value={reaction.on} options={triggers} onpick={(on) => edit(name, (r) => void (r.on = on as Trigger))} />
    </Row>
    {#if reaction.on === 'damaged'}
      <Row label={t('How hard')} path={['reactions', name, 'tier']}>
        <Choice
          label={t('How hard the hit is')}
          value={reaction.tier ?? 'any'}
          options={{ any: t('Any'), small: t('Small'), big: t('Big') }}
          onchange={(tier) => edit(name, (r) => void (r.tier = tier === 'any' ? null : tier))}
        />
      </Row>
    {/if}
    {#if !isState(reaction.on)}
      <Row label={t('Lasts')} path={['reactions', name, 'seconds']}>
        <NumberField
          label={t('Seconds')}
          value={reaction.seconds}
          step={0.05}
          range={[0, 5]}
          unit={t(' s')}
          onchange={(seconds) => edit(name, (r) => void (r.seconds = seconds), `${name} seconds`)}
        />
      </Row>
    {/if}
    <Row label={t('Preview')}>
      <button aria-pressed={studio.held === name} onclick={() => studio.hold(studio.held === name ? '' : name)}>
        <Icon name={studio.held === name ? 'eye' : 'hidden'} />{t('Keep on while editing')}
      </button>
    </Row>
    {#each reaction.play as path (path)}
      <Row label={t('Sound')} path={['reactions', name, 'play', path]}>
        <button class="sound" title={t('Listen')} onclick={() => studio.play(path)}><Icon name="sound" /><span class="cut">{path.replace('sounds/', '')}</span></button>
        <button class="icon" title={t('Remove')} aria-label={t('Remove {path}', { path })} onclick={() => edit(name, (r) => void (r.play = r.play.filter((other) => other !== path)))}>
          <Icon name="remove" />
        </button>
      </Row>
    {/each}
    <LookEditor kind="reactions" {name} look={reaction}>
      {#snippet adds()}<button onclick={() => addSounds(name)}><Icon name="plus" />{t('Sound')}</button>{/snippet}
    </LookEditor>
  {/snippet}
</Entries>

<style>
  .sound {
    flex: 1;
    min-width: 0;
    padding: 0 4px;
  }
</style>
