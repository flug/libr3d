import type { MeshInfo } from "@/lib/types"

const UNITS = ["B", "KB", "MB", "GB", "TB"]

export function formatBytes(bytes: number, locale?: string): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "—"
  let value = bytes
  let unit = 0
  while (value >= 1024 && unit < UNITS.length - 1) {
    value /= 1024
    unit++
  }
  const digits = unit === 0 || value >= 100 ? 0 : 1
  return `${new Intl.NumberFormat(locale, { maximumFractionDigits: digits }).format(value)} ${UNITS[unit]}`
}

export function formatDimensions(mesh: Pick<MeshInfo, "size_x" | "size_y" | "size_z">, locale?: string) {
  const format = new Intl.NumberFormat(locale, { maximumFractionDigits: 1 })
  return `${format.format(mesh.size_x)} × ${format.format(mesh.size_y)} × ${format.format(mesh.size_z)} mm`
}

export function formatNumber(value: number, locale?: string) {
  return new Intl.NumberFormat(locale).format(value)
}

const DIVISIONS: [number, Intl.RelativeTimeFormatUnit][] = [
  [60, "second"],
  [60, "minute"],
  [24, "hour"],
  [7, "day"],
  [4.34524, "week"],
  [12, "month"],
  [Number.POSITIVE_INFINITY, "year"],
]

/** "3 days ago", "il y a 3 jours", "3天前"... */
export function formatRelative(date: string | Date, locale?: string, now: Date = new Date()) {
  let duration = (new Date(date).getTime() - now.getTime()) / 1000
  const format = new Intl.RelativeTimeFormat(locale, { numeric: "auto" })
  for (const [amount, unit] of DIVISIONS) {
    if (Math.abs(duration) < amount) {
      return format.format(Math.round(duration), unit)
    }
    duration /= amount
  }
  return format.format(Math.round(duration), "year")
}

export function formatDate(date: string | Date, locale?: string) {
  return new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" }).format(new Date(date))
}
