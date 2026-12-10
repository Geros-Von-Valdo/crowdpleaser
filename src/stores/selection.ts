import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { readLocalJson, removeLocal, STORAGE_KEYS, writeLocal } from "../lib/storage";
import { useProfilesStore } from "./profiles";

function load(): number[] {
  const v = readLocalJson<unknown>(STORAGE_KEYS.inactiveProfiles, []);
  return Array.isArray(v) ? v.filter((x): x is number => typeof x === "number") : [];
}

/** Quais perfis estão "ativos" (usados em Análise e Grupo). Guardamos os DESativados: perfis novos entram ativos. */
export const useSelectionStore = defineStore("selection", () => {
  const profiles = useProfilesStore();
  const inactive = ref<number[]>(load());

  const activeProfiles = computed(() => profiles.ordered.filter((p) => !inactive.value.includes(p.id)));
  const activeIds = computed(() => activeProfiles.value.map((p) => p.id));

  function persist() {
    writeLocal(STORAGE_KEYS.inactiveProfiles, JSON.stringify(inactive.value));
  }

  const isActive = (id: number) => !inactive.value.includes(id);

  function toggle(id: number) {
    inactive.value = isActive(id) ? [...inactive.value, id] : inactive.value.filter((x) => x !== id);
    persist();
  }
  function all() {
    inactive.value = [];
    persist();
  }
  function none() {
    inactive.value = profiles.profiles.map((p) => p.id);
    persist();
  }

  /** Esquece a seleção (depois de "apagar tudo"). */
  function reset() {
    inactive.value = [];
    removeLocal(STORAGE_KEYS.inactiveProfiles);
  }

  return { inactive, activeProfiles, activeIds, isActive, toggle, all, none, reset };
});
