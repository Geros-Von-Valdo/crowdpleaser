export type MatchLevel = "excellent" | "good" | "moderate" | "low";

/** Faixas usadas no texto e na cor do match. */
export function matchLevel(pct: number): MatchLevel {
  return pct >= 80 ? "excellent" : pct >= 60 ? "good" : pct >= 40 ? "moderate" : "low";
}

import type { MatchParts } from "./types";

/** Média de cada componente do match entre as duplas; componentes ausentes ficam de fora da média. */
export function meanParts(list: MatchParts[]): MatchParts {
  const avg = (pick: (p: MatchParts) => number | null): number | null => {
    const v = list.map(pick).filter((x): x is number => x !== null);
    return v.length ? Math.round(v.reduce((a, b) => a + b, 0) / v.length) : null;
  };
  return { ratings: avg((p) => p.ratings), genres: avg((p) => p.genres), directors: avg((p) => p.directors), overlap: avg((p) => p.overlap) ?? 0 };
}
