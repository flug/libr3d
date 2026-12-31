import { Route, Routes } from "react-router"

import { AppHeader } from "@/components/app-header"
import { LibraryPage } from "@/pages/library-page"
import { NotFoundPage } from "@/pages/not-found-page"
import { ProjectPage } from "@/pages/project-page"

export function App() {
  return (
    <div className="flex min-h-svh flex-col">
      <AppHeader />
      <Routes>
        <Route path="/" element={<LibraryPage />} />
        <Route path="/projects/:slug" element={<ProjectPage />} />
        <Route path="*" element={<NotFoundPage />} />
      </Routes>
    </div>
  )
}
