<script lang="ts">
  import { studio } from '../studio.svelte';
  import Row from './Row.svelte';
  import Section from './Section.svelte';
  import TextField from './TextField.svelte';
  import { t } from '../words.svelte';

  const manifest = $derived(studio.manifest!);
</script>

<Section title={t('About')}>
  {#each [['name', 'Name', 'Robin'], ['id', 'Id', 'com.example.robin'], ['version', 'Version', '1.0.0']] as const as [key, label, placeholder] (key)}
    <Row label={t(label)} path={[key]}>
      <TextField label={t(label)} {placeholder} value={manifest[key]} onchange={(value) => studio.edit((m) => void (m[key] = value), key)} />
    </Row>
  {/each}
  <Row label={t('Authors')} path={['authors']}>
    <TextField
      label={t('Authors, separated by commas')}
      placeholder={t('Names, separated by commas')}
      value={manifest.authors.join(', ')}
      onchange={(value) => studio.edit((m) => void (m.authors = value ? value.split(/,\s*/) : []), 'authors')}
    />
  </Row>
  <Row label={t('Licence')} path={['license']}>
    <TextField
      label={t('Licence')}
      placeholder="CC-BY-4.0"
      value={manifest.license}
      onchange={(value) => studio.edit((m) => void (m.license = value), 'license')}
    />
  </Row>
</Section>
