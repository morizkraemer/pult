import { defineConfig } from 'vitest/config';
import { svelte } from '@sveltejs/vite-plugin-svelte';

// `npm run dev` proxies the API to a pultd running on this machine.
export default defineConfig({
  plugins: [svelte()],
  server: {
    host: true,
    proxy: { '/ws': { target: 'ws://127.0.0.1:7400', ws: true } },
  },
  test: { include: ['src/**/*.test.ts'] },
});
