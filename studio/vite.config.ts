import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';

/** The pages of the desktop program. Its WebView2 is as new as Edge. */
export default defineConfig({
  base: './',
  plugins: [svelte({ configFile: false })],
  server: { port: 5199, strictPort: true },
  test: { environment: './test/window.ts' },
  build: {
    outDir: 'build/app',
    // It knows `light-dark()`. For older ones the build replaces it with something that ignores the player's choice.
    cssTarget: 'edge123',
    // three.js alone is larger than the default limit.
    chunkSizeWarningLimit: 800,
  },
});
