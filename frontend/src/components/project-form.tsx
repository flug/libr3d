import { useId } from "react"
import { useTranslation } from "react-i18next"

import { TagInput } from "@/components/tag-input"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Textarea } from "@/components/ui/textarea"
import type { ProjectFormValues } from "@/lib/project-form"

interface ProjectFieldsProps {
  values: ProjectFormValues
  onChange: (values: ProjectFormValues) => void
  disabled?: boolean
}

/** Fields shared by the create and edit dialogs. */
export function ProjectFields({ values, onChange, disabled }: ProjectFieldsProps) {
  const { t } = useTranslation()
  const id = useId()
  const set = <K extends keyof ProjectFormValues>(key: K, value: ProjectFormValues[K]) =>
    onChange({ ...values, [key]: value })

  return (
    <div className="grid gap-4">
      <div className="grid gap-1.5">
        <Label htmlFor={`${id}-name`}>{t("project.name")}</Label>
        <Input
          id={`${id}-name`}
          value={values.name}
          required
          maxLength={200}
          autoFocus
          disabled={disabled}
          placeholder={t("project.namePlaceholder")}
          onChange={(event) => set("name", event.target.value)}
        />
      </div>
      <div className="grid gap-1.5">
        <Label htmlFor={`${id}-description`}>{t("project.description")}</Label>
        <Textarea
          id={`${id}-description`}
          value={values.description}
          rows={2}
          maxLength={2000}
          disabled={disabled}
          placeholder={t("project.descriptionPlaceholder")}
          onChange={(event) => set("description", event.target.value)}
        />
      </div>
      <div className="grid gap-1.5">
        <Label htmlFor={`${id}-tags`}>{t("project.tags")}</Label>
        <TagInput id={`${id}-tags`} value={values.tags} disabled={disabled} onChange={(tags) => set("tags", tags)} />
      </div>
      <div className="grid gap-4 sm:grid-cols-[1fr_10rem]">
        <div className="grid gap-1.5">
          <Label htmlFor={`${id}-source`}>{t("project.sourceUrl")}</Label>
          <Input
            id={`${id}-source`}
            type="url"
            value={values.source_url}
            disabled={disabled}
            placeholder={t("project.sourceUrlPlaceholder")}
            onChange={(event) => set("source_url", event.target.value)}
          />
        </div>
        <div className="grid gap-1.5">
          <Label htmlFor={`${id}-license`}>{t("project.license")}</Label>
          <Input
            id={`${id}-license`}
            value={values.license}
            maxLength={100}
            disabled={disabled}
            placeholder={t("project.licensePlaceholder")}
            onChange={(event) => set("license", event.target.value)}
          />
        </div>
      </div>
    </div>
  )
}
