/**
 * Única porta de entrada para o backend Rust: cada comando (`invoke`) e cada evento (`listen`)
 * aparece aqui uma vez, com tipos. Os nomes espelham `src-tauri/src/commands/`.
 */
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { describeError, isAppError } from "./lib/errors";
import type {
  Comparison,
  CsvFilmInput,
  DbStatus,
  FilmLookup,
  GroupAnalysis,
  ImdbCache,
  ImportProgress,
  MissingFilm,
  PosterReady,
  PostersProgress,
  ProfileSummary,
  RecommendConfig,
  Recommendation,
  Stats,
  SuggestedList,
  SuggestProgress,
  SyncProgress,
  CheckProgress,
} from "./types";

/** Chaves de configuração guardadas no banco (as do backend ficam em `store/settings.rs`). */
export const SETTINGS = {
  mainProfileId: "main_profile_id",
  recommenderConfig: "recommender_config",
} as const;

export const api = {
  // perfis
  listProfiles: () => invoke<ProfileSummary[]>("list_profiles"),
  addProfile: (input: string) => invoke<ProfileSummary>("add_profile", { input }),
  /** Importa direto dos CSVs/ZIP oficiais do Letterboxd (sem bater no site). */
  importProfileCsv: (payload: { username: string; displayName: string | null; watched: CsvFilmInput[]; watchlist: CsvFilmInput[] }) =>
    invoke<ProfileSummary>("import_profile_csv", payload),
  /** `full`: relê a lista inteira em vez de só as novidades */
  /** `checkFirst`: confere antes e, se nada mudou, não baixa (o perfil volta com o mesmo `lastSyncedAt`). */
  syncProfile: (id: number, full = false, checkFirst = false) => invoke<ProfileSummary>("sync_profile", { id, full, checkFirst }),
  /** cancela o download em andamento (`username` = só se for ele) */
  cancelSync: (username: string | null = null) => invoke<boolean>("cancel_sync", { username }),
  removeProfile: (id: number) => invoke<void>("remove_profile", { id }),
  /** Uma requisição: confirma que o perfil existe e conta os filmes no site. */
  checkProfile: (id: number) => invoke<ProfileSummary>("check_profile", { id }),
  suggestProfiles: (refresh: boolean) => invoke<SuggestedList>("suggest_profiles", { refresh }),

  // detalhes dos filmes: IMDb (etapa 1)
  importStatus: () => invoke<ImportProgress>("import_status"),
  startImport: () => invoke<void>("start_import"),
  stopImport: () => invoke<void>("stop_import"),
  imdbCacheInfo: () => invoke<ImdbCache>("imdb_cache_info"),
  retryUnmatched: () => invoke<number>("retry_unmatched"),
  clearImdbCache: () => invoke<void>("clear_imdb_cache"),
  /** Filmes sem dados do IMDb, com o motivo; sem `profileId`, de todos os perfis. */
  missingFilms: (profileId: number | null) => invoke<MissingFilm[]>("missing_films", { profileId }),
  /** Coloca ou remove um filme da lista de ignorados (fora das filas do IMDb e sugestões). */
  setFilmIgnored: (filmId: number, ignored: boolean) => invoke<void>("set_film_ignored", { filmId, ignored }),

  // pôsteres (etapa 2)
  postersStatus: () => invoke<PostersProgress>("posters_status"),
  startPosters: () => invoke<void>("start_posters"),
  stopPosters: () => invoke<void>("stop_posters"),
  /** Só os filmes da tela; uma chamada nova cancela a anterior. */
  fetchPosters: (ids: number[]) => invoke<void>("fetch_posters", { ids }),

  // análises
  profileStats: (id: number) => invoke<Stats>("profile_stats", { id }),
  compareProfiles: (ids: number[]) => invoke<Comparison>("compare_profiles", { ids }),
  /** Comparação + recomendações do grupo, numa única leitura do banco. */
  analyzeGroup: (ids: number[], config: RecommendConfig) => invoke<GroupAnalysis>("analyze_group", { ids, config }),
  rouletteSuggestions: (ids: number[], config: RecommendConfig) => invoke<Recommendation>("roulette_suggestions", { ids, config }),
  lookupFilm: (query: string, ids: number[]) => invoke<FilmLookup[]>("lookup_film", { query, ids }),

  // configurações e dados
  getSetting: (key: string) => invoke<string | null>("get_setting", { key }),
  setSetting: (key: string, value: string) => invoke<void>("set_setting", { key, value }),
  dbStatus: () => invoke<DbStatus>("db_status"),
  wipeAllData: () => invoke<void>("wipe_all_data"),

  // exportação de imagem
  /** Imagem permitida (IMDb/Letterboxd) como data URL, para o canvas. */
  fetchImage: (url: string) => invoke<string>("fetch_image", { url }),
  /** Grava o PNG em Downloads; devolve o caminho final. */
  saveImage: (name: string, data: string) => invoke<string>("save_image", { name, data }),
};

/** Eventos emitidos pelo backend, com o tipo de cada carga. */
interface EventPayloads {
  "sync-progress": SyncProgress;
  "check-progress": CheckProgress;
  "imdb-progress": ImportProgress;
  "posters-progress": PostersProgress;
  "poster-ready": PosterReady;
  "suggest-progress": SuggestProgress;
}

export type AppEvent = keyof EventPayloads;

export function onEvent<E extends AppEvent>(event: E, handler: (payload: EventPayloads[E]) => void): Promise<UnlistenFn> {
  return listen<EventPayloads[E]>(event, (e) => handler(e.payload));
}

/**
 * Mensagem de erro no idioma atual. Os comandos rejeitam com um `AppError` (`{ code, ...params }`);
 * qualquer outra coisa (falha do próprio Tauri, JS) vira texto como está.
 */
export function errorText(e: unknown): string {
  if (isAppError(e)) return describeError(e);
  return e instanceof Error ? e.message : String(e);
}
