// @ts-check
import { defineConfig } from 'astro/config';

export default defineConfig({
  output: 'static',
  devToolbar: { enabled: false },
  vite: {
    server: {
      proxy: {
        '/api': process.env.BACKEND_URL ?? 'http://127.0.0.1:8080',
      },
    },
  },
});
