import { defineStore } from "pinia";
import { ref } from "vue";

/** Estado global de interface: o modal de downloads é aberto pela barra lateral e pela tela de Perfis. */
export const useUiStore = defineStore("ui", () => {
  const dataOpen = ref(false);
  // verdadeiro quando a janela nativa está sem moldura e a barra de título própria é exibida
  const customTitlebar = ref(false);
  return { dataOpen, customTitlebar };
});
