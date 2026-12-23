<script lang="ts">
  import { studio } from '../studio.svelte';
  import Row from './Row.svelte';
  import Section from './Section.svelte';
  import TextField from './TextField.svelte';

  const manifest = $derived(studio.manifest!);
</script>

<Section title="Details">
  {#each [['name', 'Name', 'Robin'], ['id', 'Id', 'com.example.robin'], ['version', 'Version', '1.0.0']] as const as [key, label, placeholder] (key)}
    <Row {label} path={[key]}>
      <TextField {label} {placeholder} value={manifest[key]} onchange={(value) => studio.edit((m) => void (m[key] = value), key)} />
    </Row>
  {/each}
  <Row label="Authors" path={['authors']}>
    <TextField
      label="Authors, separated by commas"
      placeholder="You, a friend"
      value={manifest.authors.join(', ')}
      onchange={(value) => studio.edit((m) => void (m.authors = value ? value.split(/,\s*/) : []), 'authors')}
    />
  </Row>
  <Row label="Licence" path={['license']}>
    <TextField
      label="Licence"
      placeholder="CC-BY-4.0"
      value={manifest.license}
      onchange={(value) => studio.edit((m) => void (m.license = value), 'license')}
    />
  </Row>
</Section>
