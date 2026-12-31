import type {
  FileInfo,
  NewProject,
  Page,
  ProjectDetail,
  ProjectPatch,
  ProjectSummary,
  ScanReport,
  ServerInfo,
  Sort,
  TagCount,
} from "@/lib/types"

/** Error returned by the API: `code` is stable and used for translations. */
export class ApiError extends Error {
  readonly status: number
  readonly code: string

  constructor(status: number, code: string, message: string) {
    super(message)
    this.name = "ApiError"
    this.status = status
    this.code = code
  }
}

async function parseError(response: Response): Promise<ApiError> {
  try {
    const body = await response.json()
    if (body?.error?.code) {
      return new ApiError(response.status, body.error.code, body.error.message ?? response.statusText)
    }
  } catch {
    // Not JSON: fall through.
  }
  return new ApiError(
    response.status,
    response.status === 413 ? "payload_too_large" : "http_error",
    response.statusText,
  )
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const headers = new Headers(init?.headers)
  if (init?.body && typeof init.body === "string") {
    headers.set("Content-Type", "application/json")
  }
  const response = await fetch(`/api${path}`, { ...init, headers })
  if (!response.ok) {
    throw await parseError(response)
  }
  if (response.status === 204) {
    return undefined as T
  }
  return (await response.json()) as T
}

const segment = encodeURIComponent

export interface SearchParams {
  q?: string
  sort?: Sort
  cursor?: string | null
  limit?: number
}

export const api = {
  info: () => request<ServerInfo>("/info"),

  searchProjects: ({ q = "", sort, cursor, limit }: SearchParams = {}, signal?: AbortSignal) => {
    const params = new URLSearchParams()
    if (q) params.set("q", q)
    if (sort) params.set("sort", sort)
    if (cursor) params.set("cursor", cursor)
    if (limit) params.set("limit", String(limit))
    const query = params.toString()
    return request<Page<ProjectSummary>>(`/projects${query ? `?${query}` : ""}`, { signal })
  },

  project: (slug: string) => request<ProjectDetail>(`/projects/${segment(slug)}`),

  createProject: (input: NewProject) =>
    request<ProjectDetail>("/projects", { method: "POST", body: JSON.stringify(input) }),

  updateProject: (slug: string, patch: ProjectPatch) =>
    request<ProjectDetail>(`/projects/${segment(slug)}`, { method: "PATCH", body: JSON.stringify(patch) }),

  deleteProject: (slug: string) => request<void>(`/projects/${segment(slug)}`, { method: "DELETE" }),

  deleteFile: (id: number) => request<void>(`/files/${id}`, { method: "DELETE" }),

  tags: (prefix = "", limit = 50, signal?: AbortSignal) => {
    const params = new URLSearchParams({ limit: String(limit) })
    if (prefix) params.set("q", prefix)
    return request<TagCount[]>(`/tags?${params}`, { signal })
  },

  scan: () => request<ScanReport>("/library/scan", { method: "POST" }),
}

export const fileUrls = {
  content: (id: number) => `/api/files/${id}/content`,
  download: (id: number) => `/api/files/${id}/content?download=true`,
  thumbnail: (id: number) => `/api/files/${id}/thumbnail`,
}

/**
 * Uploads files with progress reporting (fetch has no upload progress).
 * Resolves with the stored files.
 */
export function uploadFiles(slug: string, files: File[], onProgress?: (fraction: number) => void): Promise<FileInfo[]> {
  return new Promise((resolve, reject) => {
    const form = new FormData()
    for (const file of files) {
      form.append("file", file, file.name)
    }
    const xhr = new XMLHttpRequest()
    xhr.open("POST", `/api/projects/${segment(slug)}/files`)
    xhr.responseType = "json"
    xhr.upload.onprogress = (event) => {
      if (event.lengthComputable) onProgress?.(event.loaded / event.total)
    }
    xhr.onload = () => {
      if (xhr.status >= 200 && xhr.status < 300) {
        resolve(xhr.response as FileInfo[])
      } else {
        const error = xhr.response?.error
        const code = error?.code ?? (xhr.status === 413 ? "payload_too_large" : "http_error")
        reject(new ApiError(xhr.status, code, error?.message ?? xhr.statusText))
      }
    }
    xhr.onerror = () => reject(new ApiError(0, "network_error", "network error"))
    xhr.send(form)
  })
}

/** Downloads a file into memory, reporting progress when the size is known. */
export async function fetchFile(
  id: number,
  onProgress?: (fraction: number) => void,
  signal?: AbortSignal,
): Promise<ArrayBuffer> {
  const response = await fetch(fileUrls.content(id), { signal })
  if (!response.ok) throw await parseError(response)
  const total = Number(response.headers.get("Content-Length")) || 0
  if (!response.body || !onProgress) {
    return response.arrayBuffer()
  }
  const reader = response.body.getReader()
  const chunks: Uint8Array[] = []
  let received = 0
  for (;;) {
    const { done, value } = await reader.read()
    if (done) break
    chunks.push(value)
    received += value.length
    if (total) onProgress(Math.min(1, received / total))
  }
  const out = new Uint8Array(received)
  let offset = 0
  for (const chunk of chunks) {
    out.set(chunk, offset)
    offset += chunk.length
  }
  return out.buffer
}
