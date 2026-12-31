import { keepPreviousData, useInfiniteQuery, useQuery } from "@tanstack/react-query"
import { PackageOpenIcon, RefreshCwIcon, SearchXIcon } from "lucide-react"
import { useEffect, useRef } from "react"
import { useTranslation } from "react-i18next"
import { useNavigate } from "react-router"

import { CreateProjectDialog } from "@/components/create-project-dialog"
import { ProjectCard, ProjectCardSkeleton } from "@/components/project-card"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from "@/components/ui/empty"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import { useErrorMessage } from "@/hooks/use-error-message"
import { librarySearchUrl, useLibrarySearch } from "@/hooks/use-search-params-state"
import { api } from "@/lib/api"
import { hasTag, toggleTag } from "@/lib/query-syntax"
import type { Sort } from "@/lib/types"

const PAGE_SIZE = 24
const SORTS: Sort[] = ["relevance", "updated", "created", "name"]

export function LibraryPage() {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const errorMessage = useErrorMessage()
  const { q, sort } = useLibrarySearch()
  const hasText = q.trim().length > 0

  const projects = useInfiniteQuery({
    queryKey: ["projects", q, sort ?? null],
    queryFn: ({ pageParam, signal }) => api.searchProjects({ q, sort, cursor: pageParam, limit: PAGE_SIZE }, signal),
    initialPageParam: null as string | null,
    getNextPageParam: (last) => last.next_cursor,
    placeholderData: keepPreviousData,
  })
  const popularTags = useQuery({
    queryKey: ["tags", "popular"],
    queryFn: ({ signal }) => api.tags("", 16, signal),
  })

  const items = projects.data?.pages.flatMap((page) => page.items) ?? []
  const total = projects.data?.pages[0]?.total ?? 0
  const { hasNextPage, isFetchingNextPage, fetchNextPage } = projects

  // Infinite scroll: load the next page when the sentinel gets close.
  const sentinel = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const element = sentinel.current
    if (!element || !hasNextPage) return
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries[0]?.isIntersecting && !isFetchingNextPage) void fetchNextPage()
      },
      { rootMargin: "800px 0px" },
    )
    observer.observe(element)
    return () => observer.disconnect()
  }, [hasNextPage, isFetchingNextPage, fetchNextPage])

  const onTagClick = (tag: string) => navigate(librarySearchUrl(toggleTag(q, tag), sort))
  const isActiveTag = (tag: string) => hasTag(q, tag)
  const effectiveSort = sort ?? (hasText ? "relevance" : "updated")

  return (
    <main className="mx-auto w-full max-w-[1800px] px-4 py-6 sm:px-6">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="font-semibold text-xl tracking-tight">{t("library.title")}</h1>
          <p className="text-muted-foreground text-sm" aria-live="polite">
            {projects.isPending ? t("library.loading") : t("library.count", { count: total })}
          </p>
        </div>
        <Select
          value={effectiveSort}
          onValueChange={(value) => navigate(librarySearchUrl(q, value as Sort), { replace: true })}
        >
          <SelectTrigger className="w-48" aria-label={t("library.sort.label")}>
            <SelectValue />
          </SelectTrigger>
          <SelectContent align="end">
            {SORTS.filter((s) => s !== "relevance" || hasText).map((s) => (
              <SelectItem key={s} value={s}>
                {t(`library.sort.${s}`)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>

      {popularTags.data && popularTags.data.length > 0 && (
        <nav aria-label={t("library.popularTags")} className="scrollbar-none mt-4 flex gap-1.5 overflow-x-auto pb-1">
          {popularTags.data.map((tag) => (
            <Badge
              key={tag.name}
              asChild
              variant={isActiveTag(tag.name) ? "default" : "outline"}
              className="h-6 shrink-0 cursor-pointer px-2.5"
            >
              <button type="button" onClick={() => onTagClick(tag.name)} aria-pressed={isActiveTag(tag.name)}>
                #{tag.name}
                <span className="opacity-60 tabular-nums">{tag.count}</span>
              </button>
            </Badge>
          ))}
        </nav>
      )}

      {projects.isError && !projects.data ? (
        <Empty className="mt-10">
          <EmptyHeader>
            <EmptyTitle>{errorMessage(projects.error)}</EmptyTitle>
          </EmptyHeader>
          <EmptyContent>
            <Button variant="outline" onClick={() => void projects.refetch()}>
              <RefreshCwIcon />
              {t("library.loadMore")}
            </Button>
          </EmptyContent>
        </Empty>
      ) : projects.isPending ? (
        <ProjectGrid>
          {Array.from({ length: 12 }, (_, i) => (
            <ProjectCardSkeleton key={i} />
          ))}
        </ProjectGrid>
      ) : items.length === 0 ? (
        <Empty className="mt-10">
          <EmptyHeader>
            <EmptyMedia variant="icon">{q ? <SearchXIcon /> : <PackageOpenIcon />}</EmptyMedia>
            <EmptyTitle>{q ? t("library.noResultsTitle") : t("library.emptyTitle")}</EmptyTitle>
            <EmptyDescription>{q ? t("library.noResultsDescription") : t("library.emptyDescription")}</EmptyDescription>
          </EmptyHeader>
          <EmptyContent>
            {q ? (
              <Button variant="outline" onClick={() => navigate("/")}>
                {t("library.clearSearch")}
              </Button>
            ) : (
              <CreateProjectDialog />
            )}
          </EmptyContent>
        </Empty>
      ) : (
        <>
          <ProjectGrid busy={projects.isFetching && !isFetchingNextPage}>
            {items.map((project) => (
              <ProjectCard key={project.id} project={project} onTagClick={onTagClick} activeTags={isActiveTag} />
            ))}
            {isFetchingNextPage && Array.from({ length: 4 }, (_, i) => <ProjectCardSkeleton key={`more-${i}`} />)}
          </ProjectGrid>
          <div ref={sentinel} className="flex h-16 items-center justify-center text-muted-foreground text-sm">
            {isFetchingNextPage ? (
              <Spinner />
            ) : hasNextPage ? (
              <Button variant="ghost" size="sm" onClick={() => void fetchNextPage()}>
                {t("library.loadMore")}
              </Button>
            ) : (
              total > PAGE_SIZE && <span>{t("library.end")}</span>
            )}
          </div>
        </>
      )}
    </main>
  )
}

function ProjectGrid({ children, busy = false }: { children: React.ReactNode; busy?: boolean }) {
  return (
    <div
      aria-busy={busy}
      className="mt-5 grid grid-cols-2 gap-4 transition-opacity aria-busy:opacity-60 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5 2xl:grid-cols-6"
    >
      {children}
    </div>
  )
}
