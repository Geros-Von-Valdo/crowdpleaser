import { defineStore } from "pinia";
import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";

export interface DbStatus {
  schemaVersion: number;
  dbPath: string;
  tables: Record<string, number>;
}

export const useAppStore = defineStore("app", () => {
  const dbStatus = ref<DbStatus | null>(null);
  const error = ref<string | null>(null);

  async function loadDbStatus() {
    try {
      dbStatus.value = await invoke<DbStatus>("db_status");
      error.value = null;
    } catch (e) {
      error.value = String(e);
    }
  }

  return { dbStatus, error, loadDbStatus };
});
