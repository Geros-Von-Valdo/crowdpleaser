import { t } from "../i18n";

/** Média ignorando valores ausentes; `null` se não houver nenhum. */
export function mean(xs: readonly (number | null)[]): number | null {
  const v = xs.filter((x): x is number => x !== null);
  return v.length ? v.reduce((a, b) => a + b, 0) / v.length : null;
}

/** 0–1 → "42%"; ausente → "—". */
export function fmtPct(x: number | null): string {
  return x === null ? "—" : Math.round(x * 100) + "%";
}

/** Nota em estrelas com 2 casas ("3.75★"); ausente → "—". */
export function fmtStars(x: number | null): string {
  return x === null ? "—" : x.toFixed(2) + "★";
}

/** Fatia de um total: "23%", com uma casa abaixo de 10% ("4.5%"); total zero → "—". */
export function fmtShare(n: number, total: number): string {
  if (total <= 0) return "—";
  const p = (n / total) * 100;
  return (p > 0 && p < 10 ? p.toFixed(1) : Math.round(p)) + "%";
}

/** Diferença de nota com sinal ("+0.40★", "−0.25★"); ausente → "—". */
export function fmtStarsDiff(x: number | null): string {
  if (x === null) return "—";
  const v = Math.abs(x) < 0.005 ? 0 : x;
  return (v > 0 ? "+" : v < 0 ? "−" : "±") + Math.abs(v).toFixed(2) + "★";
}

export function fmtBytes(n: number): string {
  if (n >= 1_073_741_824) return (n / 1_073_741_824).toFixed(2) + " GB";
  if (n >= 1_048_576) return (n / 1_048_576).toFixed(n >= 104_857_600 ? 0 : 1) + " MB";
  if (n >= 1024) return Math.round(n / 1024) + " KB";
  return n + " B";
}

/** "cerca de 2 min" a partir de segundos; null quando não há estimativa confiável. */
export function fmtEta(seconds: number | null | undefined): string | null {
  if (seconds === null || seconds === undefined || !Number.isFinite(seconds) || seconds < 0) return null;
  const time = seconds < 90 ? t("common.sec", { n: Math.max(1, Math.round(seconds)) }) : t("common.minutes", { n: Math.round(seconds / 60) });
  return t("common.etaLeft", { time });
}

/** Média móvel simples para velocidade (evita ETA que oscila a cada evento). */
export class RateMeter {
  private key = "";
  private t0 = 0;
  private v0 = 0;
  speed = 0;

  sample(key: string, value: number) {
    const now = Date.now();
    if (key !== this.key) {
      this.key = key;
      this.t0 = now;
      this.v0 = value;
      this.speed = 0;
      return;
    }
    const dt = (now - this.t0) / 1000;
    if (dt >= 1.5 && value > this.v0) this.speed = (value - this.v0) / dt;
  }

  eta(remaining: number): number | null {
    return this.speed > 0 ? remaining / this.speed : null;
  }

  reset() {
    this.key = "";
    this.speed = 0;
  }
}

export interface StepView {
  id: string;
  label: string;
  state: "pending" | "active" | "done" | "skipped" | "error";
  /** 0–100, ou null quando não há como medir */
  pct: number | null;
  detail?: string;
}
