import { useQuery } from "@tanstack/react-query"
import { DownloadIcon, FileQuestionIcon, ImageOffIcon } from "lucide-react"
import { lazy, Suspense, useState } from "react"
import { useTranslation } from "react-i18next"

import { Markdown } from "@/components/markdown"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { fileUrls } from "@/lib/api"
import { MAX_TEXT_PREVIEW_BYTES, previewKind } from "@/lib/files"
import { formatBytes } from "@/lib/format"
import type { FileInfo } from "@/lib/types"
import { cn } from "@/lib/utils"

// three.js and the loaders are only downloaded when a model is shown.
const ModelViewer = lazy(() => import("@/components/viewer/model-viewer"))

const FRAME = "relative h-full min-h-72 w-full overflow-hidden rounded-xl ring-1 ring-foreground/10"

function Centered({ children, className }: { children: React.ReactNode; className?: string }) {
  return (
    <div
      className={cn(
        FRAME,
        "flex flex-col items-center justify-center gap-2 bg-muted/40 p-6 text-center text-muted-foreground text-sm",
        className,
      )}
    >
      {children}
    </div>
  )
}

function Loading() {
  return (
    <Centered>
      <Spinner className="size-5" />
    </Centered>
  )
}

function DownloadButton({ file }: { file: FileInfo }) {
  const { t } = useTranslation()
  return (
    <Button variant="outline" size="sm" asChild>
      <a href={fileUrls.download(file.id)} download={file.name}>
        <DownloadIcon />
        {t("files.download")}
      </a>
    </Button>
  )
}

function ImagePreview({ file }: { file: FileInfo }) {
  const { t } = useTranslation()
  const [failed, setFailed] = useState(false)
  if (failed) {
    return (
      <Centered>
        <ImageOffIcon className="size-6" />
        {t("viewer.error")}
      </Centered>
    )
  }
  return (
    <div className={cn(FRAME, "flex items-center justify-center bg-muted/40 p-2")}>
      <img
        src={fileUrls.content(file.id)}
        alt={file.name}
        onError={() => setFailed(true)}
        className="max-h-full max-w-full object-contain"
      />
    </div>
  )
}

function TextPreview({ file }: { file: FileInfo }) {
  const { t, i18n } = useTranslation()
  const tooLarge = file.size > MAX_TEXT_PREVIEW_BYTES
  const { data, isPending, isError } = useQuery({
    queryKey: ["file-text", file.id, file.modified_at],
    queryFn: async ({ signal }) => {
      const response = await fetch(fileUrls.content(file.id), { signal })
      if (!response.ok) throw new Error(response.statusText)
      return response.text()
    },
    enabled: !tooLarge,
    staleTime: Number.POSITIVE_INFINITY,
  })
  if (tooLarge) {
    return (
      <Centered>
        {t("viewer.tooLarge", { size: formatBytes(file.size, i18n.language) })}
        <DownloadButton file={file} />
      </Centered>
    )
  }
  if (isPending) return <Loading />
  if (isError) return <Centered>{t("viewer.error")}</Centered>
  return (
    <div className={cn(FRAME, "overflow-auto bg-card")}>
      {file.extension === "md" ? (
        <Markdown className="p-5">{data}</Markdown>
      ) : (
        <pre className="p-4 font-mono text-xs leading-relaxed">
          <code>{data}</code>
        </pre>
      )}
    </div>
  )
}

/** Shows a file in the best way the browser allows. */
export function FilePreview({ file, className }: { file: FileInfo | undefined; className?: string }) {
  const { t } = useTranslation()
  if (!file) {
    return (
      <Centered className={className}>
        <FileQuestionIcon className="size-6" />
        {t("viewer.noFiles")}
      </Centered>
    )
  }
  const kind = previewKind(file.extension)
  let content: React.ReactNode
  switch (kind) {
    case "mesh":
    case "cad":
    case "gcode":
      content = (
        <Suspense fallback={<Loading />}>
          <ModelViewer key={file.id} file={file} />
        </Suspense>
      )
      break
    case "image":
      content = <ImagePreview key={file.id} file={file} />
      break
    case "pdf":
      content = <iframe title={file.name} src={fileUrls.content(file.id)} className={cn(FRAME, "bg-card")} />
      break
    case "text":
      content = <TextPreview key={file.id} file={file} />
      break
    default:
      content = (
        <Centered>
          <FileQuestionIcon className="size-6" />
          <span className="font-medium text-foreground">{t("viewer.noPreview", { ext: file.extension })}</span>
          <span>{t("viewer.noPreviewHint")}</span>
          <DownloadButton file={file} />
        </Centered>
      )
  }
  return <div className={cn("h-full", className)}>{content}</div>
}
