import { screen } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { describe, expect, it, vi } from "vitest"

import { renderWithProviders } from "@/test/render"
import type { ProjectSummary } from "@/lib/types"

import { ProjectCard } from "./project-card"

const project: ProjectSummary = {
  id: "0190",
  slug: "v8-engine",
  name: "V8 engine",
  description: "Working scale model",
  tags: ["car", "engine", "mechanics", "scale", "v8"],
  file_count: 3,
  formats: ["stl", "3mf", "step", "gcode"],
  cover_file_id: 12,
  created_at: "2026-01-01T00:00:00Z",
  updated_at: "2026-01-02T00:00:00Z",
}

describe("ProjectCard", () => {
  it("shows the project summary", () => {
    renderWithProviders(<ProjectCard project={project} />)
    expect(screen.getByRole("heading", { name: "V8 engine" })).toBeInTheDocument()
    expect(screen.getByText("Working scale model")).toBeInTheDocument()
    expect(screen.getByText("3 files")).toBeInTheDocument()
    expect(screen.getByRole("link", { name: "V8 engine" })).toHaveAttribute("href", "/projects/v8-engine")
    expect(document.querySelector("img")).toHaveAttribute("src", "/api/files/12/thumbnail")
  })

  it("limits tags and formats", () => {
    renderWithProviders(<ProjectCard project={project} />)
    expect(screen.getByRole("button", { name: "#car" })).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "#v8" })).not.toBeInTheDocument()
    expect(screen.getAllByText("+1")).toHaveLength(2)
    expect(screen.getByText("stl")).toBeInTheDocument()
    expect(screen.queryByText("gcode")).not.toBeInTheDocument()
  })

  it("reports tag clicks", async () => {
    const onTagClick = vi.fn()
    renderWithProviders(<ProjectCard project={project} onTagClick={onTagClick} activeTags={(t) => t === "car"} />)
    await userEvent.click(screen.getByRole("button", { name: "#engine" }))
    expect(onTagClick).toHaveBeenCalledWith("engine")
    expect(screen.getByRole("button", { name: "#car" })).toHaveAttribute("data-variant", "default")
  })

  it("shows a placeholder without a cover", () => {
    renderWithProviders(<ProjectCard project={{ ...project, cover_file_id: null }} />)
    expect(document.querySelector("img")).toBeNull()
  })
})
