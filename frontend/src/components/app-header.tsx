import { useMutation, useQueryClient } from "@tanstack/react-query"
import {
  BotIcon,
  CheckIcon,
  LanguagesIcon,
  MenuIcon,
  MonitorIcon,
  MoonIcon,
  PlusIcon,
  RefreshCwIcon,
  SunIcon,
} from "lucide-react"
import { useTheme } from "next-themes"
import { useState } from "react"
import { useTranslation } from "react-i18next"
import { Link } from "react-router"
import { toast } from "sonner"

import { CreateProjectDialog } from "@/components/create-project-dialog"
import { Logo } from "@/components/logo"
import { McpDialog } from "@/components/mcp-dialog"
import { SearchBar } from "@/components/search-bar"
import { Button } from "@/components/ui/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { useErrorMessage } from "@/hooks/use-error-message"
import { LANGUAGES } from "@/i18n"
import { api } from "@/lib/api"

function AppMenu() {
  const { t, i18n } = useTranslation()
  const { theme, setTheme } = useTheme()
  const queryClient = useQueryClient()
  const errorMessage = useErrorMessage()
  const [mcpOpen, setMcpOpen] = useState(false)

  const scan = useMutation({
    mutationFn: async () => {
      const id = toast.loading(t("menu.rescanning"))
      try {
        return await api.scan()
      } finally {
        toast.dismiss(id)
      }
    },
    onSuccess: (report) => {
      toast.success(
        t("menu.rescanDone", {
          added: report.projects_added,
          updated: report.projects_updated,
          removed: report.projects_removed,
        }),
        report.errors.length > 0 ? { description: t("menu.rescanErrors", { count: report.errors.length }) } : undefined,
      )
      void queryClient.invalidateQueries()
    },
    onError: (error) => toast.error(errorMessage(error)),
  })

  const language = LANGUAGES.find((l) => i18n.resolvedLanguage === l.code)?.code ?? "en"

  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button variant="ghost" size="icon" aria-label={t("menu.label")}>
            <MenuIcon />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="w-60">
          <DropdownMenuItem disabled={scan.isPending} onSelect={() => scan.mutate()}>
            <RefreshCwIcon className={scan.isPending ? "animate-spin" : undefined} />
            {t("menu.rescan")}
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={() => setMcpOpen(true)}>
            <BotIcon />
            {t("menu.mcp")}
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuSub>
            <DropdownMenuSubTrigger>
              {theme === "dark" ? <MoonIcon /> : theme === "light" ? <SunIcon /> : <MonitorIcon />}
              {t("menu.theme")}
            </DropdownMenuSubTrigger>
            <DropdownMenuSubContent>
              <DropdownMenuRadioGroup value={theme ?? "system"} onValueChange={setTheme}>
                <DropdownMenuRadioItem value="light">
                  <SunIcon />
                  {t("menu.light")}
                </DropdownMenuRadioItem>
                <DropdownMenuRadioItem value="dark">
                  <MoonIcon />
                  {t("menu.dark")}
                </DropdownMenuRadioItem>
                <DropdownMenuRadioItem value="system">
                  <MonitorIcon />
                  {t("menu.system")}
                </DropdownMenuRadioItem>
              </DropdownMenuRadioGroup>
            </DropdownMenuSubContent>
          </DropdownMenuSub>
          <DropdownMenuSub>
            <DropdownMenuSubTrigger>
              <LanguagesIcon />
              {t("menu.language")}
            </DropdownMenuSubTrigger>
            <DropdownMenuSubContent>
              {LANGUAGES.map((l) => (
                <DropdownMenuItem key={l.code} onSelect={() => void i18n.changeLanguage(l.code)} lang={l.code}>
                  <CheckIcon className={l.code === language ? undefined : "invisible"} />
                  {l.label}
                </DropdownMenuItem>
              ))}
            </DropdownMenuSubContent>
          </DropdownMenuSub>
          <DropdownMenuSeparator />
          <DropdownMenuLabel className="font-normal text-muted-foreground text-xs">
            libr3d {__APP_VERSION__}
          </DropdownMenuLabel>
        </DropdownMenuContent>
      </DropdownMenu>
      <McpDialog open={mcpOpen} onOpenChange={setMcpOpen} />
    </>
  )
}

export function AppHeader() {
  const { t } = useTranslation()
  return (
    <header className="sticky top-0 z-40 border-b bg-background/85 backdrop-blur supports-[backdrop-filter]:bg-background/70">
      <div className="mx-auto flex h-14 w-full max-w-[1800px] items-center gap-3 px-4 sm:px-6">
        <Link
          to="/"
          className="flex shrink-0 items-center gap-2 font-semibold tracking-tight"
          aria-label={t("app.name")}
        >
          <Logo className="size-7" />
          <span className="hidden md:inline">{t("app.name")}</span>
        </Link>
        <SearchBar className="mx-auto max-w-2xl" />
        <div className="flex shrink-0 items-center gap-1">
          <CreateProjectDialog
            trigger={
              <Button aria-label={t("project.new")}>
                <PlusIcon />
                <span className="hidden sm:inline">{t("project.new")}</span>
              </Button>
            }
          />
          <AppMenu />
        </div>
      </div>
    </header>
  )
}
