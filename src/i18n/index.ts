import { createI18n } from "vue-i18n";
import ptBR from "./pt-BR";
import en from "./en";
import fr from "./fr";
import { readLocal, STORAGE_KEYS, writeLocal } from "../lib/storage";

export const LOCALES = [
  { code: "pt-BR", label: "Português (Brasil)" },
  { code: "en", label: "English" },
  { code: "fr", label: "Français" },
] as const;
export type LocaleCode = (typeof LOCALES)[number]["code"];

function initial(): LocaleCode {
  const saved = readLocal(STORAGE_KEYS.locale);
  if (saved && LOCALES.some((l) => l.code === saved)) return saved as LocaleCode;
  const nav = (navigator.language || "en").toLowerCase();
  if (nav.startsWith("pt")) return "pt-BR";
  if (nav.startsWith("fr")) return "fr";
  return "en";
}

export const i18n = createI18n({
  legacy: false,
  locale: initial(),
  fallbackLocale: "en",
  messages: { "pt-BR": ptBR, en, fr },
});

export function setLocale(code: LocaleCode) {
  i18n.global.locale.value = code;
  document.documentElement.lang = code;
  writeLocal(STORAGE_KEYS.locale, code);
}

document.documentElement.lang = i18n.global.locale.value;
export const t = (key: string, params?: Record<string, unknown>) => i18n.global.t(key, params ?? {});
