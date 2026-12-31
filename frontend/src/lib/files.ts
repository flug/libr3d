import type { FileInfo, FileKind } from "@/lib/types"

/** How a file is previewed in the browser. */
export type PreviewKind = "mesh" | "cad" | "gcode" | "image" | "pdf" | "text" | "none"

const MESH = ["stl", "3mf", "obj", "ply", "amf", "glb", "gltf"]
/** CAD exchange formats tessellated in the browser (OpenCascade, WebAssembly). */
const CAD = ["step", "stp", "iges", "igs", "brep", "brp"]
const GCODE = ["gcode", "gco", "g"]
const IMAGE = ["png", "jpg", "jpeg", "webp", "gif", "svg"]
const TEXT = ["scad", "md", "txt", "json", "ini", "dxf", "fcmacro"]

/** Largest text file shown inline. */
export const MAX_TEXT_PREVIEW_BYTES = 2 * 1024 * 1024

export function previewKind(extension: string): PreviewKind {
  const ext = extension.toLowerCase()
  if (MESH.includes(ext)) return "mesh"
  if (CAD.includes(ext)) return "cad"
  if (GCODE.includes(ext)) return "gcode"
  if (IMAGE.includes(ext)) return "image"
  if (ext === "pdf") return "pdf"
  if (TEXT.includes(ext)) return "text"
  return "none"
}

/** 3D printing formats use Z as the up axis; glTF uses Y. */
export function isZUp(extension: string) {
  return !["glb", "gltf"].includes(extension.toLowerCase())
}

const KIND_ORDER: FileKind[] = ["model", "cad", "gcode", "image", "document"]

/** The file shown first on a project page: a 3D model when there is one. */
export function defaultPreviewFile(files: FileInfo[]): FileInfo | undefined {
  const previewable = files.filter((f) => previewKind(f.extension) !== "none")
  const rank = (f: FileInfo) => {
    const kind = previewKind(f.extension)
    if (kind === "mesh") return 0
    if (kind === "cad") return 1
    if (kind === "image") return 2
    if (kind === "gcode") return 3
    return 4
  }
  return [...previewable].sort((a, b) => rank(a) - rank(b) || a.path.localeCompare(b.path))[0]
}

export function sortFiles(files: FileInfo[]): FileInfo[] {
  return [...files].sort(
    (a, b) => KIND_ORDER.indexOf(a.kind) - KIND_ORDER.indexOf(b.kind) || a.path.localeCompare(b.path),
  )
}

/** Value for the `accept` attribute of file inputs. */
export function acceptAttribute(extensions?: Record<string, string[]>) {
  if (!extensions) return undefined
  return Object.values(extensions)
    .flat()
    .map((ext) => `.${ext}`)
    .join(",")
}
