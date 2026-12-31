import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import {
  ArrowLeftIcon,
  ExternalLinkIcon,
  FolderIcon,
  MoreHorizontalIcon,
  PencilIcon,
  ScaleIcon,
  Trash2Icon,
} from "lucide-react"
import { useState } from "react"
import { useTranslation } from "react-i18next"
import { Link, useNavigate, useParams } from "react-router"
import { toast } from "sonner"

import { EditProjectDialog } from "@/components/edit-project-dialog"
import { FileDropzone } from "@/components/file-dropzone"
import { FileList } from "@/components/file-list"
import { FilePreview } from "@/components/file-preview"
import { NotesEditor } from "@/components/notes-editor"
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
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from "@/components/ui/dropdown-menu"
import { Empty, EmptyContent, EmptyHeader, EmptyTitle } from "@/components/ui/empty"
import { Skeleton } from "@/components/ui/skeleton"
import { useErrorMessage } from "@/hooks/use-error-message"
import { librarySearchUrl } from "@/hooks/use-search-params-state"
import { api, ApiError, uploadFiles } from "@/lib/api"
import { defaultPreviewFile } from "@/lib/files"
import { formatDate } from "@/lib/format"
import type { ProjectDetail } from "@/lib/types"

function safeUrl(url: string | null) {
  if (!url) return null
  try {
    const parsed = new URL(url)
    return parsed.protocol === "http:" || parsed.protocol === "https:" ? parsed : null
  } catch {
    return null
  }
}

function Details({ project }: { project: ProjectDetail }) {
  const { t, i18n } = useTranslation()
  const source = safeUrl(project.source_url)
  const rows: [string, React.ReactNode][] = [
    [
      t("project.folder"),
      <span key="folder" className="inline-flex items-center gap-1 font-mono text-xs">
        <FolderIcon className="size-3.5 text-muted-foreground" />
        {project.slug}/
      </span>,
    ],
  ]
  if (project.source_url) {
    rows.push([
      t("project.source"),
      source ? (
        <a
          key="source"
          href={source.href}
          target="_blank"
          rel="noreferrer noopener"
          className="inline-flex min-w-0 items-center gap-1 text-primary hover:underline"
        >
          <span className="truncate">{source.hostname}</span>
          <ExternalLinkIcon className="size-3 shrink-0" />
        </a>
      ) : (
        <span key="source" className="truncate">
          {project.source_url}
        </span>
      ),
    ])
  }
  if (project.license) {
    rows.push([
      t("project.license"),
      <span key="license" className="inline-flex items-center gap-1">
        <ScaleIcon className="size-3.5 text-muted-foreground" />
        {project.license}
      </span>,
    ])
  }
  rows.push([t("project.created"), formatDate(project.created_at, i18n.language)])
  rows.push([t("project.updated"), formatDate(project.updated_at, i18n.language)])

  return (
    <section aria-labelledby="details-title" className="rounded-xl p-4 ring-1 ring-foreground/10">
      <h2 id="details-title" className="mb-3 font-medium">
        {t("project.details")}
      </h2>
      <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
        {rows.map(([label, value]) => (
          <div key={label} className="contents">
            <dt className="text-muted-foreground">{label}</dt>
            <dd className="min-w-0 truncate text-right">{value}</dd>
          </div>
        ))}
      </dl>
    </section>
  )
}

function ProjectSkeleton() {
  return (
    <main className="mx-auto w-full max-w-[1600px] px-4 py-6 sm:px-6">
      <Skeleton className="h-4 w-20" />
      <Skeleton className="mt-4 h-8 w-72" />
      <Skeleton className="mt-2 h-4 w-96 max-w-full" />
      <div className="mt-6 grid gap-6 lg:grid-cols-[minmax(0,1fr)_22rem]">
        <Skeleton className="aspect-[4/3] w-full rounded-xl" />
        <Skeleton className="h-64 w-full rounded-xl" />
      </div>
    </main>
  )
}

