import { useTranslation } from "react-i18next"
import { Link } from "react-router"

import { Button } from "@/components/ui/button"
import { Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyTitle } from "@/components/ui/empty"

export function NotFoundPage() {
  const { t } = useTranslation()
  return (
    <main className="px-4 py-16">
      <Empty>
        <EmptyHeader>
          <EmptyDescription className="font-mono text-4xl">404</EmptyDescription>
          <EmptyTitle>{t("notFound.title")}</EmptyTitle>
        </EmptyHeader>
        <EmptyContent>
          <Button variant="outline" asChild>
            <Link to="/">{t("notFound.back")}</Link>
          </Button>
        </EmptyContent>
      </Empty>
    </main>
  )
}
