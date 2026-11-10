import { createI18n } from "vue-i18n";
import ptBR from "./pt-BR";
import en from "./en";
import fr from "./fr";

export const LOCALES = [
  { code: "pt-BR", label: "Português (Brasil)" },
  { code: "en", label: "English" },
  { code: "fr", label: "Français" },
] as const;
export type LocaleCode = (typeof LOCALES)[number]["code"];

const KEY = "letterbox.locale";

function initial(): LocaleCode {
  try {
    const saved = localStorage.getItem(KEY);
    if (saved && LOCALES.some((l) => l.code === saved)) return saved as LocaleCode;
  } catch {
    /* sem storage */
  }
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
  try {
    localStorage.setItem(KEY, code);
  } catch {
    /* ignore */
  }
}

document.documentElement.lang = i18n.global.locale.value;
export const t = (key: string, params?: Record<string, unknown>) => i18n.global.t(key, params ?? {});
