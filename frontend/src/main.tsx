import "./index.css"
import "./i18n"

import { StrictMode } from "react"
import { createRoot } from "react-dom/client"

import { App } from "./app"
import { Providers } from "./providers"

const root = document.getElementById("root")
if (!root) throw new Error("missing #root element")

createRoot(root).render(
  <StrictMode>
    <Providers>
      <App />
    </Providers>
  </StrictMode>,
)
