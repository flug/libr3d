import { useSearchParams } from "react-router"

import type { Sort } from "@/lib/types"

const SORTS: Sort[] = ["relevance", "updated", "created", "name"]

/** Search query and sort order of the library page, stored in the URL. */
export function useLibrarySearch() {
  const [params] = useSearchParams()
  const q = params.get("q") ?? ""
  const sortParam = params.get("sort") as Sort | null
  const sort = sortParam && SORTS.includes(sortParam) ? sortParam : undefined
  return { q, sort }
}

export function librarySearchUrl(q: string, sort?: Sort) {
  const params = new URLSearchParams()
  if (q.trim()) params.set("q", q.trim())
  if (sort) params.set("sort", sort)
  const search = params.toString()
  return search ? `/?${search}` : "/"
}
