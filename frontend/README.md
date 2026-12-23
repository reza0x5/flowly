# Flowly frontend

Static Astro pages with plain TypeScript. Needs the backend running; the dev
server proxies `/api` to `BACKEND_URL` (default `http://127.0.0.1:8080`).

```sh
npm install
npm run dev     # http://localhost:4321
npm run check   # types
npm test        # formatting and balance helpers
npm run build
```
