import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

const service = `http://127.0.0.1:${process.env.OWO_GIT_AGENT_PORT ?? 7421}`;

export default defineConfig({
  plugins: [react()],
  build: { target: 'es2023' },
  server: {
    port: 5421,
    strictPort: true,
    proxy: {
      // The service only answers requests that come from its own address.
      '/api': { target: service, changeOrigin: true, headers: { origin: service } },
    },
  },
  test: { include: ['tests/**/*.test.ts'] },
});
