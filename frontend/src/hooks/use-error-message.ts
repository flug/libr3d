import { useCallback } from "react"
import { useTranslation } from "react-i18next"

import { ApiError } from "@/lib/api"

/** Translates API errors using their stable code. */
export function useErrorMessage() {
  const { t } = useTranslation()
  return useCallback(
    (error: unknown) => {
      if (error instanceof ApiError) {
        return t(`errors.${error.code}`, { defaultValue: t("errors.generic") })
      }
      return t("errors.generic")
    },
    [t],
  )
}
