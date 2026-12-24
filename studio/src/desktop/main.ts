import '@fontsource-variable/commissioner';
import '../theme.css';
import { mount } from 'svelte';
import { init } from '../engine';
import { chosen } from './chosen.svelte';
import { showWindow } from './computer';

// Everything else may use the engine as soon as it is imported.
await Promise.all([chosen.load(), init()]);
const { default: Window } = await import('./Window.svelte');
mount(Window, { target: document.body });
await showWindow();
