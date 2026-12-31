# Contributing to libr3d

Thanks for your interest! Bug reports, ideas and pull requests are welcome.
Everything in the repository (code, comments, commit messages, docs) is written
in English. The interface is translated into English, French and Chinese.

## Setup

You need Rust 1.94 or later and Node.js 22.12 or later.

```sh
make install    # frontend dependencies
make dev        # Rust server on :8080, Vite on http://localhost:5173
```

The Vite dev server proxies `/api` and `/mcp` to the Rust server (set
`LIBR3D_BACKEND` to use another address). `make dev` uses `./library` as the
library; `make dev LIBRARY=~/my-library` picks another one.

Before opening a pull request:

```sh
make lint
make test
```

CI runs the same checks, and builds the Docker image.

## Layout

```text
backend/                    Rust crate (binary and library)
├── migrations/             SQLite migrations, applied at startup
├── src/
│   ├── main.rs             command line: serve, scan, mcp
│   ├── server.rs           HTTP router, MCP endpoint, token and host checks
│   ├── api.rs              REST API under /api
│   ├── web.rs              embedded web interface (frontend/dist)
│   ├── mcp.rs              MCP tools (rmcp)
│   ├── library/            projects on disk: note.md, files, indexing
│   ├── search/             query syntax, typo tolerance, FTS5 queries
│   ├── mesh/               STL, OBJ, 3MF parsers and thumbnail renderer
│   └── text.rs             slugs, tags, Unicode folding
└── tests/                  API and MCP integration tests
frontend/                   React interface (Vite, TypeScript)
├── src/components/         application components
├── src/components/ui/      shadcn/ui components (generated, see below)
├── src/components/viewer/  three.js viewer and the OpenCascade worker
├── src/i18n/locales/       translations
├── src/lib/                API client, search syntax, formatting
└── src/pages/              routes
docs/                       user documentation
```

## Backend

- The project folders are the source of truth; the database is an index that
  must always be rebuildable with a scan. Never store information only in
  SQLite.
- Writes to a project go through `Library`, which serializes them and
  re-indexes the project.
- Schema changes are new files in `backend/migrations/` (never edit a
  migration that was released). Bump `INDEX_VERSION` in
  `backend/src/library/mod.rs` when the indexed data changes, so that every
  project is re-indexed.
- Errors returned to clients use the stable codes of `Error::code()`; the
  frontend translates them.
- Code is formatted with `cargo fmt` and must pass `cargo clippy -- -D warnings`.

## Frontend

- Components come from [shadcn/ui](https://ui.shadcn.com) (style `radix-nova`).
  Add new ones with `npx shadcn@latest add <component>` in `frontend/`; the
  files in `src/components/ui/` are generated and are neither linted nor
  formatted.
- Server state goes through TanStack Query; the search query lives in the URL.
- Large dependencies are loaded on demand (the 3D viewer, the Markdown
  renderer, OpenCascade): keep the initial bundle small.
- Code is formatted with Prettier and linted with oxlint.

## Translations

Translations live in `frontend/src/i18n/locales/{en,fr,zh}.json`. When you add
a message, add it to every file. Plurals use the
[i18next suffixes](https://www.i18next.com/translation-function/plurals):
English needs `_one` and `_other`, French `_one`, `_many` and `_other`,
Chinese `_other` only. A test checks that every locale has the same keys,
plural forms and placeholders.

To add a language, create its JSON file and register it in
`frontend/src/i18n/index.ts`.

## Releases

1. Set the new version in `backend/Cargo.toml` and `frontend/package.json`,
   then run `cargo check` to update `Cargo.lock`.
2. Commit, then push a tag: `git tag v0.2.0 && git push origin v0.2.0`.

The Release workflow checks that the tag matches the version, builds the
binaries and publishes them in a GitHub release with their checksums. The
Docker workflow publishes `ghcr.io/flug/libr3d:0.2.0` and `:0.2` for amd64 and
arm64. Every push to `trunk` updates `:latest`.

Run the Release workflow by hand (Actions tab) to check the builds without
publishing anything.
