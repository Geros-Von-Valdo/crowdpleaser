import { t } from "./i18n";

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
