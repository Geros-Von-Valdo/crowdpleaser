import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { api, errorText, onEvent } from "../api";
import { t } from "../i18n";
import { fmtBytes, fmtEta, RateMeter, type StepView } from "../lib/format";
import type { ImdbCache, ImportPhase, ImportProgress } from "../types";

const ORDER: readonly ImportPhase[] = ["download", "compact", "basics", "ratings", "crew", "names", "lookup", "saving", "cast"];
/** Peso de cada etapa na barra geral (o download só conta se houve download de fato). */
const WEIGHT: Record<ImportPhase, number> = { download: 0.4, compact: 0.15, basics: 0.25, ratings: 0.06, crew: 0.08, names: 0.06, lookup: 0.05, saving: 0.03, cast: 0.2 };

/** Importação dos arquivos do IMDb (etapa 1 dos detalhes): progresso por etapa e cache em disco. */
export const useImdbStore = defineStore("imdb", () => {
  const progress = ref<ImportProgress>({
    state: "idle", phase: null, file: null, error: null, bytesDone: 0, bytesTotal: null, fileIndex: 0, fileCount: 5, matched: 0, total: 0, pending: 0, castPending: 0, lastFinishedAt: null,
  });
  const error = ref<string | null>(null);
  const cache = ref<ImdbCache | null>(null);
  /** houve download real nesta execução (e não só reaproveitamento dos arquivos) */
  const downloaded = ref(false);
  /** houve compactação nesta execução */
  const compacted = ref(false);
  const speed = ref(0);
  const meter = new RateMeter();
  let unlisten: UnlistenFn | null = null;

  const running = computed(() => progress.value.state === "running");
  /** nada a importar: todos os filmes já foram procurados e o elenco já foi lido */
  const upToDate = computed(() => progress.value.pending === 0 && progress.value.castPending === 0);

  function onProgress(p: ImportProgress) {
    if (p.state === "running") {
      if (p.phase === "download" && p.bytesTotal && p.bytesDone < p.bytesTotal) downloaded.value = true;
      if (p.phase === "compact") compacted.value = true;
      meter.sample(`${p.phase}:${p.fileIndex}`, p.bytesDone);
      speed.value = meter.speed;
    } else {
      meter.reset();
      speed.value = 0;
    }
    progress.value = p;
    if (p.state !== "running") loadCache();
  }

  function phasePct(phase: ImportPhase): number | null {
    const p = progress.value;
    if (p.phase !== phase || !p.bytesTotal) return null;
    return Math.min(100, (p.bytesDone / p.bytesTotal) * 100);
  }

  /** Etapas da importação, na ordem em que acontecem. */
  const steps = computed<StepView[]>(() => {
    const p = progress.value;
    const cur = p.phase === null ? -1 : ORDER.indexOf(p.phase);
    const finished = p.state === "finished";
    const failed = p.state === "error" || p.state === "stopped";
    return ORDER.map((id, i) => {
      let state: StepView["state"] = "pending";
      if (finished || (cur >= 0 && i < cur)) state = "done";
      else if (cur === i) state = failed ? "error" : p.state === "running" ? "active" : "pending";
      if (id === "download" && state === "done" && !downloaded.value) state = "skipped";
      if (id === "compact" && state === "done" && !compacted.value) state = "skipped";

      let pct: number | null = null;
      let detail: string | undefined;
      if (state === "active") {
        if (id === "compact") {
          const cnt = Math.max(p.fileIndex, 1);
          const cur1 = p.bytesTotal ? p.bytesDone / p.bytesTotal : 0;
          pct = Math.min(100, ((cnt - 1 + cur1) / p.fileCount) * 100);
          detail = t("imdb.fileDetail", { index: cnt, count: p.fileCount, name: p.file ?? "" });
        } else if (id === "download") {
          const cnt = Math.max(p.fileIndex, 1);
          const cur1 = p.bytesTotal ? p.bytesDone / p.bytesTotal : 0;
          pct = Math.min(100, ((cnt - 1 + cur1) / p.fileCount) * 100);
          const parts = [
            t("imdb.fileDetail", { index: cnt, count: p.fileCount, name: p.file ?? "" }),
            p.bytesTotal ? t("imdb.bytes", { done: fmtBytes(p.bytesDone), total: fmtBytes(p.bytesTotal) }) : fmtBytes(p.bytesDone),
          ];
          if (speed.value > 0) parts.push(`${fmtBytes(speed.value)}/s`);
          const eta = p.bytesTotal ? fmtEta(meter.eta(p.bytesTotal - p.bytesDone)) : null;
          if (eta) parts.push(eta);
          detail = parts.join(" · ");
        } else if (id === "lookup") {
          pct = phasePct(id);
          detail = t("imdb.lookupDetail", { done: p.bytesDone, total: p.bytesTotal ?? 0, found: p.matched });
        } else if (id === "cast") {
          pct = phasePct(id);
          detail = t("imdb.castDetail", { n: p.total });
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
        detail = t(id === "compact" ? "imdb.compactSkipped" : "imdb.skipped");
      } else if (state === "error" && p.error) {
        detail = errorText(p.error);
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
    const useCp = compacted.value || p.phase === "compact";
    const skip = (id: string) => (id === "download" && !useDl) || (id === "compact" && !useCp);
    const total = ORDER.reduce((s, id) => s + (skip(id) ? 0 : WEIGHT[id]), 0);
    let acc = 0;
    for (const s of steps.value) {
      if (skip(s.id)) continue;
      const w = WEIGHT[s.id as ImportPhase];
      if (s.state === "done" || s.state === "skipped") acc += w;
      else if (s.state === "active") acc += w * ((s.pct ?? 0) / 100);
    }
    return Math.min(99, Math.round((acc / total) * 100));
  });

  const activeStep = computed(() => steps.value.find((s) => s.state === "active") ?? null);

  async function init() {
    unlisten ??= await onEvent("imdb-progress", onProgress);
    await Promise.all([refresh(), loadCache()]);
  }

  async function refresh() {
    const p = await api.importStatus();
    if (!running.value || p.state === "running") progress.value = p;
  }

  async function loadCache() {
    try {
      cache.value = await api.imdbCacheInfo();
    } catch (e) {
      error.value = errorText(e);
    }
  }

  async function start() {
    error.value = null;
    downloaded.value = false;
    compacted.value = false;
    try {
      await api.startImport();
      progress.value = { ...progress.value, state: "running", phase: "download", file: null, error: null, bytesDone: 0, bytesTotal: null };
    } catch (e) {
      error.value = errorText(e);
    }
  }

  async function stop() {
    await api.stopImport();
  }

  async function retryUnmatched() {
    error.value = null;
    downloaded.value = false;
    compacted.value = false;
    try {
      await api.retryUnmatched();
      await refresh();
    } catch (e) {
      error.value = errorText(e);
    }
  }

  async function clearCache() {
    error.value = null;
    try {
      await api.clearImdbCache();
    } catch (e) {
      error.value = errorText(e);
    }
    await loadCache();
  }

  return { progress, error, running, upToDate, cache, steps, overallPct, activeStep, speed, init, refresh, loadCache, start, stop, retryUnmatched, clearCache };
});
