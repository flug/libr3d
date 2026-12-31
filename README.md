# libr3d

A self-hosted library for your 3D printing projects, with a built-in
[MCP](https://modelcontextprotocol.io) server so that AI assistants can search
it, read it and add to it.

libr3d keeps each project in a plain folder with a `note.md` file, indexes
everything in SQLite, and gives you a fast web interface with fuzzy search, tags
and 3D previews of your models.

![Project page with the 3D viewer](docs/images/project.png)

## Features

- **Plain folders.** One folder per project, a `note.md` file (YAML front matter
  + Markdown notes) and your files sorted in `models/`, `cad/`, `gcode/`,
  `images/` and `docs/`. The folders are the source of truth: the SQLite
  database is an index that can be rebuilt at any time.
- **3D previews** in the browser for STL, 3MF, OBJ, PLY, AMF, glTF and G-code,
  and for STEP, IGES and BREP CAD files (converted with OpenCascade compiled to
  WebAssembly). Thumbnails of meshes are rendered by the server.
- **Search** at the top of every page: typo tolerant, accent insensitive,
  works with Chinese, and with filters such as `tags:car,engine` or `ext:stl`.
  Results load as you scroll.
- **Tags** with autocompletion, popular tags and one-click filtering.
- **MCP server** (Streamable HTTP and stdio): search projects, read notes and
  files, create projects, upload files, render previews.
- **Many formats**: meshes (stl, 3mf, obj, ply, amf, glb, gltf, off), CAD
  (scad, step, iges, brep, f3d, fcstd, sldprt, ipt, 3dm, skp, blend, dxf,
  svg…), sliced files (gcode, bgcode, ufp, ctb, sl1, pwmx…), pictures, PDF and
  text. See the [full list](docs/library-format.md#accepted-files).
- **English, French and Chinese** interface, light and dark themes.
- A single binary (the web interface is embedded) or a Docker image.

## Quick start

### Docker

Images for `linux/amd64` and `linux/arm64` are published to the GitHub
Container Registry by the [Docker workflow](.github/workflows/docker.yml).

```sh
docker run -d --name libr3d -p 8080:8080 \
  -v libr3d:/library \
  -e LIBR3D_MCP_TOKEN=change-me \
  ghcr.io/flug/libr3d:latest
```

Open <http://localhost:8080>. To keep the projects in a folder of the host,
mount it instead of the volume:

```sh
mkdir -p library
docker run -d -p 8080:8080 -v "$PWD/library:/library" ghcr.io/flug/libr3d:latest
```

The container starts as root and libr3d switches at once to the owner of the
mounted folder (uid 65532 for a new volume), so the files it creates belong to
that user. Set `PUID` and `PGID` to run as another user, or use `--user` to
skip the switch. Create the folder before the first start: a folder created by
Docker belongs to root, and libr3d then stays root.

A [`compose.yaml`](compose.yaml) example is included.

### Binary

Each [release](https://github.com/flug/libr3d/releases) has a single binary,
with the web interface built in, for Linux (static, x86_64 and arm64), macOS
and Windows:

```sh
tar xzf libr3d-v*-x86_64-unknown-linux-musl.tar.gz
./libr3d-v*/libr3d --library ~/3d-library serve
```

The binaries are not signed: on macOS, run `xattr -d com.apple.quarantine
libr3d` once.

### From source

Requirements: Rust 1.94 or later and Node.js 22.12 or later.

```sh
git clone https://github.com/flug/libr3d.git && cd libr3d
make build                      # builds the web interface, then the server
./target/release/libr3d --library ~/3d-library serve
```

The server listens on <http://127.0.0.1:8080>. Copy existing project folders
into the library and they are indexed at startup (or with **Rescan library**
in the menu).

## Search syntax

| Query                  | Finds projects…                              |
| ---------------------- | -------------------------------------------- |
| `v8 engine`            | matching all the words (typos are tolerated) |
| `"v8 engine"`          | containing the exact phrase                  |
| `tags:car,engine`      | tagged `car` **and** `engine`                |
| `tags:car\|truck`      | tagged `car` **or** `truck`                  |
| `#car`                 | tagged `car` (same as `tags:car`)            |
| `-tags:wip`, `-#wip`   | not tagged `wip`                             |
| `ext:stl,3mf`          | with STL or 3MF files (`format:` also works) |
| `gearbox tags:printed` | everything combines                          |

Words match the name, tags, description, file names and notes of a project,
with the name weighing the most. Tag values ignore case and accents
(`tags:mecanique` finds `mécanique`). More in [docs/search.md](docs/search.md).

## MCP

libr3d serves MCP over Streamable HTTP at `/mcp`. With Claude Code:

```sh
claude mcp add --transport http libr3d http://localhost:8080/mcp \
  --header "Authorization: Bearer change-me"
```

Or start it over stdio for a local client:

```json
{
  "mcpServers": {
    "libr3d": { "command": "libr3d", "args": ["--library", "/path/to/library", "mcp"] }
  }
}
```

Tools: `search_projects`, `get_project`, `create_project`, `update_project`,
`upload_file`, `get_file`, `get_preview`, `list_tags`, `rescan_library`. See
[docs/mcp.md](docs/mcp.md) for the details and the security model.

## Configuration

Every option can be given on the command line or as an environment variable.

| Option              | Variable                | Default          | Description                                                     |
| ------------------- | ----------------------- | ---------------- | --------------------------------------------------------------- |
| `--library`         | `LIBR3D_LIBRARY`        | `./library`      | Folder holding the projects                                     |
| `--data-dir`        | `LIBR3D_DATA_DIR`       | `<library>/.libr3d` | Database and thumbnail cache                                 |
| `--max-upload-mb`   | `LIBR3D_MAX_UPLOAD_MB`  | `1024`           | Largest accepted upload                                         |
| `serve --bind`      | `LIBR3D_BIND`           | `127.0.0.1:8080` | Address of the web server                                       |
| `serve --mcp-token` | `LIBR3D_MCP_TOKEN`      | none             | Bearer token required on `/mcp`                                 |
| `serve --allowed-hosts` | `LIBR3D_ALLOWED_HOSTS` | loopback only | Host names accepted on `/mcp` (comma separated, `*` for any) |
| `serve --no-scan`   | `LIBR3D_NO_SCAN`        | `false`          | Skip the library scan at startup                                |
|                     | `PUID`, `PGID`          | owner of the library | User and group to switch to when started as root            |
| —                   | `RUST_LOG`              | `info`           | Log filter, e.g. `libr3d=debug`                                 |

Commands: `libr3d serve` (web interface, REST API and MCP over HTTP),
`libr3d scan` (index the library and exit), `libr3d mcp` (MCP over stdio).

The web interface and the REST API have no authentication: keep libr3d on a
trusted network or behind a reverse proxy that adds one.

## Library format

```text
library/
├── v8-engine/
│   ├── note.md
│   ├── models/engine-block.stl
│   ├── cad/engine-block.step
│   ├── gcode/engine-block-0.2mm-pla.gcode
│   ├── images/photo.jpg
│   └── docs/assembly.pdf
├── .libr3d/        index database and thumbnails (rebuilt when deleted)
└── .trash/         deleted projects and files
```

```markdown
---
id: 0196f4d2-8a2c-7c4e-9a51-5f0e7f3c2b1a
name: V8 engine
description: Working scale model of a V8 engine
tags: [car, engine]
source: https://www.printables.com/model/…
license: CC-BY-4.0
cover: images/photo.jpg
created: 2026-03-14T10:00:00Z
updated: 2026-03-15T18:30:00Z
---

## Print settings
…
```

Folders without a `note.md` get one when they are scanned. The complete
specification is in [docs/library-format.md](docs/library-format.md).

## Development

```sh
make dev        # Rust server on :8080 and Vite on :5173 (proxying /api and /mcp)
make test       # cargo test and vitest
make lint       # rustfmt, clippy, oxlint, prettier, tsc
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for the project layout and conventions.

## License

[MIT](LICENSE)
