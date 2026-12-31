import { keepPreviousData, useQuery } from "@tanstack/react-query"
import { CircleHelpIcon, HashIcon, SearchIcon, XIcon } from "lucide-react"
import { type KeyboardEvent, useEffect, useId, useLayoutEffect, useRef, useState } from "react"
import { useTranslation } from "react-i18next"
import { useLocation, useNavigate } from "react-router"

import { InputGroup, InputGroupAddon, InputGroupButton, InputGroupInput } from "@/components/ui/input-group"
import { Kbd } from "@/components/ui/kbd"
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover"
import { useDebouncedValue } from "@/hooks/use-debounced-value"
import { librarySearchUrl, useLibrarySearch } from "@/hooks/use-search-params-state"
import { api } from "@/lib/api"
import { applyTagCompletion, tagCompletionAt } from "@/lib/query-syntax"
import { cn } from "@/lib/utils"

const COMMIT_DELAY = 250

const EXAMPLES = [
  ["moteur v8", "text"],
  ['"v8 engine"', "phrase"],
  ["tags:car,engine", "tagsAll"],
  ["tags:car|truck", "tagsAny"],
  ["#car", "hash"],
  ["-tags:wip", "exclude"],
  ["ext:stl,3mf", "ext"],
] as const

function isEditable(target: EventTarget | null) {
  if (!(target instanceof HTMLElement)) return false
  return target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName)
}

/**
 * Search field of the header. Its value lives in the URL of the library page
 * (`/?q=...`) so that searches can be shared and the back button works.
 */
