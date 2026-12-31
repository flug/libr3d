import { Grid, OrbitControls } from "@react-three/drei"
import { Canvas, useThree } from "@react-three/fiber"
import { ArrowUpFromLineIcon, BoxIcon, ExpandIcon, Rotate3dIcon, ScanIcon, TriangleAlertIcon } from "lucide-react"
import { useTheme } from "next-themes"
import { useEffect, useMemo, useRef, useState } from "react"
import { useTranslation } from "react-i18next"
import * as THREE from "three"

import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip"
import { fetchFile } from "@/lib/api"
import { isZUp, previewKind } from "@/lib/files"
import { formatDimensions } from "@/lib/format"
import type { FileInfo } from "@/lib/types"
import { cn } from "@/lib/utils"

import { disposeObject, isAlreadyYUp, parseModel, setWireframe } from "./load-model"

type LoadState =
  | { status: "loading"; progress: number | null; converting: boolean }
  | { status: "ready"; object: THREE.Object3D }
  | { status: "error"; message: string }

interface Placement {
  root: THREE.Group
  box: THREE.Box3
}

/** Rotates the model to Y up and puts it on the grid, centered. */
function place(object: THREE.Object3D, zUp: boolean): Placement {
  const root = new THREE.Group()
  const oriented = new THREE.Group()
  oriented.add(object)
  if (zUp) oriented.rotation.x = -Math.PI / 2
  root.add(oriented)
  root.updateMatrixWorld(true)
  const box = new THREE.Box3().setFromObject(oriented)
  if (box.isEmpty()) return { root, box }
  const center = box.getCenter(new THREE.Vector3())
  oriented.position.set(-center.x, -box.min.y, -center.z)
  root.updateMatrixWorld(true)
  return { root, box: new THREE.Box3().setFromObject(oriented) }
}

interface ControlsLike {
  target: THREE.Vector3
  update: () => void
}

/** Frames the model; runs again when `resetKey` changes. */
function FitCamera({ box, resetKey }: { box: THREE.Box3; resetKey: number }) {
  const get = useThree((state) => state.get)
  const controls = useThree((state) => state.controls) as unknown as ControlsLike | null
  useEffect(() => {
    if (box.isEmpty()) return
    // three.js objects are mutable by design: read the camera from the store.
    const { camera: baseCamera, invalidate } = get()
    const camera = baseCamera as THREE.PerspectiveCamera
    const sphere = box.getBoundingSphere(new THREE.Sphere())
    const radius = Math.max(sphere.radius, 1e-3)
    const distance = (radius / Math.sin(THREE.MathUtils.degToRad(camera.fov) / 2)) * 1.1
    const direction = new THREE.Vector3(1, 0.75, 1.25).normalize()
    camera.position.copy(sphere.center).addScaledVector(direction, distance)
    camera.near = distance / 1000
    camera.far = distance * 100
    camera.updateProjectionMatrix()
    if (controls) {
      controls.target.copy(sphere.center)
      controls.update()
    } else {
      camera.lookAt(sphere.center)
    }
    invalidate()
  }, [box, resetKey, controls, get])
  return null
}

function gridSizes(box: THREE.Box3) {
  const size = box.getSize(new THREE.Vector3())
  const largest = Math.max(size.x, size.z, 1e-3)
  const cell = 10 ** Math.floor(Math.log10(largest / 8))
  return { cell, section: cell * 10, fade: largest * 6 }
}

function Scene({
  object,
  placement,
  resetKey,
  autoRotate,
  wireframe,
  dark,
}: {
  object: THREE.Object3D
  placement: Placement
  resetKey: number
  autoRotate: boolean
  wireframe: boolean
  dark: boolean
}) {
  const invalidate = useThree((state) => state.invalidate)
  useEffect(() => {
    setWireframe(object, wireframe)
    invalidate()
  }, [object, wireframe, invalidate])
  const grid = gridSizes(placement.box)
  return (
    <>
      <hemisphereLight args={[dark ? "#c8cdf0" : "#ffffff", dark ? "#1a1a22" : "#8a8a99", 1.6]} />
      <directionalLight position={[1, 2, 1.5]} intensity={1.6} />
      <directionalLight position={[-1.5, 0.5, -1]} intensity={0.5} />
      <primitive object={placement.root} />
      <Grid
        position={[0, -grid.cell * 0.002, 0]}
        cellSize={grid.cell}
        sectionSize={grid.section}
        cellThickness={0.6}
        sectionThickness={1}
        cellColor={dark ? "#3a3a46" : "#d4d4dc"}
        sectionColor={dark ? "#565670" : "#a8a8bc"}
        fadeDistance={grid.fade}
        fadeStrength={1.5}
        infiniteGrid
        followCamera={false}
      />
      <OrbitControls makeDefault enableDamping autoRotate={autoRotate} autoRotateSpeed={1.5} />
      <FitCamera box={placement.box} resetKey={resetKey} />
    </>
  )
}

