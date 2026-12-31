import { describe, expect, it } from "vitest"

import { LANGUAGES, resources } from "./index"

type Messages = { [key: string]: string | Messages }

const PLURAL_SUFFIX = /_(zero|one|two|few|many|other)$/

function flatten(messages: Messages, prefix = ""): Record<string, string> {
  return Object.entries(messages).reduce<Record<string, string>>((all, [key, value]) => {
    const path = prefix ? `${prefix}.${key}` : key
    return typeof value === "string" ? { ...all, [path]: value } : { ...all, ...flatten(value, path) }
  }, {})
}

const english = flatten(resources.en.translation as Messages)
const baseKeys = (keys: string[]) => [...new Set(keys.map((k) => k.replace(PLURAL_SUFFIX, "")))].sort()
const placeholders = (text: string) => [...text.matchAll(/\{\{\s*(\w+)/g)].map((m) => m[1]).sort()

describe.each(LANGUAGES.map((l) => l.code))("%s locale", (code) => {
  const messages = flatten(resources[code].translation as Messages)

  it("has the same keys as English", () => {
    expect(baseKeys(Object.keys(messages))).toEqual(baseKeys(Object.keys(english)))
  })

  it("has every plural form of the language", () => {
    const categories = new Intl.PluralRules(code).resolvedOptions().pluralCategories
    const plurals = baseKeys(Object.keys(messages).filter((k) => PLURAL_SUFFIX.test(k)))
    for (const key of plurals) {
      for (const category of categories) {
        expect(messages, `${key}_${category}`).toHaveProperty([`${key}_${category}`])
      }
    }
  })

  it("keeps the placeholders of English", () => {
    for (const [key, text] of Object.entries(messages)) {
      const reference = english[key] ?? english[key.replace(PLURAL_SUFFIX, "_other")]
      expect(placeholders(text), key).toEqual(placeholders(reference))
    }
  })

  it("has no empty message", () => {
    for (const [key, text] of Object.entries(messages)) {
      expect(text.trim(), key).not.toBe("")
    }
  })
})
