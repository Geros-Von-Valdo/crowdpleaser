import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { useProfilesStore } from "./profiles";

const KEY = "letterbox.inactiveProfiles";

function load(): number[] {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((x) => typeof x === "number") : [];
  } catch {
    return [];
  }
}

/** Quais perfis estão "ativos" (usados em Análise e Grupo). Guardamos os DESativados: perfis novos entram ativos. */
export const useSelectionStore = defineStore("selection", () => {
  const profiles = useProfilesStore();
  const inactive = ref<number[]>(load());

  const activeProfiles = computed(() => profiles.ordered.filter((p) => !inactive.value.includes(p.id)));
  const activeIds = computed(() => activeProfiles.value.map((p) => p.id));

  function persist() {
    try {
      localStorage.setItem(KEY, JSON.stringify(inactive.value));
    } catch {
      /* sem storage: só não lembra */
    }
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

  return { inactive, activeProfiles, activeIds, isActive, toggle, all, none };
});
