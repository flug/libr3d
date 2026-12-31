// Helpers for the search bar syntax (see backend/src/search/query.rs):
// `tags:a,b` (all), `tags:a|b` (any), `#tag`, `-tags:x`, `-#x`, `ext:stl`.

const TAG_FILTER = /^(-?)(tags?:)(.*)$/i

export interface Token {
  start: number
  end: number
  text: string
}

/** Whitespace separated token around `caret` (quotes keep spaces together). */
export function tokenAt(value: string, caret: number): Token {
  let start = 0
  let quoted = false
  for (let i = 0; i < caret; i++) {
    const c = value[i]
    if (c === '"') quoted = !quoted
    else if (/\s/.test(c) && !quoted) start = i + 1
  }
  let end = caret
  while (end < value.length) {
    const c = value[end]
    if (c === '"') quoted = !quoted
    else if (/\s/.test(c) && !quoted) break
    end++
  }
  return { start, end, text: value.slice(start, end) }
}

export interface TagCompletion {
  /** Partial tag typed so far. */
  prefix: string
  /** Range of `value` replaced by the chosen tag. */
  from: number
  to: number
}

/** When the caret is inside a tag filter, the partial tag being typed. */
export function tagCompletionAt(value: string, caret: number): TagCompletion | null {
  const token = tokenAt(value, caret)
  const offset = caret - token.start
  const head = token.text.slice(0, offset)
  let valueStart: number
  const filter = TAG_FILTER.exec(head)
  if (filter) {
    valueStart = filter[1].length + filter[2].length
  } else if (head.startsWith("#") || head.startsWith("-#")) {
    valueStart = head.indexOf("#") + 1
  } else {
    return null
  }
  const typed = head.slice(valueStart)
  const lastSeparator = Math.max(typed.lastIndexOf(","), typed.lastIndexOf("|"))
  const partStart = valueStart + lastSeparator + 1
  // The completed part runs until the next separator after the caret.
  const rest = token.text.slice(offset)
  const nextSeparator = rest.search(/[,|]/)
  const partEnd = nextSeparator === -1 ? token.text.length : offset + nextSeparator
  return {
    prefix: token.text.slice(partStart, offset).replace(/"/g, ""),
    from: token.start + partStart,
    to: token.start + partEnd,
  }
}

function formatTag(tag: string) {
  return /[\s,|"]/.test(tag) ? `"${tag.replace(/"/g, "")}"` : tag
}

/**
 * Replaces the partial tag with `tag`; returns the new value and the caret,
 * placed right after the tag so that `,` adds another one.
 */
export function applyTagCompletion(value: string, completion: TagCompletion, tag: string) {
  const inserted = formatTag(tag)
  const before = value.slice(0, completion.from)
  return { value: `${before}${inserted}${value.slice(completion.to)}`, caret: before.length + inserted.length }
}

function tagsOf(token: string): string[] | null {
  const filter = TAG_FILTER.exec(token)
  if (!filter || filter[1]) return null
  return filter[3]
    .split(/[,|]/)
    .map((t) => t.replace(/"/g, "").trim().toLowerCase())
    .filter(Boolean)
}

/** True when `query` already requires `tag`. */
export function hasTag(query: string, tag: string): boolean {
  const wanted = tag.toLowerCase()
  return query.split(/\s+/).some((token) => tagsOf(token)?.includes(wanted) || token.toLowerCase() === `#${wanted}`)
}

/** Adds `tags:<tag>` to a query, or removes the tag when already present. */
export function toggleTag(query: string, tag: string): string {
  const wanted = tag.toLowerCase()
  if (!hasTag(query, tag)) {
    const trimmed = query.trim()
    return `${trimmed ? `${trimmed} ` : ""}tags:${formatTag(wanted)}`
  }
  return query
    .split(/\s+/)
    .flatMap((token) => {
      if (token.toLowerCase() === `#${wanted}`) return []
      const filter = TAG_FILTER.exec(token)
      if (!filter || filter[1]) return [token]
      // Keep the other tags of the filter.
      const groups = filter[3]
        .split(",")
        .map((group) =>
          group
            .split("|")
            .filter((t) => t.replace(/"/g, "").trim().toLowerCase() !== wanted)
            .join("|"),
        )
        .filter(Boolean)
      return groups.length ? [`${filter[2]}${groups.join(",")}`] : []
    })
    .filter(Boolean)
    .join(" ")
}
