import { defineStore } from "pinia";
import { ref, watch } from "vue";
import { FOCUS_LEVELS, type FocusLevel } from "../lib/roulette";
import { readLocalJson, STORAGE_KEYS, writeLocal } from "../lib/storage";

interface Saved {
  extras?: unknown;
  focus?: string;
  unseenOnly?: boolean;
}

/**
 * Estado da roleta: sobrevive à troca de tela. Pessoas extras (sem Letterboxd), peso do
 * gosto e filtro ficam salvos neste computador.
 */
export const useRouletteStore = defineStore("roulette", () => {
  const saved = readLocalJson<Saved>(STORAGE_KEYS.roulette, {});
  const extras = ref<string[]>(Array.isArray(saved.extras) ? saved.extras.filter((x): x is string => typeof x === "string") : []);
  const focus = ref<FocusLevel>(FOCUS_LEVELS.some((l) => l.id === saved.focus) ? (saved.focus as FocusLevel) : "strong");
  const unseenOnly = ref(saved.unseenOnly ?? false);
  /** passo do fluxo: 1 roleta, 2 sugestões, 3 consulta */
  const step = ref<1 | 2 | 3>(1);
  /** chave de quem saiu (ver `Participant.key`) */
  const winner = ref<string | null>(null);
  /** giro atual da roda, em graus */
  const angle = ref(0);

  watch([extras, focus, unseenOnly], () =>
    writeLocal(
      STORAGE_KEYS.roulette,
      JSON.stringify({ extras: extras.value, focus: focus.value, unseenOnly: unseenOnly.value }),
    ),
  );

  function addExtra(name: string): boolean {
    const n = name.trim().replace(/\s+/g, " ").slice(0, 40);
    if (!n || extras.value.some((x) => x.toLowerCase() === n.toLowerCase())) return false;
    extras.value = [...extras.value, n];
    return true;
  }
  function removeExtra(name: string) {
    extras.value = extras.value.filter((x) => x !== name);
    if (winner.value === "x:" + name) winner.value = null;
  }

  return { extras, focus, unseenOnly, step, winner, angle, addExtra, removeExtra };
});
