// Types of the REST API (see backend/src/library/model.rs).

export type FileKind = "model" | "cad" | "gcode" | "image" | "document"

export type Sort = "relevance" | "updated" | "created" | "name"

export interface ProjectSummary {
  id: string
  slug: string
  name: string
  description: string
  tags: string[]
  file_count: number
  formats: string[]
  cover_file_id: number | null
  created_at: string
  updated_at: string
}

export interface MeshInfo {
  triangles: number
  size_x: number
  size_y: number
  size_z: number
}

export interface FileInfo {
  id: number
  path: string
  name: string
  extension: string
  kind: FileKind
  size: number
  modified_at: string
  mesh: MeshInfo | null
  has_thumbnail: boolean
}

export interface ProjectDetail {
  id: string
  slug: string
  name: string
  description: string
  tags: string[]
  source_url: string | null
  license: string | null
  notes: string
  cover_path: string | null
  cover_file_id: number | null
  files: FileInfo[]
  created_at: string
  updated_at: string
}

export interface Page<T> {
  items: T[]
  next_cursor: string | null
  total: number
}

export interface TagCount {
  name: string
  count: number
}

export interface ScanReport {
  projects_total: number
  projects_added: number
  projects_updated: number
  projects_removed: number
  files_indexed: number
  notes_created: number
  errors: string[]
  duration_ms: number
}

export interface ServerInfo {
  version: string
  max_upload_bytes: number
  extensions: Record<FileKind, string[]>
}

export interface NewProject {
  name: string
  description?: string
  tags?: string[]
  notes?: string
  source_url?: string
  license?: string
}

export interface ProjectPatch {
  name?: string
  description?: string
  tags?: string[]
  notes?: string
  source_url?: string
  license?: string
  cover_path?: string
}
