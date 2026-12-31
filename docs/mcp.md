# MCP server

libr3d includes a [Model Context Protocol](https://modelcontextprotocol.io)
server, so that AI assistants (Claude, and any other MCP client) can search the
library, read projects and files, create projects and upload files.

## Connecting a client

### Streamable HTTP

`libr3d serve` answers MCP requests at `/mcp`, next to the web interface. The
endpoint is stateless and replies with JSON.

```sh
# Claude Code
claude mcp add --transport http libr3d http://localhost:8080/mcp \
  --header "Authorization: Bearer $LIBR3D_MCP_TOKEN"
```

Other clients take the same URL and header in their configuration. The menu of
the web interface (**Connect an AI assistant**) shows the URL of your server.

### stdio

For a client that starts its servers itself on the same machine:

```json
{
  "mcpServers": {
    "libr3d": {
      "command": "/usr/local/bin/libr3d",
      "args": ["--library", "/path/to/library", "mcp"]
    }
  }
}
```

`libr3d mcp` scans the library, then speaks MCP on stdin and stdout (logs go to
stderr). It can run next to `libr3d serve` on the same library.

## Security

- **Token.** When `LIBR3D_MCP_TOKEN` (or `--mcp-token`) is set, every request
  to `/mcp` must carry `Authorization: Bearer <token>`. Set one whenever the
  server is reachable from other machines; libr3d warns at startup when it
  listens on a public address without a token.
- **Host check.** To block [DNS rebinding][rebinding] attacks from web pages,
  `/mcp` only accepts requests whose `Host` header is `localhost`, `127.0.0.1`
  or `::1`. List the names you use to reach the server in
  `LIBR3D_ALLOWED_HOSTS` (`libr3d.example.com,libr3d.example.net`), or `*` to accept
  any name. The Docker image sets `*` because the host name of a container is
  not known in advance: protect it with a token.
- The tools can only reach files inside project folders: paths with `..`,
  absolute paths and hidden files are refused.
- `update_project` can replace the notes and tags of a project, and it is
  annotated as destructive so that clients ask for confirmation. Nothing can
  be deleted through MCP: a file replaced by `upload_file` with `overwrite`
  goes to the trash of the library.
- `libr3d mcp` (stdio) has the same access as the user who runs it.

## Tools

| Tool             | Description |
| ---------------- | ----------- |
| `search_projects` | Searches the library with the [search syntax](search.md). Parameters: `query`, `limit` (1–100, default 20), `cursor`, `sort` (`relevance`, `updated`, `created`, `name`). Returns a page of projects and `next_cursor`. |
| `get_project`    | Returns a project: `note.md` fields, Markdown notes, and its files (path, kind, size, triangle count and dimensions in millimetres for meshes). Parameter: `project` (slug or id). |
| `create_project` | Creates a project folder and its `note.md`. Parameters: `name`, `description`, `tags`, `notes`, `source_url`, `license`. Returns the project and its slug. |
| `update_project` | Changes `note.md`: `name`, `description`, `tags` (replace) or `add_tags` / `remove_tags`, `notes` (replace) or `append_notes`, `source_url`, `license`, `cover_path`. An empty string clears a field. |
| `upload_file`    | Adds a file to a project: `project`, `file_name` (with its extension), `content` (base64), `overwrite`. The file is renamed and stored in the folder of its kind, see [library format](library-format.md#files). |
| `get_file`       | Reads a file: `project` and `path` (as listed by `get_project`). Text formats (OpenSCAD, G-code, OBJ, ASCII STL, Markdown…) come back as text, others as a base64 blob, up to 25 MB. |
| `get_preview`    | Returns a picture of a project cover, or of a file (`path`): STL, OBJ and 3MF models are rendered, pictures are resized. Lets the assistant see a model. |
| `list_tags`      | Tags of the library with their project counts. Parameters: `prefix`, `limit`. |
| `rescan_library` | Indexes projects and files added or changed outside of libr3d. |

Errors caused by the arguments (unknown project, unsupported file type, file
too large…) are returned as tool results with `isError: true` and a JSON body
`{"error": {"code": "...", "message": "..."}}`, so that the model can correct
its call. The codes are the same as the REST API: `not_found`, `bad_request`,
`unsupported_file_type`, `payload_too_large`, `internal`.

## Example session

> **You:** Find my car projects that have an engine, and show me the main part.
>
> The assistant calls `search_projects` with `tags:car,engine`, then
> `get_project` on the best match and `get_preview` on its main STL file.

> **You:** Here is a STEP file of a new bracket, add it to a project called
> "Shelf brackets" tagged home and workshop.
>
> The assistant calls `create_project`, then `upload_file` with the file in
> base64; the file lands in `shelf-brackets/cad/`.

[rebinding]: https://en.wikipedia.org/wiki/DNS_rebinding
