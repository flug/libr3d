-- Initial schema.
--
-- The filesystem is the source of truth: every project is a folder holding a
-- `note.md` file and its CAD / 3D printing files. This database is an index
-- of that folder and can be rebuilt at any time with `libr3d scan`.
-- Timestamps are stored as Unix milliseconds (UTC).

CREATE TABLE projects (
    id          INTEGER PRIMARY KEY,
    uid         TEXT    NOT NULL UNIQUE,          -- stable id stored in note.md
    slug        TEXT    NOT NULL UNIQUE,          -- folder name inside the library
    name        TEXT    NOT NULL,
    description TEXT    NOT NULL DEFAULT '',
    notes       TEXT    NOT NULL DEFAULT '',      -- markdown body of note.md
    source_url  TEXT,
    license     TEXT,
    cover_path  TEXT,                             -- optional file chosen as cover
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    indexed_at  INTEGER NOT NULL,
    fingerprint TEXT    NOT NULL DEFAULT ''       -- hash of note.md + file list, skips unchanged projects
);

CREATE INDEX projects_updated_at ON projects (updated_at DESC, id DESC);
CREATE INDEX projects_created_at ON projects (created_at DESC, id DESC);
CREATE INDEX projects_name ON projects (name COLLATE NOCASE, id);

CREATE TABLE tags (
    id   INTEGER PRIMARY KEY,
    name TEXT NOT NULL,                           -- display form, e.g. "véhicule"
    key  TEXT NOT NULL UNIQUE                     -- folded form used to match, e.g. "vehicule"
);

CREATE TABLE project_tags (
    project_id INTEGER NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    tag_id     INTEGER NOT NULL REFERENCES tags (id) ON DELETE CASCADE,
    position   INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (project_id, tag_id)
) WITHOUT ROWID;

CREATE INDEX project_tags_tag ON project_tags (tag_id, project_id);

CREATE TABLE files (
    id          INTEGER PRIMARY KEY,
    project_id  INTEGER NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    path        TEXT    NOT NULL,                 -- relative to the project folder, '/' separated
    name        TEXT    NOT NULL,
    extension   TEXT    NOT NULL,                 -- lowercase, without the dot
    kind        TEXT    NOT NULL,                 -- model | cad | gcode | image | document
    size        INTEGER NOT NULL,
    modified_at INTEGER NOT NULL,
    triangles   INTEGER,                          -- mesh statistics, when the format is supported
    size_x      REAL,
    size_y      REAL,
    size_z      REAL,
    UNIQUE (project_id, path)
);

CREATE INDEX files_extension ON files (extension, project_id);
CREATE INDEX files_kind ON files (kind, project_id);

-- Full-text index, one row per project (rowid = projects.id).
-- CJK text is indexed one character per token (see src/text.rs).
CREATE VIRTUAL TABLE projects_fts USING fts5 (
    name,
    tags,
    description,
    files,
    notes,
    tokenize = 'unicode61 remove_diacritics 2',
    prefix = '2 3'
);

-- Vocabulary of the index, used to expand search terms with typo tolerance.
CREATE VIRTUAL TABLE projects_fts_vocab USING fts5vocab (projects_fts, 'row');
