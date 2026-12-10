import { defineStore } from "pinia";
import { ref } from "vue";
import { api, errorText } from "../api";
import type { DbStatus } from "../types";

/** Estado do banco local (tela de Configurações). */
export const useAppStore = defineStore("app", () => {
  const dbStatus = ref<DbStatus | null>(null);
  const error = ref<string | null>(null);

  async function loadDbStatus() {
    try {
      dbStatus.value = await api.dbStatus();
      error.value = null;
    } catch (e) {
      error.value = errorText(e);
    }
  }

  return { dbStatus, error, loadDbStatus };
});
