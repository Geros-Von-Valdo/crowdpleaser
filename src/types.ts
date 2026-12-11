// Espelho dos structs serializados pelo Rust (camelCase). Toda chamada ao backend passa por `api.ts`.

// ---------------------------------------------------------------------------
// erros (src-tauri/src/error.rs): o texto é montado em `lib/errors.ts`, pelo i18n `errors.<code>`
// ---------------------------------------------------------------------------

export type Site = "Letterboxd" | "IMDb";
export type BlockReason = "forbidden" | "tooManyRequests" | "challenge";

export type AppError =
  | { code: "invalidProfile"; input: string }
  | { code: "profileNotFound"; username: string }
  | { code: "profileUnreadable" }
  | { code: "pageNotFound" }
  | { code: "noMainProfile" }
  | { code: "blocked"; site: Site; reason: BlockReason }
  | { code: "coolingDown"; site: Site; seconds: number }
  | { code: "http"; site: Site; status: number }
  | { code: "unexpectedResponse"; site: Site }
  | { code: "network"; detail: string }
  | { code: "importRunning" }
  | { code: "postersRunning" }
  | { code: "downloadRunning" }
  | { code: "cancelled" }
  | { code: "imdbDownload"; file: string; detail: string }
  | { code: "imdbRefresh"; cause: AppError }
  | { code: "imdbRead"; detail: string }
  | { code: "imageNotAllowed" }
  | { code: "notAnImage" }
  | { code: "imageTooLarge" }
  | { code: "invalidImage"; detail: string }
  | { code: "database"; detail: string }
  | { code: "io"; detail: string }
  | { code: "internal"; detail: string };

export type ErrorCode = AppError["code"];

// ---------------------------------------------------------------------------
// perfis
// ---------------------------------------------------------------------------

/** Datas vêm do SQLite em UTC, no formato "AAAA-MM-DD HH:MM:SS" (ver `lib/time.ts`). */
export interface ProfileSummary {
  id: number;
  username: string;
  displayName: string | null;
  avatarUrl: string | null;
  /** último download completo */
  lastSyncedAt: string | null;
  watchedCount: number;
  watchlistCount: number;
  /** erro da última tentativa (download ou verificação); null se deu certo */
  lastError: AppError | null;
  lastAttemptAt: string | null;
  /** filmes que o site mostrava no último download */
  syncedFilmsCount: number | null;
  /** filmes que o site mostrava na última leitura (download ou verificação) */
  remoteFilmsCount: number | null;
  checkedAt: string | null;
  /** watchlist que o site mostrava na última verificação (compare com `watchlistCount`) */
  remoteWatchlistCount: number | null;
  /** última atividade do diário (RSS) no download e na última verificação */
  syncedActivity: string | null;
  remoteActivity: string | null;
}

export type SyncStage = "profile" | "watched" | "watchlist" | "saving" | "done";

export interface SyncProgress {
  username: string;
  stage: SyncStage;
  page: number;
  count: number;
  expected: number | null;
}

/** Etapa da verificação rápida de um perfil (1 = perfil, 2 = watchlist, 3 = diário). */
export interface CheckProgress {
  id: number;
  step: number;
  steps: number;
}

export interface Suggested {
  username: string;
  displayName: string | null;
  avatarUrl: string | null;
  mutual: boolean;
}

export interface SuggestedList {
  owner: string;
  items: Suggested[];
}

export type PeopleKind = "following" | "followers";

export interface SuggestProgress {
  kind: PeopleKind;
  page: number;
  count: number;
}

// ---------------------------------------------------------------------------
// detalhes dos filmes: IMDb (etapa 1) e pôsteres (etapa 2)
// ---------------------------------------------------------------------------

export type ImportPhase = "download" | "compact" | "basics" | "ratings" | "crew" | "names" | "lookup" | "saving" | "cast";

export interface ImportProgress {
  state: "idle" | "running" | "finished" | "stopped" | "error";
  /** null quando nada está acontecendo */
  phase: ImportPhase | null;
  /** arquivo sendo baixado (fase `download`) */
  file: string | null;
  error: AppError | null;
  bytesDone: number;
  bytesTotal: number | null;
  fileIndex: number;
  fileCount: number;
  matched: number;
  total: number;
  pending: number;
  /** filmes já localizados cujo elenco ainda não foi lido */
  castPending: number;
  /** quando a última importação terminou bem */
  lastFinishedAt: string | null;
}

export interface ImdbCache {
  files: { name: string; bytes: number }[];
  complete: boolean;
  totalBytes: number;
  ageDays: number | null;
  unmatched: number;
}

