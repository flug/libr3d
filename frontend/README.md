# libr3d web interface

React 19 + TypeScript + Vite single-page app, styled with Tailwind CSS and
shadcn/ui. The production build (`dist/`) is embedded in the `libr3d` binary.

```sh
npm install
npm run dev        # http://localhost:5173, proxies /api and /mcp to :8080
npm test           # Vitest
npm run lint       # oxlint
npm run typecheck  # tsc -b
npm run build      # production build in dist/
```

Set `LIBR3D_BACKEND` to proxy to another server. See the
[contributing guide](../CONTRIBUTING.md) for the project layout.
