// Minimal types for occt-import-js (OpenCascade compiled to WebAssembly).
declare module "occt-import-js" {
  export interface OcctMesh {
    name: string
    color?: [number, number, number]
    attributes: {
      position: { array: ArrayLike<number> }
      normal?: { array: ArrayLike<number> }
    }
    index: { array: ArrayLike<number> }
  }

  export interface OcctResult {
    success: boolean
    meshes: OcctMesh[]
  }

  export interface OcctParams {
    linearUnit?: "millimeter" | "centimeter" | "meter" | "inch" | "foot"
    linearDeflectionType?: "bounding_box_ratio" | "absolute_value"
    linearDeflection?: number
    angularDeflection?: number
  }

  export interface OcctModule {
    ReadStepFile(content: Uint8Array, params: OcctParams | null): OcctResult
    ReadIgesFile(content: Uint8Array, params: OcctParams | null): OcctResult
    ReadBrepFile(content: Uint8Array, params: OcctParams | null): OcctResult
  }

  export default function occtimportjs(options?: { locateFile?: (path: string) => string }): Promise<OcctModule>
}
