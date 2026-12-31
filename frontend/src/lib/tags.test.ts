import { describe, expect, it } from "vitest"

import { normalizeTag } from "./tags"

describe("normalizeTag", () => {
  it("normalizes like the server", () => {
    expect(normalizeTag("  Race Car ")).toBe("race-car")
    expect(normalizeTag("#V8")).toBe("v8")
    expect(normalizeTag('a,b|c"d:e')).toBe("abcde")
    expect(normalizeTag("Mécanique")).toBe("mécanique")
    expect(normalizeTag("汽车")).toBe("汽车")
  })

  it("limits the length", () => {
    expect(normalizeTag("x".repeat(60))).toHaveLength(48)
  })

  it("returns an empty string for separators only", () => {
    expect(normalizeTag(" # , ")).toBe("")
  })
})
