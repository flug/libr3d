import { describe, expect, it } from "vitest"

import { formatBytes, formatDimensions, formatRelative } from "./format"

describe("formatBytes", () => {
  it("uses binary units", () => {
    expect(formatBytes(0, "en")).toBe("0 B")
    expect(formatBytes(1536, "en")).toBe("1.5 KB")
    expect(formatBytes(5 * 1024 * 1024, "en")).toBe("5 MB")
    expect(formatBytes(150 * 1024, "en")).toBe("150 KB")
  })

  it("follows the locale", () => {
    expect(formatBytes(1536, "fr")).toBe("1,5 KB")
  })

  it("handles invalid sizes", () => {
    expect(formatBytes(-1)).toBe("—")
    expect(formatBytes(Number.NaN)).toBe("—")
  })
})

describe("formatDimensions", () => {
  it("prints millimetres", () => {
    expect(formatDimensions({ size_x: 20, size_y: 10.25, size_z: 5 }, "en")).toBe("20 × 10.3 × 5 mm")
  })
})

describe("formatRelative", () => {
  const now = new Date("2026-06-15T12:00:00Z")

  it("picks the largest fitting unit", () => {
    expect(formatRelative("2026-06-15T11:59:30Z", "en", now)).toBe("30 seconds ago")
    expect(formatRelative("2026-06-15T09:00:00Z", "en", now)).toBe("3 hours ago")
    expect(formatRelative("2026-06-14T12:00:00Z", "en", now)).toBe("yesterday")
    expect(formatRelative("2026-06-01T12:00:00Z", "en", now)).toBe("2 weeks ago")
    expect(formatRelative("2024-06-15T12:00:00Z", "en", now)).toBe("2 years ago")
  })

  it("is translated", () => {
    expect(formatRelative("2026-06-12T12:00:00Z", "fr", now)).toBe("il y a 3 jours")
  })
})
