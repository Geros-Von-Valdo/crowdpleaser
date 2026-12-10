import { i18n } from "../i18n";

/** Datas do backend: "AAAA-MM-DD HH:MM:SS" em UTC (formato do `datetime('now')` do SQLite). */
export function parseUtc(s: string | null | undefined): Date | null {
  if (!s) return null;
  const d = new Date(s.replace(" ", "T") + "Z");
  return Number.isNaN(d.getTime()) ? null : d;
}

const locale = () => i18n.global.locale.value;

/** "há 2 horas", "2 hours ago", "il y a 2 heures"… no idioma atual. */
export function timeAgo(s: string | null | undefined, now = Date.now()): string {
  const d = parseUtc(s);
  if (!d) return "";
  const secs = Math.round((d.getTime() - now) / 1000);
  const units: [Intl.RelativeTimeFormatUnit, number][] = [
    ["year", 31_536_000],
    ["month", 2_592_000],
    ["week", 604_800],
    ["day", 86_400],
    ["hour", 3_600],
    ["minute", 60],
  ];
  const rtf = new Intl.RelativeTimeFormat(locale(), { numeric: "auto", style: "long" });
  for (const [unit, size] of units) {
    if (Math.abs(secs) >= size) return rtf.format(Math.round(secs / size), unit);
  }
  return rtf.format(0, "minute");
}

/** Só a data, curta ("05/12/2026"). */
export function shortDate(s: string | null | undefined): string {
  const d = parseUtc(s);
  return d ? d.toLocaleDateString(locale(), { dateStyle: "short" }) : "";
}

/** Data e hora completas, para tooltips. */
export function fullDate(s: string | null | undefined): string {
  const d = parseUtc(s);
  return d ? d.toLocaleString(locale(), { dateStyle: "medium", timeStyle: "short" }) : "";
}

export function daysSince(s: string | null | undefined, now = Date.now()): number | null {
  const d = parseUtc(s);
  return d ? (now - d.getTime()) / 86_400_000 : null;
}
