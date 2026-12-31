import { cn } from "@/lib/utils"

/** libr3d mark: an isometric cube on a rounded square. */
export function Logo({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 32 32" fill="none" aria-hidden="true" className={cn("shrink-0", className)}>
      <rect width="32" height="32" rx="8" className="fill-primary" />
      <path
        d="M16 6.5 24.5 11v10L16 25.5 7.5 21V11L16 6.5Z M7.5 11 16 15.5 24.5 11M16 15.5v10"
        className="stroke-primary-foreground"
        strokeWidth="2"
        strokeLinejoin="round"
      />
    </svg>
  )
}
