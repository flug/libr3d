import { BoxIcon, FilesIcon } from "lucide-react"
import { useState } from "react"
import { useTranslation } from "react-i18next"
import { Link } from "react-router"

import { Badge } from "@/components/ui/badge"
import { fileUrls } from "@/lib/api"
import { formatRelative } from "@/lib/format"
import type { ProjectSummary } from "@/lib/types"
import { cn } from "@/lib/utils"

interface ProjectCardProps {
  project: ProjectSummary
  /** Called when a tag is clicked (to filter the library). */
  onTagClick?: (tag: string) => void
  activeTags?: (tag: string) => boolean
}

const MAX_TAGS = 4
const MAX_FORMATS = 3

export function ProjectCard({ project, onTagClick, activeTags }: ProjectCardProps) {
  const { t, i18n } = useTranslation()
  const [imageFailed, setImageFailed] = useState(false)
  const href = `/projects/${encodeURIComponent(project.slug)}`
  const cover = project.cover_file_id !== null && !imageFailed ? fileUrls.thumbnail(project.cover_file_id) : null

  return (
    <article className="group/project flex flex-col overflow-hidden rounded-xl bg-card text-card-foreground ring-1 ring-foreground/10 transition-shadow hover:shadow-lg hover:ring-foreground/20">
      <Link
        to={href}
        className="relative block aspect-[4/3] overflow-hidden bg-gradient-to-br from-muted/40 to-muted"
        // Same target as the title link: hidden from keyboards and screen readers.
        tabIndex={-1}
        aria-hidden="true"
      >
        {cover ? (
          <img
            src={cover}
            alt=""
            loading="lazy"
            decoding="async"
            onError={() => setImageFailed(true)}
            className="size-full object-contain p-3 transition-transform duration-300 group-hover/project:scale-[1.04]"
          />
        ) : (
          <div className="flex size-full items-center justify-center">
            <BoxIcon className="size-12 text-muted-foreground/30" strokeWidth={1.25} />
          </div>
        )}
        {project.formats.length > 0 && (
          <div className="absolute bottom-2 left-2 flex gap-1">
            {project.formats.slice(0, MAX_FORMATS).map((format) => (
              <span
                key={format}
                className="rounded-md bg-background/85 px-1.5 py-0.5 font-medium font-mono text-[10px] uppercase text-foreground shadow-xs backdrop-blur"
              >
                {format}
              </span>
            ))}
            {project.formats.length > MAX_FORMATS && (
              <span className="rounded-md bg-background/85 px-1.5 py-0.5 font-mono text-[10px] text-muted-foreground shadow-xs backdrop-blur">
                +{project.formats.length - MAX_FORMATS}
              </span>
            )}
          </div>
        )}
      </Link>
      <div className="flex flex-1 flex-col gap-2 p-3">
        <div className="min-w-0">
          <h3 className="truncate font-medium leading-tight">
            <Link to={href} className="hover:underline focus-visible:underline focus-visible:outline-none">
              {project.name}
            </Link>
          </h3>
          {project.description && (
            <p className="mt-1 line-clamp-2 text-muted-foreground text-xs">{project.description}</p>
          )}
        </div>
        {project.tags.length > 0 && (
          <div className="flex flex-wrap gap-1">
            {project.tags.slice(0, MAX_TAGS).map((tag) => (
              <Badge key={tag} asChild variant={activeTags?.(tag) ? "default" : "secondary"} className="cursor-pointer">
                <button type="button" onClick={() => onTagClick?.(tag)}>
                  #{tag}
                </button>
              </Badge>
            ))}
            {project.tags.length > MAX_TAGS && (
              <Badge variant="outline" className="text-muted-foreground">
                +{project.tags.length - MAX_TAGS}
              </Badge>
            )}
          </div>
        )}
        <div className={cn("mt-auto flex items-center justify-between gap-2 pt-1 text-muted-foreground text-xs")}>
          <span className="inline-flex items-center gap-1">
            <FilesIcon className="size-3.5" />
            {t("project.files", { count: project.file_count })}
          </span>
          <time dateTime={project.updated_at} title={new Date(project.updated_at).toLocaleString(i18n.language)}>
            {formatRelative(project.updated_at, i18n.language)}
          </time>
        </div>
      </div>
    </article>
  )
}

export function ProjectCardSkeleton() {
  return (
    <div className="flex flex-col overflow-hidden rounded-xl ring-1 ring-foreground/10">
      <div className="aspect-[4/3] animate-pulse bg-muted" />
      <div className="space-y-2 p-3">
        <div className="h-4 w-2/3 animate-pulse rounded bg-muted" />
        <div className="h-3 w-full animate-pulse rounded bg-muted" />
        <div className="h-3 w-1/3 animate-pulse rounded bg-muted" />
      </div>
    </div>
  )
}
