import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';
import { fileURLToPath } from 'node:url';

export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: { alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) } },
  test: { css: true },
  server: {
    port: 4100,
    host: '127.0.0.1',
    // changeOrigin rewrites Host to the API's, which the server's Host check requires (ADR-0030).
    proxy: { '/api': { target: 'http://127.0.0.1:4200', changeOrigin: true } },
  },
});