export interface PostersProgress {
  state: "idle" | "running" | "stopped" | "finished" | "blocked" | "error";
  done: number;
  total: number;
  current: string | null;
  error: AppError | null;
  /** quando a última busca chegou ao fim da fila */
  lastFinishedAt: string | null;
}

export interface PosterReady {
  filmId: number;
  url: string | null;
}

// ---------------------------------------------------------------------------
// dados
// ---------------------------------------------------------------------------

export interface DbStatus {
  schemaVersion: number;
  dbPath: string;
  tables: Record<string, number>;
}

// ---------------------------------------------------------------------------
// análises
// ---------------------------------------------------------------------------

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
    /** assistidos com detalhes: base do % dos gêneros */
    detailed: number;
    /** assistidos com detalhes cujo elenco ainda não foi lido */
    withoutCast: number;
  };
  genres: CountStat[];
  directors: CountStat[];
  actors: CountStat[];
  decades: CountStat[];
  /** faixas de duração: "<80", "80-99", …, "150+" */
  runtimes: CountStat[];
  ratings: RatingBucket[];
  taste: Taste;
}

/** Sua nota comparada à do público (IMDb, 0–5). `diff` = sua − público. */
export interface TasteFilm extends FilmBrief { rating: number; diff: number }
export interface Taste {
  compared: number;
  avgDiff: number | null;
  genres: { name: string; diff: number; count: number }[];
  above: TasteFilm[];
  below: TasteFilm[];
}

export type MissingReason = "pending" | "noMatch" | "error" | "ignored";

export interface CsvFilmInput {
  title: string;
  year: number | null;
  rating: number | null;
  liked: boolean;
  slug: string | null;
}
export interface MissingFilm {
  id: number;
  slug: string;
  title: string;
  year: number | null;
  reason: MissingReason;
  watched: boolean;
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

export interface PairStat {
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
}

export interface MatchParts {
  ratings: number | null;
  genres: number | null;
  directors: number | null;
  overlap: number;
}

export interface Comparison {
  profiles: ProfileRef[];
  pairs: PairStat[];
  /** média do match entre todos os pares */
  groupMatch: number | null;
  watchedOverlap: Overlap[];
  watchlistOverlap: Overlap[];
  watchedByAll: number;
  groupGenres: { name: string; shares: number[]; mean: number }[];
  disagreements: { film: FilmBrief; ratings: { name: string; rating: number }[]; spread: number }[];
  /** todos que deram nota concordam (até meia estrela de diferença) */
  agreements: { film: FilmBrief; ratings: { name: string; rating: number }[]; spread: number }[];
  /** selos divertidos do grupo (texto pelo `kind`, no i18n `awards.*`) */
  awards: GroupAward[];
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
  /** Roleta: perfil cujo gosto pesa mais (filmes que ele já viu saem) */
  focus?: number | null;
  /** fatia do peso total que fica com `focus` (0–0.95) */
  focusShare?: number;
}

export type ReasonKind = "watchlist" | "unseen" | "seen" | "genres" | "director" | "rating";

export interface Reason {
  kind: ReasonKind;
  count: number;
  total: number;
  names: string;
  value: number;
}

/** Os campos do filme (`FilmBrief`) vêm achatados no mesmo objeto. */
export interface Suggestion extends FilmBrief {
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

/** Tela de Grupo: as duas leituras saem de uma única carga do banco. */
export interface GroupAnalysis {
  comparison: Comparison;
  recommendation: Recommendation;
}

/** Situação de uma pessoa com um filme (consulta rápida). */
export interface PersonFilm {
  id: number;
  watched: boolean;
  rating: number | null;
  liked: boolean;
  watchlist: boolean;
}

export interface FilmLookup extends FilmBrief {
  hasDetails: boolean;
  /** uma linha por pessoa consultada, na ordem pedida */
  people: PersonFilm[];
}

export type AwardKind =
  | "cinephile"
  | "contrarian"
  | "crowdPleaser"
  | "harshCritic"
  | "generous"
  | "underground"
  | "mainstream"
  | "marathoner"
  | "speedRunner"
  | "timeTraveler"
  | "freshReleases"
  | "procrastinator"
  | "heartMachine"
  | "fiveStarFan"
  | "directorFan"
  | "genreLoyalist"
  | "soulmates"
  | "oilAndWater";
export interface GroupAward {
  kind: AwardKind;
  profileIds: number[];
  names: string[];
  /** média (★), votos no IMDb, minutos, ano, contagem ou % conforme o `kind` */
  value: number;
  /** rótulo extra opcional (ex.: diretor ou gênero) */
  label?: string;
}
