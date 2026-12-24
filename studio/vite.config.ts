import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vite';

/** `index.html` is the website. `app.html` is the window of the desktop program, which `--mode app` builds. */
export default defineConfig(({ mode }) => ({
  base: './',
  plugins: [svelte({ configFile: false })],
  // The sample avatar lives outside this folder.
  server: { fs: { allow: ['..'] } },
  build: {
    // These know `light-dark()`. For older ones the build replaces it with something that ignores the player's choice.
    cssTarget: ['chrome123', 'edge123', 'firefox120', 'safari17.5'],
    // three.js alone is larger than the default limit.
    chunkSizeWarningLimit: 800,
    ...(mode === 'app' && { outDir: 'build/app', rollupOptions: { input: 'app.html' } }),
  },
}));
