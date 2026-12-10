import { i18n, t } from "../i18n";
import type { AppError } from "../types";

export function isAppError(e: unknown): e is AppError {
  return typeof e === "object" && e !== null && typeof (e as { code?: unknown }).code === "string";
}

/** Texto de um erro do backend no idioma atual (chaves `errors.<code>` do i18n). */
export function describeError(e: AppError): string {
  const key = `errors.${e.code}`;
  if (!i18n.global.te(key)) return t("errors.unknown", { detail: JSON.stringify(e) });
  switch (e.code) {
    case "blocked":
      return t(key, { site: e.site, reason: t(`errors.blockReason.${e.reason}`) });
    case "coolingDown":
      return t(key, { site: e.site, minutes: Math.max(1, Math.ceil(e.seconds / 60)) });
    case "imdbRefresh":
      return t(key, { cause: describeError(e.cause) });
    default:
      return t(key, { ...e });
  }
}
