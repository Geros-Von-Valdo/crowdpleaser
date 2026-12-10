import { computed, ref, watch, type Ref } from "vue";
import type { Suggestion } from "../types";

/** Quantos candidatos pedir ao backend (a pontuação é barata; pôsteres só vêm para o que aparece). */
export const POOL = 200;
/** Tamanho da lista exibida, geral ou por gênero. */
export const TOP = 20;

export interface GenreOption {
  name: string;
  count: number;
}

/**
 * Lista geral (os 20 melhores) e recontagem por gênero: ao escolher um gênero, a lista mostra os 20
 * melhores daquele gênero dentro do conjunto, renumerados a partir de 1.
 */
export function useGenreBoard(pool: Ref<readonly Suggestion[]>) {
  const genre = ref<string | null>(null);

  const options = computed<GenreOption[]>(() => {
    const m = new Map<string, number>();
    for (const f of pool.value) for (const g of f.genres) m.set(g, (m.get(g) ?? 0) + 1);
    return [...m.entries()].map(([name, count]) => ({ name, count })).sort((a, b) => b.count - a.count || a.name.localeCompare(b.name));
  });

  // conjunto novo sem o gênero escolhido: volta para a lista geral
  watch(options, (o) => {
    if (genre.value && !o.some((x) => x.name === genre.value)) genre.value = null;
  });

  const list = computed<Suggestion[]>(() => {
    const g = genre.value;
    return (g ? pool.value.filter((f) => f.genres.includes(g)) : pool.value).slice(0, TOP);
  });

  return { genre, options, list };
}
