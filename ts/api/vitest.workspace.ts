import { fileURLToPath } from 'node:url';

import { defineWorkspace } from 'vitest/config';

// what a compiled module imports, from source: the tests run before a build
const alias = { '@evinvest/api/runtime': fileURLToPath(new URL('./src/runtime.ts', import.meta.url)) };

export default defineWorkspace([
  {
    test: { name: 'node', environment: 'node', include: ['test/**/*.node.test.ts'], globals: true },
    resolve: { alias },
  },
  {
    test: { name: 'react', environment: 'jsdom', include: ['test/**/*.react.test.tsx'], globals: true, setupFiles: ['./test/setup.ts'] },
    esbuild: { jsx: 'automatic' },
    resolve: { alias },
  },
]);
