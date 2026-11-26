import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';

export default defineConfig({
  plugins: [react()],
  test: { css: true },
  server: {
    port: 4100,
    host: '127.0.0.1',
    proxy: { '/api': 'http://127.0.0.1:4200' },
  },
});
