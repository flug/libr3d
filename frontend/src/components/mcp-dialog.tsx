import { CheckIcon, CopyIcon } from "lucide-react"
import { useState } from "react"
import { useTranslation } from "react-i18next"

import { Button } from "@/components/ui/button"
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog"

const TOOLS = [
  "search_projects",
  "get_project",
  "create_project",
  "update_project",
  "upload_file",
  "get_file",
  "get_preview",
  "list_tags",
  "rescan_library",
]

function CopyBlock({ label, value }: { label: string; value: string }) {
  const { t } = useTranslation()
  const [copied, setCopied] = useState(false)
  return (
    <div className="space-y-1.5">
      <p className="font-medium text-sm">{label}</p>
      <div className="relative">
        <pre className="overflow-x-auto rounded-lg bg-muted py-2.5 pr-11 pl-3 font-mono text-xs leading-relaxed">
          {value}
        </pre>
        <Button
          variant="ghost"
          size="icon-xs"
          className="absolute top-2 right-2"
          aria-label={copied ? t("mcp.copied") : t("mcp.copy")}
          onClick={() => {
            void navigator.clipboard?.writeText(value).then(() => {
              setCopied(true)
              setTimeout(() => setCopied(false), 1500)
            })
          }}
        >
          {copied ? <CheckIcon /> : <CopyIcon />}
        </Button>
      </div>
    </div>
  )
}

export function McpDialog({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  const { t } = useTranslation()
  const url = `${window.location.origin}/mcp`
  const stdio = JSON.stringify(
    {
      mcpServers: {
        libr3d: { command: "libr3d", args: ["--library", "/path/to/library", "mcp"] },
      },
    },
    null,
    2,
  )

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>{t("mcp.title")}</DialogTitle>
          <DialogDescription>{t("mcp.description")}</DialogDescription>
        </DialogHeader>
        <div className="min-w-0 space-y-4">
          <div className="space-y-1">
            <CopyBlock label={t("mcp.http")} value={url} />
            <p className="text-muted-foreground text-xs">{t("mcp.httpHint")}</p>
          </div>
          <CopyBlock label={t("mcp.claudeCode")} value={`claude mcp add --transport http libr3d ${url}`} />
          <div className="space-y-1">
            <p className="text-muted-foreground text-xs">{t("mcp.stdioHint")}</p>
            <CopyBlock label={t("mcp.stdio")} value={stdio} />
          </div>
          <p className="rounded-lg border border-dashed p-2.5 text-muted-foreground text-xs">{t("mcp.token")}</p>
          <div className="space-y-1.5">
            <p className="font-medium text-sm">{t("mcp.tools")}</p>
            <div className="flex flex-wrap gap-1">
              {TOOLS.map((tool) => (
                <code key={tool} className="rounded bg-muted px-1.5 py-0.5 text-[11px]">
                  {tool}
                </code>
              ))}
            </div>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  )
}
