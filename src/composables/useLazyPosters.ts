import { onMounted, onUnmounted, watch, type Ref } from "vue";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { api, errorText, onEvent } from "../api";

/** O que os pôsteres sob demanda precisam de um filme. */
type PosterFilm = { id: number; posterUrl: string | null; hasDetails: boolean };

/**
 * Pôsteres sob demanda: pede ao backend só os filmes visíveis (uma chamada nova cancela a anterior,
 * então trocar de página ou de gênero prioriza o que está na tela) e aplica cada pôster que chega
 * (`poster-ready`) às listas em `targets`.
 */
export function useLazyPosters<T extends PosterFilm>(
  visible: Ref<readonly T[]>,
  targets: () => (T[] | undefined | null)[],
  onError?: (e: string | null) => void,
) {
  let unlisten: UnlistenFn | null = null;
  onMounted(async () => {
    unlisten = await onEvent("poster-ready", ({ filmId, url }) => {
      for (const list of targets()) for (const f of list ?? []) if (f.id === filmId) f.posterUrl = url;
    });
  });
  onUnmounted(() => unlisten?.());

  watch(
    visible,
    (films) => {
      const ids = films.filter((f) => !f.posterUrl && f.hasDetails).map((f) => f.id);
      onError?.(null);
      if (ids.length) api.fetchPosters(ids).catch((e) => onError?.(errorText(e)));
    },
    { immediate: true },
  );
}
