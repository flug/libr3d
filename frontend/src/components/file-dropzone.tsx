import { UploadCloudIcon } from "lucide-react"
import { type DragEvent, useId, useRef, useState } from "react"
import { useTranslation } from "react-i18next"

import { useServerInfo } from "@/hooks/use-server-info"
import { acceptAttribute } from "@/lib/files"
import { cn } from "@/lib/utils"

interface FileDropzoneProps {
  onFiles: (files: File[]) => void
  disabled?: boolean
  /** Text shown instead of the default hint, e.g. upload progress. */
  status?: string
  compact?: boolean
  className?: string
}

/** Drag and drop area that also opens the file picker on click. */
export function FileDropzone({ onFiles, disabled, status, compact, className }: FileDropzoneProps) {
  const { t } = useTranslation()
  const { data: info } = useServerInfo()
  const inputRef = useRef<HTMLInputElement>(null)
  const [dragging, setDragging] = useState(false)
  const depth = useRef(0)
  const id = useId()

  const onDrop = (event: DragEvent) => {
    event.preventDefault()
    depth.current = 0
    setDragging(false)
    if (disabled) return
    const files = Array.from(event.dataTransfer.files)
    if (files.length) onFiles(files)
  }

  return (
    <label
      htmlFor={id}
      onDragEnter={(event) => {
        event.preventDefault()
        depth.current++
        setDragging(true)
      }}
      onDragOver={(event) => event.preventDefault()}
      onDragLeave={() => {
        depth.current = Math.max(0, depth.current - 1)
        if (depth.current === 0) setDragging(false)
      }}
      onDrop={onDrop}
      className={cn(
        "flex cursor-pointer flex-col items-center justify-center gap-1.5 rounded-xl border border-dashed text-center transition-colors",
        compact ? "px-3 py-4" : "px-4 py-8",
        dragging ? "border-primary bg-primary/5" : "border-border hover:border-foreground/30 hover:bg-muted/40",
        disabled && "pointer-events-none opacity-60",
        className,
      )}
    >
      <UploadCloudIcon className={cn("text-muted-foreground", compact ? "size-5" : "size-7")} strokeWidth={1.5} />
      <span className="font-medium text-sm">{status ?? (dragging ? t("files.dropActive") : t("files.drop"))}</span>
      {!compact && !status && <span className="text-muted-foreground text-xs">{t("files.dropHint")}</span>}
      <input
        ref={inputRef}
        id={id}
        type="file"
        multiple
        className="sr-only"
        accept={acceptAttribute(info?.extensions)}
        disabled={disabled}
        onChange={(event) => {
          const files = Array.from(event.target.files ?? [])
          if (files.length) onFiles(files)
          event.target.value = ""
        }}
      />
    </label>
  )
}
