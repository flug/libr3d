import { useMutation, useQueryClient } from "@tanstack/react-query"
import { FileIcon, PlusIcon, XIcon } from "lucide-react"
import { type FormEvent, useState } from "react"
import { useTranslation } from "react-i18next"
import { useNavigate } from "react-router"
import { toast } from "sonner"

import { FileDropzone } from "@/components/file-dropzone"
import { ProjectFields } from "@/components/project-form"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog"
import { Label } from "@/components/ui/label"
import { useErrorMessage } from "@/hooks/use-error-message"
import { EMPTY_PROJECT_FORM, type ProjectFormValues } from "@/lib/project-form"
import { api, uploadFiles } from "@/lib/api"
import { formatBytes } from "@/lib/format"

export function CreateProjectDialog({ trigger }: { trigger?: React.ReactNode }) {
  const { t, i18n } = useTranslation()
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const errorMessage = useErrorMessage()
  const [open, setOpen] = useState(false)
  const [values, setValues] = useState<ProjectFormValues>(EMPTY_PROJECT_FORM)
  const [files, setFiles] = useState<File[]>([])
  const [progress, setProgress] = useState<number | null>(null)

  const create = useMutation({
    mutationFn: async () => {
      const project = await api.createProject({
        name: values.name.trim(),
        description: values.description.trim() || undefined,
        tags: values.tags,
        source_url: values.source_url.trim() || undefined,
        license: values.license.trim() || undefined,
      })
      if (files.length > 0) {
        setProgress(0)
        try {
          await uploadFiles(project.slug, files, setProgress)
        } catch (error) {
          // The project exists: open it and report the failed upload.
          toast.error(errorMessage(error))
        }
      }
      return project
    },
    onSuccess: (project) => {
      void queryClient.invalidateQueries({ queryKey: ["projects"] })
      void queryClient.invalidateQueries({ queryKey: ["tags"] })
      setOpen(false)
      navigate(`/projects/${encodeURIComponent(project.slug)}`)
    },
    onError: (error) => toast.error(errorMessage(error)),
    onSettled: () => setProgress(null),
  })

  const onOpenChange = (next: boolean) => {
    if (create.isPending) return
    setOpen(next)
    if (!next) {
      setValues(EMPTY_PROJECT_FORM)
      setFiles([])
    }
  }

  const onSubmit = (event: FormEvent) => {
    event.preventDefault()
    if (values.name.trim()) create.mutate()
  }

  const busy = create.isPending

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogTrigger asChild>
        {trigger ?? (
          <Button>
            <PlusIcon />
            {t("project.new")}
          </Button>
        )}
      </DialogTrigger>
      <DialogContent className="sm:max-w-lg">
        <form onSubmit={onSubmit} className="grid gap-4">
          <DialogHeader>
            <DialogTitle>{t("project.new")}</DialogTitle>
            <DialogDescription>{t("project.newDescription")}</DialogDescription>
          </DialogHeader>
          <ProjectFields values={values} onChange={setValues} disabled={busy} />
          <div className="grid gap-1.5">
            <Label>{t("project.initialFiles")}</Label>
            <FileDropzone
              compact
              disabled={busy}
              onFiles={(added) => setFiles((current) => [...current, ...added])}
              status={progress !== null ? t("files.uploading", { percent: Math.round(progress * 100) }) : undefined}
            />
            {files.length > 0 && (
              <ul className="max-h-32 space-y-1 overflow-y-auto text-sm">
                {files.map((file, index) => (
                  <li
                    key={`${file.name}-${index}`}
                    className="flex items-center gap-2 rounded-md bg-muted/50 px-2 py-1"
                  >
                    <FileIcon className="size-3.5 shrink-0 text-muted-foreground" />
                    <span className="min-w-0 flex-1 truncate">{file.name}</span>
                    <span className="text-muted-foreground text-xs">{formatBytes(file.size, i18n.language)}</span>
                    <button
                      type="button"
                      disabled={busy}
                      className="rounded-sm p-0.5 text-muted-foreground hover:text-foreground"
                      aria-label={t("files.delete")}
                      onClick={() => setFiles((current) => current.filter((_, i) => i !== index))}
                    >
                      <XIcon className="size-3.5" />
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </div>
          <DialogFooter>
            <Button type="button" variant="outline" disabled={busy} onClick={() => onOpenChange(false)}>
              {t("project.cancel")}
            </Button>
            <Button type="submit" disabled={busy || !values.name.trim()}>
              {busy ? t("project.creating") : t("project.create")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
