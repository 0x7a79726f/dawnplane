# Dawnplane Web

Lightweight, self-hostable multi-agent orchestration platform.

Run `npm ci` and `npm run dev` with the Dawnplane server running. Vite proxies
`/api` to `http://127.0.0.1:3000` by default; set `DAWNPLANE_API_TARGET` to use a
different address.

`npm run build` type-checks the app and writes `dist/`. In production, serve
`dist/` and reverse-proxy `/api` to Dawnplane on the same origin. Serve
`index.html` for frontend routes so bookmarked workspace URLs work.