export function SearchBar({ className }: { className?: string }) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const location = useLocation()
  const { q, sort } = useLibrarySearch()
  const urlQuery = location.pathname === "/" ? q : ""

  const [value, setValue] = useState(urlQuery)
  const [caret, setCaret] = useState(urlQuery.length)
  const [focused, setFocused] = useState(false)
  const [dismissed, setDismissed] = useState(false)
  const [highlight, setHighlight] = useState(0)
  const inputRef = useRef<HTMLInputElement>(null)
  const committed = useRef(urlQuery)
  const timer = useRef<number | undefined>(undefined)
  const pendingCaret = useRef<number | null>(null)
  const listId = useId()

  // Moves the caret after a programmatic change, before the next key press.
  useLayoutEffect(() => {
    if (pendingCaret.current !== null) {
      inputRef.current?.setSelectionRange(pendingCaret.current, pendingCaret.current)
      pendingCaret.current = null
    }
  }, [value])

  // The URL changed (tag clicked, back button...): show its query.
  useEffect(() => {
    if (urlQuery !== committed.current) {
      window.clearTimeout(timer.current)
      committed.current = urlQuery
      setValue(urlQuery)
    }
  }, [urlQuery])

  useEffect(() => () => window.clearTimeout(timer.current), [])

  // "/" or Ctrl/Cmd+K focuses the search.
  useEffect(() => {
    const onKeyDown = (event: globalThis.KeyboardEvent) => {
      const shortcut =
        (event.key === "/" && !isEditable(event.target)) ||
        ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k")
      if (shortcut) {
        event.preventDefault()
        inputRef.current?.focus()
        inputRef.current?.select()
      }
    }
    window.addEventListener("keydown", onKeyDown)
    return () => window.removeEventListener("keydown", onKeyDown)
  }, [])

  const commit = (next: string) => {
    window.clearTimeout(timer.current)
    if (next.trim() === committed.current.trim() && location.pathname === "/") return
    committed.current = next.trim()
    navigate(librarySearchUrl(next, sort), { replace: location.pathname === "/" })
  }

  const update = (next: string, nextCaret = next.length) => {
    setValue(next)
    setCaret(nextCaret)
    setDismissed(false)
    setHighlight(0)
    window.clearTimeout(timer.current)
    timer.current = window.setTimeout(() => commit(next), COMMIT_DELAY)
  }

  const completion = focused && !dismissed ? tagCompletionAt(value, caret) : null
  const prefix = useDebouncedValue(completion ? completion.prefix : null, 120)
  const { data: suggestions = [] } = useQuery({
    queryKey: ["tags", "suggestions", prefix],
    queryFn: ({ signal }) => api.tags(prefix ?? "", 8, signal),
    enabled: prefix !== null,
    staleTime: 30_000,
    placeholderData: keepPreviousData,
  })
  const open = completion !== null && suggestions.length > 0

  const applySuggestion = (tag: string) => {
    if (!completion) return
    const next = applyTagCompletion(value, completion, tag)
    pendingCaret.current = next.caret
    update(next.value, next.caret)
    setDismissed(true)
  }

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (open && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
      event.preventDefault()
      const step = event.key === "ArrowDown" ? 1 : -1
      setHighlight((h) => (h + step + suggestions.length) % suggestions.length)
    } else if (open && (event.key === "Enter" || event.key === "Tab")) {
      event.preventDefault()
      applySuggestion(suggestions[Math.min(highlight, suggestions.length - 1)].name)
    } else if (event.key === "Enter") {
      commit(value)
    } else if (event.key === "Escape") {
      if (open) setDismissed(true)
      else if (value) update("")
      else inputRef.current?.blur()
    }
  }

  const syncCaret = () => setCaret(inputRef.current?.selectionStart ?? value.length)

  return (
    <div className={cn("relative w-full", className)}>
      <InputGroup className="h-9 bg-background">
        <InputGroupAddon>
          <SearchIcon />
        </InputGroupAddon>
        <InputGroupInput
          ref={inputRef}
          type="search"
          value={value}
          placeholder={t("search.placeholder")}
          aria-label={t("search.label")}
          role="combobox"
          aria-expanded={open}
          aria-controls={listId}
          aria-autocomplete="list"
          aria-activedescendant={open ? `${listId}-${highlight}` : undefined}
          autoComplete="off"
          spellCheck={false}
          onChange={(event) => update(event.target.value, event.target.selectionStart ?? undefined)}
          onKeyDown={onKeyDown}
          onKeyUp={syncCaret}
          onClick={syncCaret}
          onFocus={() => setFocused(true)}
          onBlur={() => setFocused(false)}
          className="[&::-webkit-search-cancel-button]:hidden"
        />
        <InputGroupAddon align="inline-end">
          {value ? (
            <InputGroupButton size="icon-xs" aria-label={t("search.clear")} onClick={() => update("")}>
              <XIcon />
            </InputGroupButton>
          ) : (
            <Kbd className="hidden sm:inline-flex">/</Kbd>
          )}
          <Popover>
            <PopoverTrigger asChild>
              <InputGroupButton size="icon-xs" aria-label={t("search.helpButton")}>
                <CircleHelpIcon />
              </InputGroupButton>
            </PopoverTrigger>
            <PopoverContent align="end" className="w-80">
              <div className="space-y-3">
                <div>
                  <p className="font-medium">{t("search.helpTitle")}</p>
                  <p className="mt-1 text-muted-foreground text-xs">{t("search.helpIntro")}</p>
                </div>
                <dl className="grid grid-cols-[auto_1fr] items-baseline gap-x-3 gap-y-1.5 text-xs">
                  {EXAMPLES.map(([example, key]) => (
                    <div key={key} className="contents">
                      <dt>
                        <button
                          type="button"
                          className="rounded bg-muted px-1.5 py-0.5 font-mono hover:bg-accent"
                          onClick={() => {
                            update(example)
                            commit(example)
                          }}
                        >
                          {example}
                        </button>
                      </dt>
                      <dd className="text-muted-foreground">{t(`search.examples.${key}`)}</dd>
                    </div>
                  ))}
                </dl>
              </div>
            </PopoverContent>
          </Popover>
        </InputGroupAddon>
      </InputGroup>
      {open && (
        <ul
          id={listId}
          role="listbox"
          aria-label={t("search.suggestions")}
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
                applySuggestion(tag.name)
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
