import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface EnrichProgress {
  state: "idle" | "running" | "stopped" | "finished" | "blocked" | "error";
  done: number;
  total: number;
  current: string | null;
  message: string | null;
}

export const useEnrichStore = defineStore("enrich", () => {
  const progress = ref<EnrichProgress>({ state: "idle", done: 0, total: 0, current: null, message: null });
  const error = ref<string | null>(null);
  let unlisten: UnlistenFn | null = null;

  const running = computed(() => progress.value.state === "running");
  const pending = computed(() => Math.max(0, progress.value.total - progress.value.done));
  /** estimativa grosseira: ~1 s por filme (pausa educada entre consultas) */
  const etaMinutes = computed(() => Math.max(1, Math.ceil(pending.value / 60)));

  async function init() {
    if (!unlisten) {
      unlisten = await listen<EnrichProgress>("enrich-progress", (e) => {
        progress.value = e.payload;
      });
    }
    await refresh();
  }

  async function refresh() {
    progress.value = await invoke<EnrichProgress>("enrichment_status");
  }

  async function start() {
    error.value = null;
    try {
      await invoke("start_enrichment");
      progress.value = { ...progress.value, state: "running" };
    } catch (e) {
      error.value = String(e);
    }
  }

  async function stop() {
    await invoke("stop_enrichment");
  }

  return { progress, error, running, pending, etaMinutes, init, refresh, start, stop };
});
