import type { Environment } from 'vitest/runtime';

/** Tests get the code that the window gets. Without this it is compiled for servers, where nothing reacts to a change. */
export default {
  name: 'window',
  viteEnvironment: 'client',
  setup(global) {
    global.self = global;
    return { teardown: () => {} };
  },
} satisfies Environment;
