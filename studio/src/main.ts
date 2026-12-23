import '@fontsource-variable/commissioner';
import './theme.css';
import { mount } from 'svelte';
import { init } from './engine';

// Everything else may use the engine as soon as it is imported.
await init();
const { default: App } = await import('./ui/App.svelte');
mount(App, { target: document.body });
