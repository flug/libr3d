import { useMutation, useQueryClient } from "@tanstack/react-query"
import { PencilIcon } from "lucide-react"
import { useState } from "react"
import { useTranslation } from "react-i18next"
import { toast } from "sonner"

import { Markdown } from "@/components/markdown"
import { Button } from "@/components/ui/button"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { Textarea } from "@/components/ui/textarea"
import { useErrorMessage } from "@/hooks/use-error-message"
import { api } from "@/lib/api"
import type { ProjectDetail } from "@/lib/types"

/** Body of note.md: rendered Markdown, editable in place. */
export function NotesEditor({ project }: { project: ProjectDetail }) {
  const { t } = useTranslation()
  const queryClient = useQueryClient()
  const errorMessage = useErrorMessage()
  const [draft, setDraft] = useState<string | null>(null)

  const save = useMutation({
    mutationFn: (notes: string) => api.updateProject(project.slug, { notes }),
    onSuccess: (detail) => {
      queryClient.setQueryData(["project", detail.slug], detail)
      void queryClient.invalidateQueries({ queryKey: ["projects"] })
      setDraft(null)
      toast.success(t("project.notesSaved"))
    },
    onError: (error) => toast.error(errorMessage(error)),
  })

  if (draft === null) {
    return (
      <section aria-labelledby="notes-title" className="space-y-3">
        <div className="flex items-center justify-between">
          <h2 id="notes-title" className="font-medium">
            {t("project.notes")}
          </h2>
          <Button variant="ghost" size="sm" onClick={() => setDraft(project.notes)}>
            <PencilIcon />
            {t("project.editNotes")}
          </Button>
        </div>
        {project.notes.trim() ? (
          <Markdown>{project.notes}</Markdown>
        ) : (
          <p className="text-muted-foreground text-sm">{t("project.notesEmpty")}</p>
        )}
      </section>
    )
  }

  return (
    <section aria-labelledby="notes-title" className="space-y-3">
      <h2 id="notes-title" className="font-medium">
        {t("project.notes")}
      </h2>
      <Tabs defaultValue="write">
        <TabsList>
          <TabsTrigger value="write">{t("project.write")}</TabsTrigger>
          <TabsTrigger value="preview">{t("project.preview")}</TabsTrigger>
        </TabsList>
        <TabsContent value="write">
          <Textarea
            value={draft}
            autoFocus
            rows={16}
            disabled={save.isPending}
            placeholder={t("project.notesPlaceholder")}
            className="font-mono text-xs leading-relaxed"
            onChange={(event) => setDraft(event.target.value)}
            onKeyDown={(event) => {
              if ((event.metaKey || event.ctrlKey) && event.key === "Enter") save.mutate(draft)
              if (event.key === "Escape" && !save.isPending) setDraft(null)
            }}
          />
        </TabsContent>
        <TabsContent value="preview" className="min-h-40 rounded-lg border p-4">
          {draft.trim() ? (
            <Markdown>{draft}</Markdown>
          ) : (
            <p className="text-muted-foreground text-sm">{t("project.notesEmpty")}</p>
          )}
        </TabsContent>
      </Tabs>
      <div className="flex justify-end gap-2">
        <Button variant="outline" disabled={save.isPending} onClick={() => setDraft(null)}>
          {t("project.cancel")}
        </Button>
        <Button disabled={save.isPending || draft === project.notes} onClick={() => save.mutate(draft)}>
          {save.isPending ? t("project.saving") : t("project.save")}
        </Button>
      </div>
    </section>
  )
}