function ToolbarButton({
  label,
  active,
  onClick,
  children,
}: {
  label: string
  active?: boolean
  onClick: () => void
  children: React.ReactNode
}) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Button
          variant={active ? "default" : "outline"}
          size="icon-sm"
          aria-label={label}
          aria-pressed={active}
          onClick={onClick}
          className={cn(!active && "bg-background/80 backdrop-blur")}
        >
          {children}
        </Button>
      </TooltipTrigger>
      <TooltipContent side="bottom">{label}</TooltipContent>
    </Tooltip>
  )
}

export default function ModelViewer({ file, className }: { file: FileInfo; className?: string }) {
  const { t, i18n } = useTranslation()
  const { resolvedTheme } = useTheme()
  const container = useRef<HTMLDivElement>(null)
  const [state, setState] = useState<LoadState>({ status: "loading", progress: null, converting: false })
  const [zUp, setZUp] = useState(() => isZUp(file.extension) && !isAlreadyYUp(file.extension))
  const [wireframe, setWireframeState] = useState(false)
  const [autoRotate, setAutoRotate] = useState(false)
  const [resetKey, setResetKey] = useState(0)

  useEffect(() => {
    const controller = new AbortController()
    let loaded: THREE.Object3D | null = null
    // The component is keyed by file: the state starts as "loading".
    fetchFile(file.id, (progress) => setState({ status: "loading", progress, converting: false }), controller.signal)
      .then((buffer) => {
        if (previewKind(file.extension) === "cad") {
          setState({ status: "loading", progress: null, converting: true })
        }
        return parseModel(buffer, file.extension, controller.signal)
      })
      .then((object) => {
        if (controller.signal.aborted) {
          disposeObject(object)
          return
        }
        loaded = object
        setState({ status: "ready", object })
      })
      .catch((error: unknown) => {
        if (controller.signal.aborted) return
        console.error(error)
        setState({ status: "error", message: String(error) })
      })
    return () => {
      controller.abort()
      if (loaded) disposeObject(loaded)
    }
  }, [file.id, file.extension])

  const object = state.status === "ready" ? state.object : null
  const placement = useMemo(() => (object ? place(object, zUp) : null), [object, zUp])

  const size = placement?.box.isEmpty() === false ? placement.box.getSize(new THREE.Vector3()) : null
  const dimensions =
    size &&
    (zUp ? { size_x: size.x, size_y: size.z, size_z: size.y } : { size_x: size.x, size_y: size.y, size_z: size.z })

  return (
    <div
      ref={container}
      className={cn(
        "relative h-full min-h-72 w-full overflow-hidden rounded-xl bg-gradient-to-b from-muted/20 to-muted/70 ring-1 ring-foreground/10",
        className,
      )}
    >
      {object && placement && (
        <Canvas
          frameloop={autoRotate ? "always" : "demand"}
          dpr={[1, 2]}
          camera={{ fov: 35, position: [1, 1, 1] }}
          gl={{ antialias: true, alpha: true }}
          aria-label={file.name}
        >
          <Scene
            object={object}
            placement={placement}
            resetKey={resetKey}
            autoRotate={autoRotate}
            wireframe={wireframe}
            dark={resolvedTheme === "dark"}
          />
        </Canvas>
      )}

      {state.status === "loading" && (
        <div className="absolute inset-0 flex flex-col items-center justify-center gap-2 text-muted-foreground text-sm">
          <Spinner className="size-5" />
          <span>
            {state.converting ? t("viewer.loadingCad") : t("viewer.loading")}
            {state.progress !== null && state.progress > 0 && ` ${Math.round(state.progress * 100)} %`}
          </span>
        </div>
      )}
      {state.status === "error" && (
        <div className="absolute inset-0 flex flex-col items-center justify-center gap-2 p-6 text-center text-muted-foreground text-sm">
          <TriangleAlertIcon className="size-6" />
          <span>{t("viewer.error")}</span>
        </div>
      )}

      {placement && (
        <>
          <div className="absolute top-2 right-2 flex gap-1">
            <ToolbarButton
              label={t("viewer.wireframe")}
              active={wireframe}
              onClick={() => setWireframeState((w) => !w)}
            >
              <BoxIcon />
            </ToolbarButton>
            <ToolbarButton label={t("viewer.autoRotate")} active={autoRotate} onClick={() => setAutoRotate((r) => !r)}>
              <Rotate3dIcon />
            </ToolbarButton>
            <ToolbarButton label={t("viewer.upAxis")} onClick={() => setZUp((z) => !z)}>
              <ArrowUpFromLineIcon />
            </ToolbarButton>
            <ToolbarButton label={t("viewer.resetView")} onClick={() => setResetKey((k) => k + 1)}>
              <ScanIcon />
            </ToolbarButton>
            <ToolbarButton
              label={t("viewer.fullscreen")}
              onClick={() => {
                if (document.fullscreenElement) void document.exitFullscreen()
                else void container.current?.requestFullscreen()
              }}
            >
              <ExpandIcon />
            </ToolbarButton>
          </div>
          {dimensions && (
            <div className="pointer-events-none absolute bottom-2 left-2 rounded-md bg-background/80 px-2 py-1 font-mono text-[11px] text-muted-foreground shadow-xs backdrop-blur">
              <span className="sr-only">{t("viewer.dimensions")}: </span>
              {formatDimensions(dimensions, i18n.language)}
            </div>
          )}
        </>
      )}
    </div>
  )
}
