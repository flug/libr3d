import { describe, expect, it } from "vitest"

import { applyTagCompletion, hasTag, tagCompletionAt, tokenAt, toggleTag } from "./query-syntax"

describe("tokenAt", () => {
  it("returns the word around the caret", () => {
    expect(tokenAt("engine tags:car", 9)).toEqual({ start: 7, end: 15, text: "tags:car" })
    expect(tokenAt("engine tags:car", 3).text).toBe("engine")
  })

  it("keeps quoted spaces in one token", () => {
    expect(tokenAt('tags:"race car" x', 10).text).toBe('tags:"race car"')
  })
})

describe("tagCompletionAt", () => {
  it("completes the tag after tags:", () => {
    const value = "engine tags:vo"
    expect(tagCompletionAt(value, value.length)).toEqual({ prefix: "vo", from: 12, to: 14 })
  })

  it("completes the part after a separator", () => {
    const value = "tags:voiture,mo"
    expect(tagCompletionAt(value, value.length)).toMatchObject({ prefix: "mo", from: 13 })
    expect(tagCompletionAt("tags:car|tr", 11)).toMatchObject({ prefix: "tr", from: 9 })
  })

  it("supports tag:, -tags: and #", () => {
    expect(tagCompletionAt("tag:x", 5)?.prefix).toBe("x")
    expect(tagCompletionAt("-tags:wi", 8)).toMatchObject({ prefix: "wi", from: 6 })
    expect(tagCompletionAt("#mo", 3)).toMatchObject({ prefix: "mo", from: 1 })
    expect(tagCompletionAt("gear -#wi", 9)).toMatchObject({ prefix: "wi", from: 7 })
  })

  it("offers all tags right after the colon", () => {
    expect(tagCompletionAt("tags:", 5)?.prefix).toBe("")
  })

  it("ignores other words", () => {
    expect(tagCompletionAt("engine", 6)).toBeNull()
    expect(tagCompletionAt("ext:st", 6)).toBeNull()
  })

  it("replaces the whole part when the caret is in the middle", () => {
    const completion = tagCompletionAt("tags:voi,moteur", 7)
    expect(completion).toEqual({ prefix: "vo", from: 5, to: 8 })
  })
})

describe("applyTagCompletion", () => {
  it("inserts the tag and puts the caret after it", () => {
    const value = "engine tags:voi"
    const completion = tagCompletionAt(value, value.length)!
    expect(applyTagCompletion(value, completion, "voiture")).toEqual({ value: "engine tags:voiture", caret: 19 })
  })

  it("keeps what follows the completed part", () => {
    const value = "tags:vo,moteur v8"
    const completion = tagCompletionAt(value, 7)!
    expect(applyTagCompletion(value, completion, "voiture").value).toBe("tags:voiture,moteur v8")
  })

  it("quotes tags that contain separators", () => {
    const completion = tagCompletionAt("tags:ra", 7)!
    expect(applyTagCompletion("tags:ra", completion, "race car").value).toBe('tags:"race car"')
  })
})

describe("hasTag / toggleTag", () => {
  it("detects required tags", () => {
    expect(hasTag("engine tags:car,v8", "v8")).toBe(true)
    expect(hasTag("#Car", "car")).toBe(true)
    expect(hasTag("-tags:car", "car")).toBe(false)
    expect(hasTag("car", "car")).toBe(false)
  })

  it("adds a tag filter", () => {
    expect(toggleTag("", "car")).toBe("tags:car")
    expect(toggleTag("engine ", "car")).toBe("engine tags:car")
  })

  it("removes a tag and keeps the others", () => {
    expect(toggleTag("engine tags:car,v8", "car")).toBe("engine tags:v8")
    expect(toggleTag("tags:car|truck", "truck")).toBe("tags:car")
    expect(toggleTag("tags:car #v8", "car")).toBe("#v8")
    expect(toggleTag("#car engine", "car")).toBe("engine")
  })
})
