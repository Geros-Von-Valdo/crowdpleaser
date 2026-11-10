// Espelho dos structs serializados pelo Rust (camelCase).

export interface CountStat { name: string; count: number; avgRating: number | null }
export interface RatingBucket { stars: number; count: number }

export interface Stats {
  totals: {
    watched: number;
    watchlist: number;
    liked: number;
    rated: number;
    avgRating: number | null;
    totalRuntimeMinutes: number;
    pendingDetails: number;
  };
  genres: CountStat[];
  directors: CountStat[];
  decades: CountStat[];
  ratings: RatingBucket[];
  countries: CountStat[];
  languages: CountStat[];
}

export interface ProfileRef { id: number; name: string }

export interface FilmBrief {
  id: number;
  slug: string;
  imdbId: string | null;
  title: string;
  year: number | null;
  posterUrl: string | null;
  avgRating: number | null;
}

export interface Overlap { film: FilmBrief; count: number; members: string[] }

export interface MatchParts {
  ratings: number | null;
  genres: number | null;
  directors: number | null;
  overlap: number;
}

export interface Comparison {
  profiles: ProfileRef[];
  pairs: {
    a: number;
    b: number;
    sharedWatched: number;
    jaccard: number;
    sharedWatchlist: number;
    genreSimilarity: number | null;
    avgRatingDiff: number | null;
    /** métrica principal: 0–100 */
    matchPct: number;
    matchParts: MatchParts;
  }[];
  /** média do match entre todos os pares */
  groupMatch: number | null;
  watchedOverlap: Overlap[];
  watchlistOverlap: Overlap[];
  watchedByAll: number;
  groupGenres: { name: string; shares: number[]; mean: number }[];
  disagreements: { film: FilmBrief; ratings: { name: string; rating: number }[]; spread: number }[];
}

export type GenreMode = "mean" | "min" | "majority";

export interface RecommendConfig {
  maxSeen: number;
  minWatchlist: number;
  weightWatchlist: number;
  weightGenre: number;
  weightRating: number;
  weightDirector: number;
  seenPenalty: number;
  genreMode: GenreMode;
  useRatings: boolean;
  likeThreshold: number;
  yearMin: number | null;
  yearMax: number | null;
  maxRuntime: number | null;
  excludedGenres: string[];
  limit: number;
}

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

export interface Reason {
  kind: "watchlist" | "unseen" | "seen" | "genres" | "director" | "rating";
  count: number;
  total: number;
  names: string;
  value: number;
}

export interface Suggestion {
  id: number;
  slug: string;
  imdbId: string | null;
  title: string;
  year: number | null;
  posterUrl: string | null;
  avgRating: number | null;
  runtime: number | null;
  genres: string[];
  directors: string[];
  watchlistBy: string[];
  seenBy: string[];
  genreAffinity: number | null;
  score: number;
  reasons: Reason[];
  hasDetails: boolean;
}

export interface Recommendation {
  candidates: Suggestion[];
  unseen: Suggestion[];
  poolSize: number;
  missingDetails: number;
}
