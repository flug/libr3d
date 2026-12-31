import { keepPreviousData, useQuery } from "@tanstack/react-query"
import { HashIcon, XIcon } from "lucide-react"
import { type KeyboardEvent, useId, useState } from "react"
import { useTranslation } from "react-i18next"

import { useDebouncedValue } from "@/hooks/use-debounced-value"
import { api } from "@/lib/api"
import { normalizeTag } from "@/lib/tags"
import { cn } from "@/lib/utils"

interface TagInputProps {
  value: string[]
  onChange: (tags: string[]) => void
  disabled?: boolean
  id?: string
  className?: string
}

/** Tag chips with an input that suggests existing tags. */
export function TagInput({ value, onChange, disabled, id, className }: TagInputProps) {
  const { t } = useTranslation()
  const [draft, setDraft] = useState("")
  const [focused, setFocused] = useState(false)
  const [highlight, setHighlight] = useState(-1)
  const listId = useId()

  const prefix = useDebouncedValue(normalizeTag(draft), 120)
  const { data = [] } = useQuery({
    queryKey: ["tags", "suggestions", prefix],
    queryFn: ({ signal }) => api.tags(prefix, 8, signal),
    enabled: focused && prefix.length > 0,
    placeholderData: keepPreviousData,
    staleTime: 30_000,
  })
  const suggestions = data.filter((s) => !value.includes(s.name)).slice(0, 6)
  const open = focused && draft.trim().length > 0 && suggestions.length > 0

  const add = (raw: string) => {
    const tag = normalizeTag(raw)
    if (tag && !value.includes(tag)) onChange([...value, tag])
    setDraft("")
    setHighlight(-1)
  }

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (open && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
      event.preventDefault()
      const step = event.key === "ArrowDown" ? 1 : -1
      // -1 means "the typed text", then each suggestion in turn.
      setHighlight((h) => {
        const next = h + step
        if (next < -1) return suggestions.length - 1
        return next >= suggestions.length ? -1 : next
      })
    } else if (event.key === "Enter" || event.key === "," || (event.key === "Tab" && draft.trim())) {
      if (!draft.trim()) return
      event.preventDefault()
      add(open && highlight >= 0 && highlight < suggestions.length ? suggestions[highlight].name : draft)
    } else if (event.key === "Backspace" && !draft && value.length > 0) {
      onChange(value.slice(0, -1))
    } else if (event.key === "Escape") {
      setDraft("")
    }
  }

  return (
    <div className={cn("relative", className)}>
      <div
        className={cn(
          "flex min-h-8 w-full flex-wrap items-center gap-1 rounded-lg border border-input bg-transparent px-1.5 py-1 transition-colors focus-within:border-ring focus-within:ring-3 focus-within:ring-ring/50 dark:bg-input/30",
          disabled && "pointer-events-none opacity-50",
        )}
      >
        {value.map((tag) => (
          <span
            key={tag}
            className="inline-flex h-6 items-center gap-1 rounded-md bg-secondary pr-1 pl-2 text-secondary-foreground text-xs"
          >
            #{tag}
            <button
              type="button"
              className="rounded-sm p-0.5 text-muted-foreground hover:bg-background/60 hover:text-foreground"
              aria-label={t("project.removeTag", { tag })}
              onClick={() => onChange(value.filter((v) => v !== tag))}
            >
              <XIcon className="size-3" />
            </button>
          </span>
        ))}
        <input
          id={id}
          value={draft}
          disabled={disabled}
          placeholder={value.length === 0 ? t("project.tagsPlaceholder") : ""}
          className="h-6 min-w-24 flex-1 bg-transparent px-1 text-sm outline-none placeholder:text-muted-foreground"
          role="combobox"
          aria-expanded={open}
          aria-controls={listId}
          aria-autocomplete="list"
          aria-activedescendant={open && highlight >= 0 ? `${listId}-${highlight}` : undefined}
          autoComplete="off"
          onChange={(event) => {
            setDraft(event.target.value)
            setHighlight(-1)
          }}
          onKeyDown={onKeyDown}
          onFocus={() => setFocused(true)}
          onBlur={() => {
            setFocused(false)
            if (draft.trim()) add(draft)
          }}
        />
      </div>
      {open && (
        <ul
          id={listId}
          role="listbox"
          className="absolute inset-x-0 top-full z-50 mt-1 overflow-hidden rounded-lg bg-popover p-1 text-popover-foreground shadow-md ring-1 ring-foreground/10"
        >
          {suggestions.map((tag, index) => (
            <li
              key={tag.name}
              id={`${listId}-${index}`}
              role="option"
              aria-selected={index === highlight}
              className={cn(
                "flex cursor-pointer items-center gap-2 rounded-md px-2 py-1.5 text-sm",
                index === highlight && "bg-accent text-accent-foreground",
              )}
              onMouseEnter={() => setHighlight(index)}
              onMouseDown={(event) => {
                event.preventDefault()
                add(tag.name)
              }}
            >
              <HashIcon className="size-3.5 text-muted-foreground" />
              <span className="flex-1 truncate">{tag.name}</span>
              <span className="text-muted-foreground text-xs tabular-nums">{tag.count}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}
