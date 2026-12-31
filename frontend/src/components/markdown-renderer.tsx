import ReactMarkdown from "react-markdown"
import remarkGfm from "remark-gfm"

import { cn } from "@/lib/utils"

/** Renders user Markdown (notes). Raw HTML is not rendered. */
export default function MarkdownRenderer({ children, className }: { children: string; className?: string }) {
  return (
    <div className={cn("prose prose-sm prose-neutral max-w-none dark:prose-invert", className)}>
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        components={{
          a: ({ node: _node, ...props }) => <a {...props} target="_blank" rel="noreferrer noopener" />,
        }}
      >
        {children}
      </ReactMarkdown>
    </div>
  )
}
