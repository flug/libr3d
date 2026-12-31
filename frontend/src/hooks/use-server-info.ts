import { useQuery } from "@tanstack/react-query"

import { api } from "@/lib/api"

/** Accepted extensions and upload limit, fetched once. */
export function useServerInfo() {
  return useQuery({ queryKey: ["info"], queryFn: api.info, staleTime: Number.POSITIVE_INFINITY })
}
