# Search

The search bar at the top of the web interface, `GET /api/projects?q=…` and
the `search_projects` MCP tool all use the same syntax and the same engine.

## Syntax

| Query                       | Finds projects…                                     |
| --------------------------- | --------------------------------------------------- |
| `v8 engine`                 | matching every word                                 |
| `"v8 engine"`               | containing the exact phrase                         |
| `tags:car,engine`           | tagged `car` **and** `engine`                       |
| `tags:car\|truck`           | tagged `car` **or** `truck`                         |
| `tags:car,engine\|motor`    | tagged `car`, and `engine` or `motor`               |
| `tags:"race car"`           | tagged `race-car` (quotes allow spaces)             |
| `#car`                      | tagged `car`, same as `tags:car`                    |
| `-tags:wip`, `-#wip`        | not tagged `wip`                                    |
| `ext:stl,3mf`               | with at least one STL or 3MF file                   |
| `gearbox tags:printed -#wip`| every part combines with AND                        |

`tag:` can be used for `tags:`, `-tag:` for `-tags:`, and `format:` for `ext:`.
Tag values are normalized like tags (see
[library format](library-format.md#tags)) and compared without accents:
`tags:mecanique` finds `mécanique`.

An empty query lists every project, most recently updated first.

## Free text

Words are matched against, by decreasing weight: the project name, its tags,
its description, its file names and its notes. Results are sorted by relevance
unless another order is chosen.

- **Accents and case** are ignored: `moteur electrique` finds
  `Moteur électrique`.
- **Prefixes** match: `gear` finds `gearbox`.
- **Typos** are tolerated, with a [Damerau-Levenshtein][dl] distance that
  depends on the length of the word: none up to 3 letters, 1 from 4 to 7
  letters, 2 from 8 letters. `motuer` finds `moteur`, `gerabox` finds
  `gearbox`. A word that is still being typed also tolerates a typo
  (`moteru` finds `moteurs`).
- **Chinese, Japanese and Korean** text is matched character by character, as
  a phrase: `发动机` finds `汽车发动机支架`.

Typo tolerance uses the vocabulary of the library: each word is expanded to
the indexed words close to it, then the query runs on the SQLite
[FTS5][fts5] full-text index.

## Sorting and pagination

`sort` can be `relevance` (default when there is free text), `updated`
(default otherwise), `created` or `name`.

Results come in pages (24 by default, 100 at most). Each page has a
`next_cursor`; pass it as `cursor` to get the next page. The web interface
loads the next page when you scroll near the end of the list.

```sh
curl 'http://localhost:8080/api/projects?q=tags:car,engine&limit=24'
```

```json
{
  "items": [{ "slug": "v8-engine", "name": "V8 engine", "tags": ["car", "engine"], "...": "..." }],
  "next_cursor": "24",
  "total": 31
}
```

[dl]: https://en.wikipedia.org/wiki/Damerau%E2%80%93Levenshtein_distance
[fts5]: https://www.sqlite.org/fts5.html
