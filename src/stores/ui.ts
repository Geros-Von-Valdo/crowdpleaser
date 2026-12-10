import { defineStore } from "pinia";
import { ref } from "vue";

/** Estado global de interface: modais abertos por várias telas ficam aqui e são montados no App. */
export const useUiStore = defineStore("ui", () => {
  /** modal de downloads (perfis, IMDb, pôsteres) */
  const dataOpen = ref(false);
  /** modal de configurações, por cima da tela atual */
  const settingsOpen = ref(false);
  /** perfis sugeridos (montado no App: fechar e reabrir mantém a lista e a fila) */
  const suggestOpen = ref(false);
  /** lista de filmes sem dados do IMDb: `profileId` null = todos os perfis */
  const missing = ref<{ open: boolean; profileId: number | null }>({ open: false, profileId: null });
  // verdadeiro quando a janela nativa está sem moldura e a barra de título própria é exibida
  const customTitlebar = ref(false);

  function showMissing(profileId: number | null) {
    missing.value = { open: true, profileId };
  }

  return { dataOpen, settingsOpen, suggestOpen, missing, customTitlebar, showMissing };
});