export function ProjectPage() {
  const { slug = "" } = useParams()
  const { t } = useTranslation()
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const errorMessage = useErrorMessage()
  const [selectedId, setSelectedId] = useState<number | undefined>()
  const [editing, setEditing] = useState(false)
  const [deleting, setDeleting] = useState(false)
  const [uploadProgress, setUploadProgress] = useState<number | null>(null)

  const {
    data: project,
    error,
    isPending,
  } = useQuery({
    queryKey: ["project", slug],
    queryFn: () => api.project(slug),
    retry: (count, err) => !(err instanceof ApiError && err.status === 404) && count < 2,
  })

  const upload = useMutation({
    mutationFn: (files: File[]) => uploadFiles(slug, files, setUploadProgress),
    onMutate: () => setUploadProgress(0),
    onSuccess: (stored) => {
      toast.success(t("files.uploaded", { count: stored.length }))
      if (stored[0]) setSelectedId(stored[0].id)
      void queryClient.invalidateQueries({ queryKey: ["project", slug] })
      void queryClient.invalidateQueries({ queryKey: ["projects"] })
    },
    onError: (err) => toast.error(errorMessage(err)),
    onSettled: () => setUploadProgress(null),
  })

  const remove = useMutation({
    mutationFn: () => api.deleteProject(slug),
    onSuccess: () => {
      toast.success(t("project.deleted"))
      queryClient.removeQueries({ queryKey: ["project", slug] })
      void queryClient.invalidateQueries({ queryKey: ["projects"] })
      void queryClient.invalidateQueries({ queryKey: ["tags"] })
      navigate("/")
    },
    onError: (err) => toast.error(errorMessage(err)),
  })

  if (isPending) return <ProjectSkeleton />
  if (!project) {
    const notFound = error instanceof ApiError && error.status === 404
    return (
      <main className="px-4 py-16">
        <Empty>
          <EmptyHeader>
            <EmptyTitle>{notFound ? t("project.notFound") : errorMessage(error)}</EmptyTitle>
          </EmptyHeader>
          <EmptyContent>
            <Button variant="outline" asChild>
              <Link to="/">{t("notFound.back")}</Link>
            </Button>
          </EmptyContent>
        </Empty>
      </main>
    )
  }

  const selected = project.files.find((f) => f.id === selectedId) ?? defaultPreviewFile(project.files)

  return (
    <main className="mx-auto w-full max-w-[1600px] px-4 py-6 sm:px-6">
      <Button variant="ghost" size="sm" className="-ml-2 text-muted-foreground" asChild>
        <Link
          to="/"
          onClick={(event) => {
            // Keep the previous search when coming from the library.
            if (window.history.state?.idx > 0) {
              event.preventDefault()
              navigate(-1)
            }
          }}
        >
          <ArrowLeftIcon />
          {t("project.back")}
        </Link>
      </Button>

      <div className="mt-2 flex flex-wrap items-start justify-between gap-4">
        <div className="min-w-0 flex-1">
          <h1 className="break-words font-semibold text-2xl tracking-tight">{project.name}</h1>
          {project.description && <p className="mt-1 max-w-3xl text-muted-foreground">{project.description}</p>}
          {project.tags.length > 0 && (
            <div className="mt-3 flex flex-wrap gap-1.5">
              {project.tags.map((tag) => (
                <Badge key={tag} variant="secondary" asChild>
                  <Link to={librarySearchUrl(`tags:${tag}`)}>#{tag}</Link>
                </Badge>
              ))}
            </div>
          )}
        </div>
        <div className="flex gap-2">
          <Button variant="outline" onClick={() => setEditing(true)}>
            <PencilIcon />
            {t("project.edit")}
          </Button>
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button variant="outline" size="icon" aria-label={t("project.more")}>
                <MoreHorizontalIcon />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <DropdownMenuItem variant="destructive" onSelect={() => setDeleting(true)}>
                <Trash2Icon />
                {t("project.delete")}
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </div>

      <div className="mt-6 grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_24rem]">
        <FilePreview file={selected} className="aspect-[4/3] max-h-[72vh] min-w-0 lg:aspect-[16/10]" />
        <aside className="space-y-4 lg:col-start-2 lg:row-span-2 lg:row-start-1">
          <section aria-labelledby="files-title" className="space-y-3">
            <h2 id="files-title" className="font-medium">
              {t("files.title")}{" "}
              <span className="font-normal text-muted-foreground text-sm">({project.files.length})</span>
            </h2>
            <FileList project={project} selectedId={selected?.id} onSelect={(file) => setSelectedId(file.id)} />
            <FileDropzone
              compact
              disabled={upload.isPending}
              onFiles={(files) => upload.mutate(files)}
              status={
                uploadProgress !== null
                  ? t("files.uploading", { percent: Math.round(uploadProgress * 100) })
                  : undefined
              }
            />
          </section>
          <Details project={project} />
        </aside>
        <div className="min-w-0 lg:col-start-1">
          <NotesEditor project={project} />
        </div>
      </div>

      <EditProjectDialog key={String(editing)} project={project} open={editing} onOpenChange={setEditing} />
      <AlertDialog open={deleting} onOpenChange={setDeleting}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t("project.deleteTitle", { name: project.name })}</AlertDialogTitle>
            <AlertDialogDescription>{t("project.deleteDescription")}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("project.cancel")}</AlertDialogCancel>
            <AlertDialogAction variant="destructive" onClick={() => remove.mutate()}>
              {t("project.delete")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </main>
  )
}
