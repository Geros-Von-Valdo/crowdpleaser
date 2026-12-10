import type { AppError, ProfileSummary } from "../types";
import { parseUtc } from "./time";

/** Uma diferença entre o que o site mostra agora e o que foi baixado. */
export type ProfileDiff =
  | { kind: "films"; site: number; local: number }
  | { kind: "watchlist"; site: number; local: number }
  | { kind: "activity" };

export type ProfileHealth =
  | { kind: "never" }
  | { kind: "error"; error: AppError; at: string | null }
  | { kind: "changed"; diffs: ProfileDiff[]; at: string | null }
  | { kind: "ok"; at: string | null };

/**
 * Compara a última verificação com o último download, pelos números do próprio site:
 * filmes assistidos (contador do perfil), watchlist e a última atividade do diário (RSS).
 * Tudo igual = em dia (quase sempre nada mudou); qualquer diferença = discrepante, atualizar.
 * Uma nota alterada sem novo registro no diário não aparece em nenhum desses números.
 */
export function profileDiffs(p: ProfileSummary): ProfileDiff[] {
  const diffs: ProfileDiff[] = [];
  if (p.remoteFilmsCount !== null && p.syncedFilmsCount !== null && p.remoteFilmsCount !== p.syncedFilmsCount) {
    diffs.push({ kind: "films", site: p.remoteFilmsCount, local: p.syncedFilmsCount });
  }
  if (p.remoteWatchlistCount !== null && p.remoteWatchlistCount !== p.watchlistCount) {
    diffs.push({ kind: "watchlist", site: p.remoteWatchlistCount, local: p.watchlistCount });
  }
  if (p.remoteActivity && p.syncedActivity && p.remoteActivity !== p.syncedActivity) diffs.push({ kind: "activity" });
  return diffs;
}

/** Estado de um perfil: erro na última tentativa → nunca baixado → discrepante → em dia. */
export function profileHealth(p: ProfileSummary): ProfileHealth {
  const synced = parseUtc(p.lastSyncedAt);
  const attempt = parseUtc(p.lastAttemptAt);
  if (p.lastError && (!synced || (attempt && attempt >= synced))) {
    return { kind: "error", error: p.lastError, at: p.lastAttemptAt };
  }
  if (!synced) return { kind: "never" };
  const diffs = profileDiffs(p);
  if (diffs.length) return { kind: "changed", diffs, at: p.checkedAt };
  return { kind: "ok", at: p.checkedAt ?? p.lastSyncedAt };
}
