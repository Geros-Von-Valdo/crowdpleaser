import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { t } from "../i18n";
import { fmtEta, type StepView } from "../format";

export interface ProfileSummary {
  id: number;
  username: string;
  displayName: string | null;
  avatarUrl: string | null;
  lastSyncedAt: string | null;
  watchedCount: number;
  watchlistCount: number;
}

export interface Suggested {
  username: string;
  displayName: string | null;
  avatarUrl: string | null;
  mutual: boolean;
}

export interface SyncProgress {
  username: string;
  stage: "profile" | "watched" | "watchlist" | "saving" | "done";
  page: number;
  count: number;
  expected: number | null;
}

const SYNC_ORDER = ["profile", "watched", "watchlist", "saving"] as const;
const SYNC_WEIGHT: Record<(typeof SYNC_ORDER)[number], number> = { profile: 0.05, watched: 0.5, watchlist: 0.4, saving: 0.05 };

/** Início de cada etapa por usuário: base da estimativa de tempo restante. */
const stageStart: Record<string, Record<string, number>> = {};

export function noteStage(p: SyncProgress) {
  const m = (stageStart[p.username] ??= {});
  m[p.stage] ??= Date.now();
  if (p.stage === "done") delete stageStart[p.username];
}

/** Etapas da sincronização de um perfil, com porcentagem e tempo estimado por etapa. */
export function syncSteps(p: SyncProgress): { steps: StepView[]; pct: number | null; current: StepView | null } {
  const cur = p.stage === "done" ? SYNC_ORDER.length : SYNC_ORDER.indexOf(p.stage as (typeof SYNC_ORDER)[number]);
  const steps: StepView[] = SYNC_ORDER.map((id, i) => {
    const state: StepView["state"] = i < cur ? "done" : i === cur ? "active" : "pending";
    let pct: number | null = null;
    let detail: string | undefined;
    if (state === "active" && (id === "watched" || id === "watchlist")) {
      const parts = [
        p.expected ? t("sync.items", { count: p.count, expected: p.expected, page: p.page }) : t("sync.itemsNoTotal", { count: p.count, page: p.page }),
      ];
      if (p.expected) {
        pct = Math.min(99, (p.count / p.expected) * 100);
        const started = stageStart[p.username]?.[id];
        const elapsed = started ? (Date.now() - started) / 1000 : 0;
        if (p.count > 0 && elapsed > 2) {
          const eta = fmtEta(((p.expected - p.count) * elapsed) / p.count);
          if (eta) parts.push(eta);
        }
      }
      detail = parts.join(" · ");
    }
    return { id, label: t(`sync.steps.${id}`), state, pct, detail };
  });
  let acc = 0;
  for (const s of steps) {
    const w = SYNC_WEIGHT[s.id as (typeof SYNC_ORDER)[number]];
    if (s.state === "done") acc += w;
    else if (s.state === "active") acc += w * ((s.pct ?? 0) / 100);
  }
  const pct = p.stage === "done" ? 100 : Math.min(99, Math.round(acc * 100));
  return { steps, pct, current: steps.find((s) => s.state === "active") ?? null };
}

export function describeProgress(p: SyncProgress): string {
  const { current } = syncSteps(p);
  return current ? `${current.label}${current.detail ? ": " + current.detail : ""}` : t("sync.done");
}

export function progressPct(p: SyncProgress): number | null {
  return syncSteps(p).pct;
}

export const useProfilesStore = defineStore("profiles", () => {
  const profiles = ref<ProfileSummary[]>([]);
  /** username (minúsculo) → último progresso, enquanto estiver sincronizando */
  const syncing = ref<Record<string, SyncProgress>>({});
  const error = ref<string | null>(null);
  /** perfil principal ("eu"): base das sugestões de perfis */
  const mainId = ref<number | null>(null);
  const main = computed(() => profiles.value.find((p) => p.id === mainId.value) ?? null);
  /** perfil principal primeiro; os demais na ordem de cadastro */
  const ordered = computed(() => [...profiles.value].sort((a, b) => Number(b.id === mainId.value) - Number(a.id === mainId.value)));
  const others = computed(() => ordered.value.filter((p) => p.id !== mainId.value));
  let unlisten: UnlistenFn | null = null;

  async function init() {
    if (!unlisten) {
      unlisten = await listen<SyncProgress>("sync-progress", (e) => {
        noteStage(e.payload);
        syncing.value = { ...syncing.value, [e.payload.username]: e.payload };
      });
    }
    await load();
  }

  async function load() {
    profiles.value = await invoke<ProfileSummary[]>("list_profiles");
    try {
      const v = await invoke<string | null>("get_setting", { key: "main_profile_id" });
      const id = v ? Number(v) : null;
      mainId.value = id !== null && profiles.value.some((p) => p.id === id) ? id : null;
    } catch {
      mainId.value = null;
    }
    // sem principal definido, o primeiro perfil adicionado assume o papel (dá para trocar a qualquer momento)
    if (mainId.value === null && profiles.value.length) await setMain(profiles.value[0].id);
  }

  async function setMain(id: number) {
    mainId.value = id;
    try {
      await invoke("set_setting", { key: "main_profile_id", value: String(id) });
    } catch (e) {
      error.value = String(e);
    }
  }

  async function run(username: string, task: () => Promise<unknown>) {
    error.value = null;
    syncing.value = { ...syncing.value, [username]: { username, stage: "profile", page: 0, count: 0, expected: null } };
    try {
      await task();
      await load();
    } catch (e) {
      error.value = String(e);
    } finally {
      const { [username]: _, ...rest } = syncing.value;
      syncing.value = rest;
    }
  }

  /** `input` pode ser URL ou username. Retorna true se deu certo. */
  async function add(input: string): Promise<boolean> {
    const key = input.trim().replace(/^.*letterboxd\.com\//i, "").replace(/^[@/]+/, "").split(/[/?#]/)[0].toLowerCase();
    await run(key, () => invoke("add_profile", { input }));
    return error.value === null;
  }

  async function resync(p: ProfileSummary) {
    await run(p.username, () => invoke("sync_profile", { id: p.id }));
  }

  async function remove(p: ProfileSummary) {
    error.value = null;
    try {
      await invoke("remove_profile", { id: p.id });
      await load();
    } catch (e) {
      error.value = String(e);
    }
  }

  return { profiles, syncing, error, mainId, main, ordered, others, setMain, init, load, add, resync, remove };
});
