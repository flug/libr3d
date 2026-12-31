import { useMutation, useQueryClient } from "@tanstack/react-query"
import {
  BoxIcon,
  CuboidIcon,
  DownloadIcon,
  FileTextIcon,
  ImageIcon,
  type LucideIcon,
  MoreHorizontalIcon,
  PrinterIcon,
  StarIcon,
  Trash2Icon,
} from "lucide-react"
import { useState } from "react"
import { useTranslation } from "react-i18next"
import { toast } from "sonner"

import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog"
import { Button } from "@/components/ui/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { useErrorMessage } from "@/hooks/use-error-message"
import { api, fileUrls } from "@/lib/api"
import { previewKind, sortFiles } from "@/lib/files"
import { formatBytes, formatDimensions } from "@/lib/format"
import type { FileInfo, FileKind, ProjectDetail } from "@/lib/types"
import { cn } from "@/lib/utils"

const KIND_ICONS: Record<FileKind, LucideIcon> = {
  model: BoxIcon,
  cad: CuboidIcon,
  gcode: PrinterIcon,
  image: ImageIcon,
  document: FileTextIcon,
}

interface FileListProps {
  project: ProjectDetail
  selectedId: number | undefined
  onSelect: (file: FileInfo) => void
}

export function FileList({ project, selectedId, onSelect }: FileListProps) {
  const { t, i18n } = useTranslation()
  const queryClient = useQueryClient()
  const errorMessage = useErrorMessage()
  const [toDelete, setToDelete] = useState<FileInfo | null>(null)

  const onChanged = (detail?: ProjectDetail) => {
    if (detail) queryClient.setQueryData(["project", project.slug], detail)
    void queryClient.invalidateQueries({ queryKey: ["project", project.slug] })
    void queryClient.invalidateQueries({ queryKey: ["projects"] })
  }

  const setCover = useMutation({
    mutationFn: (file: FileInfo) => api.updateProject(project.slug, { cover_path: file.path }),
    onSuccess: (detail) => {
      onChanged(detail)
      toast.success(t("files.coverSet"))
    },
    onError: (error) => toast.error(errorMessage(error)),
  })
  const remove = useMutation({
    mutationFn: (file: FileInfo) => api.deleteFile(file.id),
    onSuccess: () => {
      onChanged()
      toast.success(t("files.deleted"))
    },
    onError: (error) => toast.error(errorMessage(error)),
  })

  if (project.files.length === 0) {
    return <p className="py-6 text-center text-muted-foreground text-sm">{t("files.empty")}</p>
  }

  return (
    <>
      <ul className="divide-y rounded-xl ring-1 ring-foreground/10">
        {sortFiles(project.files).map((file) => {
          const Icon = KIND_ICONS[file.kind]
          const selected = file.id === selectedId
          const isCover = file.id === project.cover_file_id
          const canPreview = previewKind(file.extension) !== "none"
          return (
            <li
              key={file.id}
              className={cn(
                "group/file flex items-center gap-3 px-3 py-2 first:rounded-t-xl last:rounded-b-xl",
                selected ? "bg-accent/70" : "hover:bg-muted/50",
              )}
            >
              <button
                type="button"
                className="flex min-w-0 flex-1 items-center gap-3 text-left focus-visible:outline-none"
                onClick={() => onSelect(file)}
                aria-current={selected}
                title={file.path}
              >
                {file.has_thumbnail ? (
                  <img
                    src={fileUrls.thumbnail(file.id)}
                    alt=""
                    loading="lazy"
                    className="size-10 shrink-0 rounded-md bg-muted object-contain"
                  />
                ) : (
                  <span className="flex size-10 shrink-0 items-center justify-center rounded-md bg-muted">
                    <Icon className="size-4 text-muted-foreground" />
                  </span>
                )}
                <span className="min-w-0 flex-1">
                  <span className={cn("block truncate font-medium text-sm", !canPreview && "text-foreground/80")}>
                    {file.name}
                    {isCover && <StarIcon className="ml-1.5 inline size-3 fill-amber-400 text-amber-400" />}
                  </span>
                  <span className="block truncate text-muted-foreground text-xs">
                    {[
                      t(`files.kinds.${file.kind}`),
                      formatBytes(file.size, i18n.language),
                      file.mesh && t("files.triangles", { count: file.mesh.triangles }),
                      file.mesh && formatDimensions(file.mesh, i18n.language),
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </span>
                </span>
              </button>
              <Button variant="ghost" size="icon-sm" asChild className="hidden sm:inline-flex">
                <a href={fileUrls.download(file.id)} download={file.name} aria-label={t("files.download")}>
                  <DownloadIcon />
                </a>
              </Button>
              <DropdownMenu>
                <DropdownMenuTrigger asChild>
                  <Button variant="ghost" size="icon-sm" aria-label={t("files.actions", { name: file.name })}>
                    <MoreHorizontalIcon />
                  </Button>
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end">
                  <DropdownMenuItem asChild>
                    <a href={fileUrls.download(file.id)} download={file.name}>
                      <DownloadIcon />
                      {t("files.download")}
                    </a>
                  </DropdownMenuItem>
                  {file.has_thumbnail && !isCover && (
                    <DropdownMenuItem onSelect={() => setCover.mutate(file)}>
                      <StarIcon />
                      {t("files.setCover")}
                    </DropdownMenuItem>
                  )}
                  <DropdownMenuSeparator />
                  <DropdownMenuItem variant="destructive" onSelect={() => setToDelete(file)}>
                    <Trash2Icon />
                    {t("files.delete")}
                  </DropdownMenuItem>
                </DropdownMenuContent>
              </DropdownMenu>
            </li>
          )
        })}
      </ul>
      <AlertDialog open={toDelete !== null} onOpenChange={(open) => !open && setToDelete(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t("files.deleteTitle", { name: toDelete?.name })}</AlertDialogTitle>
            <AlertDialogDescription>{t("files.deleteDescription")}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("project.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              onClick={() => {
                if (toDelete) remove.mutate(toDelete)
              }}
            >
              {t("files.delete")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  )
}
