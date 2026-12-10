import type { RecommendConfig } from "../types";

/** Mesmos valores de `RecommendConfig::default()` no Rust (exceto `limit`, que o front controla). */
export const DEFAULT_CONFIG: RecommendConfig = {
  maxSeen: 1,
  minWatchlist: 1,
  weightWatchlist: 0.4,
  weightGenre: 0.3,
  weightRating: 0.15,
  weightDirector: 0.1,
  seenPenalty: 0.15,
  genreMode: "mean",
  useRatings: true,
  likeThreshold: 0.4,
  yearMin: null,
  yearMax: null,
  maxRuntime: null,
  excludedGenres: [],
  limit: 20,
};

export type Preset = "balanced" | "consensus" | "discovery";

/**
 * Ajustes prontos. Mantêm o que é escolha de filtro da pessoa (gêneros excluídos e limite);
 * `members` é o tamanho do grupo.
 */
export function presetConfig(kind: Preset, current: RecommendConfig, members: number): RecommendConfig {
  const base: RecommendConfig = { ...DEFAULT_CONFIG, limit: current.limit, excludedGenres: current.excludedGenres };
  switch (kind) {
    case "consensus":
      return {
        ...base,
        maxSeen: 0,
        minWatchlist: Math.max(1, Math.ceil(members * 0.75)),
        weightWatchlist: 0.6,
        weightGenre: 0.25,
        weightRating: 0.1,
        weightDirector: 0.05,
        genreMode: "min",
      };
    case "discovery":
      return {
        ...base,
        maxSeen: Math.max(1, Math.floor(members / 2)),
        weightWatchlist: 0.15,
        weightGenre: 0.4,
        weightRating: 0.3,
        weightDirector: 0.15,
        seenPenalty: 0.1,
        genreMode: "majority",
      };
    case "balanced":
      return base;
  }
}

/** "Horror, Documentary" → ["Horror", "Documentary"] */
export function parseGenreList(text: string): string[] {
  return text
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);
}
