import { afterEach, describe, expect, it, vi } from "vitest"

import { api, ApiError, fetchFile } from "./api"

function mockFetch(response: Response) {
  const fetch = vi.fn<typeof globalThis.fetch>().mockResolvedValue(response)
  vi.stubGlobal("fetch", fetch)
  return fetch
}

afterEach(() => {
  vi.unstubAllGlobals()
})

describe("api", () => {
  it("builds search URLs", async () => {
    const fetch = mockFetch(Response.json({ items: [], next_cursor: null, total: 0 }))
    await api.searchProjects({ q: "tags:car,engine", sort: "name", cursor: "abc", limit: 24 })
    expect(fetch.mock.calls[0][0]).toBe("/api/projects?q=tags%3Acar%2Cengine&sort=name&cursor=abc&limit=24")
  })

  it("sends JSON bodies", async () => {
    const fetch = mockFetch(Response.json({ slug: "v8" }, { status: 201 }))
    await api.createProject({ name: "V8" })
    const init = fetch.mock.calls[0][1]!
    expect(init.method).toBe("POST")
    expect(new Headers(init.headers).get("Content-Type")).toBe("application/json")
    expect(init.body).toBe('{"name":"V8"}')
  })

  it("turns error bodies into ApiError", async () => {
    mockFetch(Response.json({ error: { code: "not_found", message: "project x" } }, { status: 404 }))
    const error = await api.project("x").catch((e: unknown) => e)
    expect(error).toBeInstanceOf(ApiError)
    expect(error).toMatchObject({ status: 404, code: "not_found", message: "project x" })
  })

  it("handles errors without a JSON body", async () => {
    mockFetch(new Response("too big", { status: 413, statusText: "Payload Too Large" }))
    await expect(api.info()).rejects.toMatchObject({ code: "payload_too_large" })
    mockFetch(new Response("", { status: 502, statusText: "Bad Gateway" }))
    await expect(api.info()).rejects.toMatchObject({ code: "http_error", status: 502 })
  })

  it("accepts empty responses", async () => {
    mockFetch(new Response(null, { status: 204 }))
    await expect(api.deleteFile(3)).resolves.toBeUndefined()
  })
})

describe("fetchFile", () => {
  it("reports download progress", async () => {
    const bytes = new Uint8Array(1000).fill(7)
    const body = new ReadableStream<Uint8Array>({
      start(controller) {
        controller.enqueue(bytes.slice(0, 400))
        controller.enqueue(bytes.slice(400))
        controller.close()
      },
    })
    mockFetch(new Response(body, { headers: { "Content-Length": "1000" } }))
    const progress: number[] = []
    const buffer = await fetchFile(1, (p) => progress.push(p))
    expect(new Uint8Array(buffer)).toEqual(bytes)
    expect(progress).toEqual([0.4, 1])
  })
})
