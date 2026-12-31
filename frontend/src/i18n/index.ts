import i18n from "i18next"
import LanguageDetector from "i18next-browser-languagedetector"
import { initReactI18next } from "react-i18next"

import en from "./locales/en.json"
import fr from "./locales/fr.json"
import zh from "./locales/zh.json"

export const LANGUAGES = [
  { code: "en", label: "English" },
  { code: "fr", label: "Français" },
  { code: "zh", label: "中文" },
] as const

export type LanguageCode = (typeof LANGUAGES)[number]["code"]

export const resources = {
  en: { translation: en },
  fr: { translation: fr },
  zh: { translation: zh },
} as const

void i18n
  .use(LanguageDetector)
  .use(initReactI18next)
  .init({
    resources,
    fallbackLng: "en",
    supportedLngs: LANGUAGES.map((l) => l.code),
    nonExplicitSupportedLngs: true,
    load: "languageOnly",
    interpolation: { escapeValue: false },
    detection: {
      order: ["localStorage", "navigator", "htmlTag"],
      lookupLocalStorage: "libr3d.language",
      caches: ["localStorage"],
    },
  })

const syncHtmlLang = (lng: string) => {
  if (typeof document !== "undefined") {
    document.documentElement.lang = lng === "zh" ? "zh-CN" : lng
  }
}
syncHtmlLang(i18n.resolvedLanguage ?? "en")
i18n.on("languageChanged", syncHtmlLang)

export default i18n
