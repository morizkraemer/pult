import { defineConfig } from 'vitest/config';
import { svelte } from '@sveltejs/vite-plugin-svelte';

// `npm run dev` proxies the API to a pultd running on this machine.
export default defineConfig({
  plugins: [svelte()],
  server: {
    host: true,
    // The Help window reads the manual from ../docs/manual.
    fs: { allow: ['..'] },
    proxy: { '/ws': { target: 'ws://127.0.0.1:7400', ws: true }, '/frames': { target: 'ws://127.0.0.1:7400', ws: true }, '/decks': 'http://127.0.0.1:7400', '/fixture-body': 'http://127.0.0.1:7400' },
  },
  test: { include: ['src/**/*.test.ts'], setupFiles: ['src/lib/testSetup.ts'] },
});
