import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vite';

export default defineConfig({
  base: './',
  plugins: [svelte({ configFile: false })],
  // The sample avatar lives outside this folder.
  server: { fs: { allow: ['..'] } },
  // three.js alone is larger than the default limit.
  build: { chunkSizeWarningLimit: 800 },
});
