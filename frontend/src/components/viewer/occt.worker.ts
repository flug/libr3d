// Converts STEP, IGES and BREP files to triangle meshes with OpenCascade
// (WebAssembly), off the main thread. The 7 MB module is only downloaded
// when a CAD file is previewed.

import occtimportjs, { type OcctModule } from "occt-import-js"
import wasmUrl from "occt-import-js/dist/occt-import-js.wasm?url"

export type CadFormat = "step" | "iges" | "brep"

export interface CadRequest {
  buffer: ArrayBuffer
  format: CadFormat
}

export interface CadMesh {
  name: string
  color: [number, number, number] | null
  position: Float32Array
  normal: Float32Array | null
  index: Uint32Array
}

export type CadResponse = { ok: true; meshes: CadMesh[] } | { ok: false; error: string }

let occt: Promise<OcctModule> | null = null

self.onmessage = async (event: MessageEvent<CadRequest>) => {
  try {
    occt ??= occtimportjs({ locateFile: () => wasmUrl })
    const module = await occt
    const content = new Uint8Array(event.data.buffer)
    const params = {
      linearUnit: "millimeter",
      linearDeflectionType: "bounding_box_ratio",
      linearDeflection: 0.001,
      angularDeflection: 0.5,
    } as const
    const format = event.data.format
    const result =
      format === "step"
        ? module.ReadStepFile(content, params)
        : format === "iges"
          ? module.ReadIgesFile(content, params)
          : module.ReadBrepFile(content, params)
    if (!result.success) throw new Error("OpenCascade could not read the file")

    const meshes: CadMesh[] = result.meshes.map((mesh) => ({
      name: mesh.name,
      color: mesh.color ?? null,
      position: Float32Array.from(mesh.attributes.position.array),
      normal: mesh.attributes.normal ? Float32Array.from(mesh.attributes.normal.array) : null,
      index: Uint32Array.from(mesh.index.array),
    }))
    const transfer = meshes.flatMap((m) => [m.position.buffer, m.index.buffer, ...(m.normal ? [m.normal.buffer] : [])])
    const response: CadResponse = { ok: true, meshes }
    self.postMessage(response, { transfer })
  } catch (error) {
    const response: CadResponse = { ok: false, error: String(error) }
    self.postMessage(response)
  }
}
