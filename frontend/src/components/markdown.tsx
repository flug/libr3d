import { lazy, Suspense } from "react"

import { cn } from "@/lib/utils"

// The Markdown parser is loaded with the first note displayed.
const MarkdownRenderer = lazy(() => import("@/components/markdown-renderer"))

/** Renders user Markdown (notes). Raw HTML is not rendered. */
export function Markdown({ children, className }: { children: string; className?: string }) {
  return (
    <Suspense fallback={<div className={cn("min-h-6 whitespace-pre-wrap text-sm", className)}>{children}</div>}>
      <MarkdownRenderer className={className}>{children}</MarkdownRenderer>
    </Suspense>
  )
}
