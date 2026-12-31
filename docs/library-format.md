# Library format

The library is a folder that holds one folder per project. libr3d reads and
writes these folders directly: you can browse them, back them up, put them under
version control or sync them like any other files. The SQLite database in
`.libr3d/` is only an index; delete it and the next scan rebuilds it.

```text
library/
├── v8-engine/                  a project
│   ├── note.md                 metadata and notes
│   ├── models/                 meshes
│   ├── cad/                    CAD sources
│   ├── gcode/                  sliced files
│   ├── images/                 pictures
│   └── docs/                   PDF, text...
├── planetary-gearbox/
├── .libr3d/                    index (libr3d.db) and thumbnail cache
└── .trash/                     deleted projects and files
```

## Projects

- A project is a direct sub-folder of the library. Its name is the **slug** of
  the project: it appears in URLs and identifies the project in the API and
  MCP tools.
- Projects created by libr3d get a slug made from their name: lowercase ASCII
  letters, digits and dashes (`Moteur V8` → `moteur-v8`, `引擎支架` →
  `yin-qing-zhi-jia`). A number is appended when the slug is taken.
- Renaming a project changes the `name` in `note.md`, not the folder.
- Entries whose name starts with a dot are ignored, as are symbolic links.

## note.md

Every project has a `note.md` file at its root: YAML front matter followed by
Markdown notes.

```markdown
---
id: 0196f4d2-8a2c-7c4e-9a51-5f0e7f3c2b1a
name: V8 engine
description: Working scale model of a V8 engine
tags:
  - car
  - engine
source: https://www.printables.com/model/123456
license: CC-BY-4.0
cover: images/photo.jpg
created: 2026-03-14T10:00:00Z
updated: 2026-03-15T18:30:00Z
---

## Print settings

| Setting      | Value     |
| ------------ | --------- |
| Printer      | Prusa MK4 |
| Material     | PLA       |
| Layer height | 0.2 mm    |

## Notes

Print the pistons upright.
```

| Field         | Description                                                                 |
| ------------- | --------------------------------------------------------------------------- |
| `id`          | Stable identifier (UUID v7). Added when missing.                            |
| `name`        | Display name. Defaults to the folder name, humanized (`v8-engine` → `V8 engine`). |
| `description` | One line summary.                                                           |
| `tags`        | List of tags, or a comma separated string.                                  |
| `source`      | Where the model comes from (an URL).                                        |
| `license`     | License of the model, e.g. `CC-BY-4.0`.                                     |
| `cover`       | Path of the file used as cover picture, relative to the project folder.     |
| `created`     | Creation date: RFC 3339, `YYYY-MM-DD HH:MM:SS` or `YYYY-MM-DD`. Added when missing. |
| `updated`     | Last change made through libr3d.                                            |

- Other fields are kept as they are, so other tools can add their own.
- A file without front matter is accepted: all of it becomes the notes.
- When a scan finds a folder without `note.md`, it creates one with a template.
  When `note.md` lacks an `id`, a `name` or a `created` date, they are added.
- A `note.md` with invalid YAML is **never rewritten**: the project is indexed
  with its folder name and its content as notes, and the scan reports the
  error. Fix the file and rescan.
- When a project folder is copied, the copy keeps the `id` of the original;
  the next scan gives it a new one.

### Tags

Tags are normalized: lowercase, spaces replaced by dashes, without `#`, `,`,
`|`, `"` or `:`, at most 48 characters. `Race Car` becomes `race-car`. Accents
and other scripts are kept (`mécanique`, `汽车`), but searches ignore accents.

## Files

Files added through the web interface, the REST API or MCP are:

1. **renamed**: the name is slugified and the extension lowercased
   (`Engine Block (v2).STL` → `engine-block-v2.stl`);
2. **stored in the folder of their kind** (`models/`, `cad/`, `gcode/`,
   `images/` or `docs/`);
3. **numbered** when a file with that name exists (`engine-block-2.stl`),
   unless overwriting was asked: the previous file then goes to the trash.

Files you copy into a project yourself stay where you put them, in any
sub-folder (up to 8 levels deep). Files with other extensions are ignored.

### Accepted files

| Kind     | Folder    | Extensions |
| -------- | --------- | ---------- |
| Model    | `models/` | stl, 3mf, obj, ply, amf, glb, gltf, off |
| CAD      | `cad/`    | scad, step, stp, iges, igs, brep, brp, f3d, f3z, fcstd, fcstd1, sldprt, sldasm, slddrw, ipt, iam, x_t, x_b, sat, 3dm, skp, blend, dwg, dxf, svg, fcmacro, shapr, onshape, 123dx, catpart, catproduct, prt, asm, par, psm |
| G-code   | `gcode/`  | gcode, gco, g, bgcode, ufp, ctb, cbddlp, photon, pwmo, pwmx, pwma, pws, pw0, pwx, sl1, sl1s, goo, prz, jxs, zcode |
| Picture  | `images/` | png, jpg, jpeg, webp, gif |
| Document | `docs/`   | pdf, md, txt, ini, json |

`GET /api/info` returns the current list.

### Previews

| Format                                | Web interface              | Thumbnail and `get_preview` |
| ------------------------------------- | -------------------------- | --------------------------- |
| stl, 3mf, obj                         | 3D viewer, dimensions      | rendered by the server      |
| ply, amf, glb, gltf                   | 3D viewer                  | —                           |
| step, stp, iges, igs, brep, brp       | 3D viewer (OpenCascade)    | —                           |
| gcode, gco, g                         | toolpaths in the 3D viewer | —                           |
| png, jpg, jpeg, webp, gif, svg        | picture                    | resized picture (not svg)   |
| pdf                                   | browser PDF viewer         | —                           |
| scad, md, txt, json, ini, dxf, fcmacro | text (Markdown rendered)  | —                           |

The server computes the triangle count and the bounding box (in millimetres) of
STL, OBJ and 3MF files; 3MF build transforms, components and units are
applied.

### Cover

The cover of a project is, in this order: the `cover` file of `note.md` when it
has a thumbnail, the first picture, then the first STL, OBJ or 3MF model.

## Trash

Deleting a project or a file moves it to `.trash/`, under a name prefixed with
the date (`20260315-183000-v8-engine`). Empty the folder by hand when you want
the space back.

## Index

The index lives in `.libr3d/libr3d.db` (or in `--data-dir`). It is updated
when libr3d changes a project, and by scans: at startup, from the menu of the
web interface, with `libr3d scan` or with the `rescan_library` MCP tool. A
scan only re-reads projects whose files or `note.md` changed. Schema changes
are applied automatically by migrations at startup.
