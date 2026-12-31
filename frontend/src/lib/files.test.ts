import { describe, expect, it } from "vitest"

import type { FileInfo } from "./types"
import { acceptAttribute, defaultPreviewFile, isZUp, previewKind, sortFiles } from "./files"

function file(id: number, path: string, kind: FileInfo["kind"]): FileInfo {
  const name = path.split("/").pop()!
  return {
    id,
    path,
    name,
    extension: name.split(".").pop()!,
    kind,
    size: 1,
    modified_at: "2026-01-01T00:00:00Z",
    mesh: null,
    has_thumbnail: false,
  }
}

describe("previewKind", () => {
  it("maps extensions to viewers", () => {
    expect(previewKind("STL")).toBe("mesh")
    expect(previewKind("3mf")).toBe("mesh")
    expect(previewKind("step")).toBe("cad")
    expect(previewKind("gcode")).toBe("gcode")
    expect(previewKind("png")).toBe("image")
    expect(previewKind("pdf")).toBe("pdf")
    expect(previewKind("scad")).toBe("text")
    expect(previewKind("f3d")).toBe("none")
  })

  it("knows the up axis of each format", () => {
    expect(isZUp("stl")).toBe(true)
    expect(isZUp("glb")).toBe(false)
  })
})

describe("defaultPreviewFile", () => {
  it("prefers 3D models", () => {
    const files = [
      file(1, "images/photo.jpg", "image"),
      file(2, "models/b.stl", "model"),
      file(3, "models/a.stl", "model"),
    ]
    expect(defaultPreviewFile(files)?.id).toBe(3)
  })

  it("falls back to other previewable files", () => {
    expect(defaultPreviewFile([file(1, "cad/part.f3d", "cad"), file(2, "docs/readme.pdf", "document")])?.id).toBe(2)
    expect(defaultPreviewFile([file(1, "cad/part.f3d", "cad")])).toBeUndefined()
  })
})

describe("sortFiles", () => {
  it("groups files by kind, then path", () => {
    const sorted = sortFiles([
      file(1, "docs/a.pdf", "document"),
      file(2, "models/z.stl", "model"),
      file(3, "models/a.stl", "model"),
    ])
    expect(sorted.map((f) => f.id)).toEqual([3, 2, 1])
  })
})

describe("acceptAttribute", () => {
  it("lists accepted extensions", () => {
    expect(acceptAttribute({ model: ["stl", "3mf"], cad: ["step"] })).toBe(".stl,.3mf,.step")
    expect(acceptAttribute()).toBeUndefined()
  })
})
