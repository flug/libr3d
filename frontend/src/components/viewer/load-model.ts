// Turns file contents into three.js objects, one loader per format.

import * as THREE from "three"
import { ThreeMFLoader } from "three/examples/jsm/loaders/3MFLoader.js"
import { AMFLoader } from "three/examples/jsm/loaders/AMFLoader.js"
import { GCodeLoader } from "three/examples/jsm/loaders/GCodeLoader.js"
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js"
import { OBJLoader } from "three/examples/jsm/loaders/OBJLoader.js"
import { PLYLoader } from "three/examples/jsm/loaders/PLYLoader.js"
import { STLLoader } from "three/examples/jsm/loaders/STLLoader.js"

import type { CadFormat, CadRequest, CadResponse } from "./occt.worker"

export const MODEL_COLOR = "#7b8cff"

export function defaultMaterial(vertexColors = false) {
  return new THREE.MeshStandardMaterial({
    color: vertexColors ? "#ffffff" : MODEL_COLOR,
    vertexColors,
    roughness: 0.55,
    metalness: 0.05,
    side: THREE.DoubleSide,
  })
}

function meshFromGeometry(geometry: THREE.BufferGeometry) {
  if (!geometry.getAttribute("normal")) geometry.computeVertexNormals()
  return new THREE.Mesh(geometry, defaultMaterial(Boolean(geometry.getAttribute("color"))))
}

/** Replaces plain white loader materials (no color information) by ours. */
function applyDefaultMaterials(object: THREE.Object3D) {
  object.traverse((child) => {
    if (!(child instanceof THREE.Mesh)) return
    const materials = Array.isArray(child.material) ? child.material : [child.material]
    const meaningful = materials.some((m) => {
      const material = m as THREE.MeshStandardMaterial
      return material.vertexColors || material.map || (material.color && material.color.getHex() !== 0xffffff)
    })
    if (!meaningful) {
      child.material = defaultMaterial()
    } else {
      for (const m of materials) m.side = THREE.DoubleSide
    }
  })
  return object
}

function cadFormat(ext: string): CadFormat {
  if (ext === "iges" || ext === "igs") return "iges"
  if (ext === "brep" || ext === "brp") return "brep"
  return "step"
}

/** Tessellates a CAD file in a web worker. */
async function loadCad(buffer: ArrayBuffer, ext: string, signal?: AbortSignal): Promise<THREE.Object3D> {
  const worker = new Worker(new URL("./occt.worker.ts", import.meta.url), { type: "module" })
  try {
    const response = await new Promise<CadResponse>((resolve, reject) => {
      signal?.addEventListener("abort", () => reject(new DOMException("aborted", "AbortError")), { once: true })
      worker.onmessage = (event: MessageEvent<CadResponse>) => resolve(event.data)
      worker.onerror = (event) => reject(new Error(event.message))
      const request: CadRequest = { buffer, format: cadFormat(ext) }
      worker.postMessage(request, [buffer])
    })
    if (!response.ok) throw new Error(response.error)
    const group = new THREE.Group()
    for (const mesh of response.meshes) {
      const geometry = new THREE.BufferGeometry()
      geometry.setAttribute("position", new THREE.BufferAttribute(mesh.position, 3))
      if (mesh.normal) geometry.setAttribute("normal", new THREE.BufferAttribute(mesh.normal, 3))
      geometry.setIndex(new THREE.BufferAttribute(mesh.index, 1))
      if (!mesh.normal) geometry.computeVertexNormals()
      const material = defaultMaterial()
      if (mesh.color) material.color.setRGB(mesh.color[0], mesh.color[1], mesh.color[2])
      const object = new THREE.Mesh(geometry, material)
      object.name = mesh.name
      group.add(object)
    }
    return group
  } finally {
    worker.terminate()
  }
}

/**
 * Parses a model. The returned object uses the axes of the file: Z is up
 * for 3D printing formats (the viewer rotates them), Y for glTF; G-code is
 * already turned to Y up by its loader.
 */
export async function parseModel(
  buffer: ArrayBuffer,
  extension: string,
  signal?: AbortSignal,
): Promise<THREE.Object3D> {
  const ext = extension.toLowerCase()
  const text = () => new TextDecoder().decode(buffer)
  switch (ext) {
    case "stl":
      return meshFromGeometry(new STLLoader().parse(buffer))
    case "ply":
      return meshFromGeometry(new PLYLoader().parse(buffer))
    case "3mf":
      return applyDefaultMaterials(new ThreeMFLoader().parse(buffer))
    case "obj":
      return applyDefaultMaterials(new OBJLoader().parse(text()))
    case "amf":
      return applyDefaultMaterials(new AMFLoader().parse(buffer))
    case "glb":
    case "gltf":
      return (await new GLTFLoader().parseAsync(buffer, "")).scene
    case "gcode":
    case "gco":
    case "g": {
      const object = new GCodeLoader().parse(text())
      object.traverse((child) => {
        if (child instanceof THREE.LineSegments) {
          const material = child.material as THREE.LineBasicMaterial
          // Hide travel moves, color extrusions.
          if (material.name === "path") child.visible = false
          else material.color.set(MODEL_COLOR)
        }
      })
      return object
    }
    case "step":
    case "stp":
    case "iges":
    case "igs":
    case "brep":
    case "brp":
      return loadCad(buffer, ext, signal)
    default:
      throw new Error(`unsupported format: ${ext}`)
  }
}

/** True when the loader already converted the object to Y up. */
export function isAlreadyYUp(extension: string) {
  return ["gcode", "gco", "g"].includes(extension.toLowerCase())
}

export function disposeObject(object: THREE.Object3D) {
  object.traverse((child) => {
    if (child instanceof THREE.Mesh || child instanceof THREE.LineSegments) {
      child.geometry.dispose()
      const materials = Array.isArray(child.material) ? child.material : [child.material]
      for (const material of materials) {
        for (const value of Object.values(material)) {
          if (value instanceof THREE.Texture) value.dispose()
        }
        material.dispose()
      }
    }
  })
}

export function setWireframe(object: THREE.Object3D, wireframe: boolean) {
  object.traverse((child) => {
    if (child instanceof THREE.Mesh) {
      const materials = Array.isArray(child.material) ? child.material : [child.material]
      for (const material of materials) {
        if ("wireframe" in material) (material as THREE.MeshStandardMaterial).wireframe = wireframe
      }
    }
  })
}
