import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { api, errorText, onEvent } from "../api";
import type { PostersProgress } from "../types";

/** Busca de TODOS os pôsteres pendentes em segundo plano (etapa 2 dos detalhes). */
export const usePostersStore = defineStore("posters", () => {
  const progress = ref<PostersProgress>({ state: "idle", done: 0, total: 0, current: null, error: null, lastFinishedAt: null });
  const error = ref<string | null>(null);
  let unlisten: UnlistenFn | null = null;

  const running = computed(() => progress.value.state === "running");
  const pending = computed(() => Math.max(0, progress.value.total - progress.value.done));
  /** 0–100 */
  const pct = computed(() => (progress.value.total ? (progress.value.done / progress.value.total) * 100 : 0));
  /** estimativa grosseira: ~1 s por filme (pausa educada entre consultas) */
  const etaMinutes = computed(() => Math.max(1, Math.ceil(pending.value / 60)));

  async function init() {
    unlisten ??= await onEvent("posters-progress", (p) => (progress.value = p));
    await refresh();
  }

  async function refresh() {
    progress.value = await api.postersStatus();
  }

  async function start() {
    error.value = null;
    try {
      await api.startPosters();
      progress.value = { ...progress.value, state: "running" };
    } catch (e) {
      error.value = errorText(e);
    }
  }

  async function stop() {
    await api.stopPosters();
  }

  return { progress, error, running, pending, pct, etaMinutes, init, refresh, start, stop };
});
