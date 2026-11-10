import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { t } from "../i18n";
import { fmtBytes, fmtEta, RateMeter, type StepView } from "../format";

export interface ImportProgress {
  state: "idle" | "running" | "finished" | "stopped" | "error";
  phase: "" | "download" | "basics" | "ratings" | "crew" | "names" | "saving";
  message: string | null;
  bytesDone: number;
  bytesTotal: number | null;
  fileIndex: number;
  fileCount: number;
  matched: number;
  total: number;
  pending: number;
}

export interface ImdbCache {
  files: { name: string; bytes: number }[];
  complete: boolean;
  totalBytes: number;
  ageDays: number | null;
  unmatched: number;
}

const ORDER = ["download", "basics", "ratings", "crew", "names", "saving"] as const;
type Phase = (typeof ORDER)[number];
/** Peso de cada etapa na barra geral (o download só conta se houve download de fato). */
const WEIGHT: Record<Phase, number> = { download: 0.4, basics: 0.3, ratings: 0.08, crew: 0.1, names: 0.07, saving: 0.05 };

export const useImdbStore = defineStore("imdb", () => {
  const progress = ref<ImportProgress>({
    state: "idle", phase: "", message: null, bytesDone: 0, bytesTotal: null, fileIndex: 0, fileCount: 4, matched: 0, total: 0, pending: 0,
  });
  const error = ref<string | null>(null);
  const cache = ref<ImdbCache | null>(null);
  /** houve download real nesta execução (e não só reaproveitamento dos arquivos) */
  const downloaded = ref(false);
  const speed = ref(0);
  const meter = new RateMeter();
  let unlisten: UnlistenFn | null = null;

  const running = computed(() => progress.value.state === "running");

  function onEvent(p: ImportProgress) {
    if (p.state === "running") {
      if (p.phase === "download" && p.bytesTotal && p.bytesDone < p.bytesTotal) downloaded.value = true;
      meter.sample(`${p.phase}:${p.fileIndex}`, p.bytesDone);
      speed.value = meter.speed;
    } else {
      meter.reset();
      speed.value = 0;
    }
    progress.value = p;
    if (p.state !== "running") loadCache();
  }

  function phasePct(phase: Phase): number | null {
    const p = progress.value;
    if (p.phase !== phase || !p.bytesTotal) return null;
    return Math.min(100, (p.bytesDone / p.bytesTotal) * 100);
  }

  /** Etapas da importação, na ordem em que acontecem. */
  const steps = computed<StepView[]>(() => {
    const p = progress.value;
    const cur = ORDER.indexOf(p.phase as Phase);
    const finished = p.state === "finished";
    const failed = p.state === "error" || p.state === "stopped";
    return ORDER.map((id, i) => {
      let state: StepView["state"] = "pending";
      if (finished || (cur >= 0 && i < cur)) state = "done";
      else if (cur === i) state = failed ? "error" : p.state === "running" ? "active" : "pending";
      if (id === "download" && state === "done" && !downloaded.value) state = "skipped";

      let pct: number | null = null;
      let detail: string | undefined;
      if (state === "active") {
        if (id === "download") {
          const cnt = Math.max(p.fileIndex, 1);
          const cur1 = p.bytesTotal ? p.bytesDone / p.bytesTotal : 0;
          pct = Math.min(100, ((cnt - 1 + cur1) / p.fileCount) * 100);
          const parts = [
            t("imdb.fileDetail", { index: cnt, count: p.fileCount, name: p.message ?? "" }),
            p.bytesTotal ? t("imdb.bytes", { done: fmtBytes(p.bytesDone), total: fmtBytes(p.bytesTotal) }) : fmtBytes(p.bytesDone),
          ];
          if (speed.value > 0) parts.push(`${fmtBytes(speed.value)}/s`);
          const eta = p.bytesTotal ? fmtEta(meter.eta(p.bytesTotal - p.bytesDone)) : null;
          if (eta) parts.push(eta);
          detail = parts.join(" · ");
        } else if (id === "saving") {
          pct = null;
          detail = t("imdb.matchedOf", { matched: p.matched, total: p.total });
        } else {
          pct = phasePct(id);
          if (p.bytesTotal) {
            const parts = [t("imdb.bytes", { done: fmtBytes(p.bytesDone), total: fmtBytes(p.bytesTotal) })];
            const eta = fmtEta(meter.eta(p.bytesTotal - p.bytesDone));
            if (eta) parts.push(eta);
            detail = parts.join(" · ");
          }
        }
      } else if (state === "skipped") {
        detail = t("imdb.skipped");
      } else if (state === "error" && p.message) {
        detail = p.message;
      }
      return { id, label: t(`imdb.steps.${id}`), state, pct, detail };
    });
  });

  /** Barra geral (0–100) ponderada pelo custo aproximado de cada etapa. */
  const overallPct = computed<number | null>(() => {
    const p = progress.value;
    if (p.state === "finished") return 100;
    if (p.state !== "running") return null;
    const useDl = downloaded.value || p.phase === "download";
    const total = ORDER.reduce((s, id) => s + (id === "download" && !useDl ? 0 : WEIGHT[id]), 0);
    let acc = 0;
    for (const s of steps.value) {
      if (s.id === "download" && !useDl) continue;
      const w = WEIGHT[s.id as Phase];
      if (s.state === "done" || s.state === "skipped") acc += w;
      else if (s.state === "active") acc += w * ((s.pct ?? 0) / 100);
    }
    return Math.min(99, Math.round((acc / total) * 100));
  });

  const activeStep = computed(() => steps.value.find((s) => s.state === "active") ?? null);

  async function init() {
    if (!unlisten) unlisten = await listen<ImportProgress>("imdb-progress", (e) => onEvent(e.payload));
    await Promise.all([refresh(), loadCache()]);
  }

  async function refresh() {
    const p = await invoke<ImportProgress>("import_status");
    if (!running.value || p.state === "running") progress.value = p;
  }

  async function loadCache() {
    try {
      cache.value = await invoke<ImdbCache>("imdb_cache_info");
    } catch (e) {
      error.value = String(e);
    }
  }

  async function start() {
    error.value = null;
    downloaded.value = false;
    try {
      await invoke("start_import");
      progress.value = { ...progress.value, state: "running", phase: "download", message: null, bytesDone: 0, bytesTotal: null };
    } catch (e) {
      error.value = String(e);
    }
  }

  async function stop() {
    await invoke("stop_import");
  }

  async function retryUnmatched() {
    error.value = null;
    downloaded.value = false;
    try {
      await invoke("retry_unmatched");
      await refresh();
    } catch (e) {
      error.value = String(e);
    }
  }

  async function clearCache() {
    error.value = null;
    try {
      await invoke("clear_imdb_cache");
    } catch (e) {
      error.value = String(e);
    }
    await loadCache();
  }

  return { progress, error, running, cache, steps, overallPct, activeStep, speed, init, refresh, loadCache, start, stop, retryUnmatched, clearCache };
});
