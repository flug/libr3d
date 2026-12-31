import { useMutation, useQueryClient } from "@tanstack/react-query"
import { type FormEvent, useState } from "react"
import { useTranslation } from "react-i18next"
import { useNavigate } from "react-router"
import { toast } from "sonner"

import { ProjectFields } from "@/components/project-form"
import { Button } from "@/components/ui/button"
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { useErrorMessage } from "@/hooks/use-error-message"
import type { ProjectFormValues } from "@/lib/project-form"
import { api } from "@/lib/api"
import type { ProjectDetail } from "@/lib/types"

function toForm(project: ProjectDetail): ProjectFormValues {
  return {
    name: project.name,
    description: project.description,
    tags: project.tags,
    source_url: project.source_url ?? "",
    license: project.license ?? "",
  }
}

interface EditProjectDialogProps {
  project: ProjectDetail
  open: boolean
  onOpenChange: (open: boolean) => void
}

export function EditProjectDialog({ project, open, onOpenChange }: EditProjectDialogProps) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const errorMessage = useErrorMessage()
  const [values, setValues] = useState(() => toForm(project))

  const save = useMutation({
    mutationFn: () =>
      api.updateProject(project.slug, {
        name: values.name.trim(),
        description: values.description.trim(),
        tags: values.tags,
        source_url: values.source_url.trim(),
        license: values.license.trim(),
      }),
    onSuccess: (detail) => {
      queryClient.setQueryData(["project", detail.slug], detail)
      void queryClient.invalidateQueries({ queryKey: ["projects"] })
      void queryClient.invalidateQueries({ queryKey: ["tags"] })
      toast.success(t("project.saved"))
      onOpenChange(false)
      if (detail.slug !== project.slug) {
        navigate(`/projects/${encodeURIComponent(detail.slug)}`, { replace: true })
      }
    },
    onError: (error) => toast.error(errorMessage(error)),
  })

  const onSubmit = (event: FormEvent) => {
    event.preventDefault()
    if (values.name.trim()) save.mutate()
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (save.isPending) return
        if (next) setValues(toForm(project))
        onOpenChange(next)
      }}
    >
      <DialogContent className="sm:max-w-lg">
        <form onSubmit={onSubmit} className="grid gap-4">
          <DialogHeader>
            <DialogTitle>{t("project.editTitle")}</DialogTitle>
          </DialogHeader>
          <ProjectFields values={values} onChange={setValues} disabled={save.isPending} />
          <DialogFooter>
            <Button type="button" variant="outline" disabled={save.isPending} onClick={() => onOpenChange(false)}>
              {t("project.cancel")}
            </Button>
            <Button type="submit" disabled={save.isPending || !values.name.trim()}>
              {save.isPending ? t("project.saving") : t("project.save")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
