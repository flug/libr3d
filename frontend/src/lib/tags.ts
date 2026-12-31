/** Same rules as the server: lowercase, spaces become dashes, no `#`. */
export function normalizeTag(raw: string): string {
  return raw
    .trim()
    .replace(/^#+/, "")
    .replace(/[,|":]/g, "")
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
    .join("-")
    .slice(0, 48)
    .replace(/^-+|-+$/g, "")
}
