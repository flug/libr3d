import { screen, waitFor } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { beforeEach, describe, expect, it, vi } from "vitest"

import { api } from "@/lib/api"
import { renderWithProviders } from "@/test/render"

import { SearchBar } from "./search-bar"

beforeEach(() => {
  vi.spyOn(api, "tags").mockImplementation(async (prefix = "") =>
    [
      { name: "voiture", count: 20 },
      { name: "moteur", count: 2 },
      { name: "mécanique", count: 2 },
    ].filter((t) => t.name.startsWith(prefix)),
  )
})

const location = () => decodeURIComponent(screen.getByTestId("location").textContent ?? "")

describe("SearchBar", () => {
  it("shows the query of the URL", () => {
    renderWithProviders(<SearchBar />, { route: "/?q=tags%3Acar" })
    expect(screen.getByRole("combobox")).toHaveValue("tags:car")
  })

  it("writes the query to the URL", async () => {
    renderWithProviders(<SearchBar />)
    await userEvent.type(screen.getByRole("combobox"), "v8 engine{Enter}")
    expect(location()).toBe("/?q=v8+engine")
  })

  it("completes tags with the keyboard", async () => {
    const user = userEvent.setup()
    renderWithProviders(<SearchBar />)
    const input = screen.getByRole("combobox")
    await user.type(input, "tags:vo")
    const option = await screen.findByRole("option", { name: /voiture/ })
    expect(option).toHaveAttribute("aria-selected", "true")
    await user.keyboard("{Enter}")
    expect(input).toHaveValue("tags:voiture")
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument()

    await user.type(input, ",m")
    await screen.findByRole("option", { name: /moteur/ })
    await user.keyboard("{Enter}")
    expect(input).toHaveValue("tags:voiture,moteur")
    await user.keyboard("{Enter}")
    await waitFor(() => expect(location()).toBe("/?q=tags:voiture,moteur"))
  })

  it("closes suggestions with Escape, then clears", async () => {
    const user = userEvent.setup()
    renderWithProviders(<SearchBar />)
    const input = screen.getByRole("combobox")
    await user.type(input, "#mo")
    await screen.findByRole("listbox")
    await user.keyboard("{Escape}")
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument()
    await user.keyboard("{Escape}")
    expect(input).toHaveValue("")
  })

  it("focuses with the / shortcut", async () => {
    renderWithProviders(<SearchBar />)
    await userEvent.keyboard("/")
    expect(screen.getByRole("combobox")).toHaveFocus()
  })
})
