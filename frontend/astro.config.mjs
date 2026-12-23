// @ts-check
import { defineConfig } from 'astro/config';

export default defineConfig({
  output: 'static',
  devToolbar: { enabled: false },
  // The server's Content-Security-Policy blocks inline styles, scripts, and data: fonts.
  build: { inlineStylesheets: 'never' },
  vite: {
    build: { assetsInlineLimit: 0 },
    server: {
      proxy: {
        '/api': process.env.BACKEND_URL ?? 'http://127.0.0.1:8080',
      },
    },
  },
});
