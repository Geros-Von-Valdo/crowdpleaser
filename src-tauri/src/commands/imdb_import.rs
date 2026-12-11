//! Etapa 1 dos detalhes dos filmes: importação dos arquivos TSV oficiais do IMDb
//! (sem chave, sem limite diário): gêneros, diretores, elenco, duração, ano, nota e votos.

use super::{events, Db, Jobs, Letterboxd};
use crate::error::{AppError, AppResult};
use crate::imdb::{self, Phase};
use crate::scraper::parse::parse_film_imdb_id;
use crate::store::{self, keys, NO_MATCH};
use serde::Serialize;
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, State};

/// Intervalo mínimo entre avisos de progresso da leitura (os arquivos têm milhões de linhas).
const PROGRESS_INTERVAL: Duration = Duration::from_millis(150);

#[derive(Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ImportState {
    Idle,
    Running,
    Finished,
    Stopped,
    Error,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ImportProgress {
    state: ImportState,
    /// `None` quando nada está acontecendo
    phase: Option<Phase>,
    /// arquivo sendo baixado (fase `download`)
    file: Option<String>,
    error: Option<AppError>,
    bytes_done: u64,
    bytes_total: Option<u64>,
    /// arquivo atual do download (1..=file_count)
    file_index: usize,
    file_count: usize,
    matched: usize,
    total: usize,
    /// filmes ainda sem detalhes
    pending: i64,
    /// filmes já casados com o IMDb cujo elenco ainda não foi procurado
    cast_pending: i64,
    /// quando a última importação terminou bem (UTC)
    last_finished_at: Option<String>,
}

impl ImportProgress {
    fn new(state: ImportState, phase: Option<Phase>) -> Self {
        Self {
            state,
            phase,
            file: None,
            error: None,
            bytes_done: 0,
            bytes_total: None,
            file_index: 0,
            file_count: imdb::FILES.len(),
            matched: 0,
            total: 0,
            pending: 0,
            cast_pending: 0,
            last_finished_at: None,
        }
    }
    fn at(state: ImportState, phase: Phase) -> Self {
        Self::new(state, Some(phase))
    }
    fn error(mut self, e: AppError) -> Self {
        self.error = Some(e);
        self
    }
    fn counts(mut self, matched: usize, total: usize) -> Self {
        self.matched = matched;
        self.total = total;
        self
    }
    fn bytes(mut self, done: u64, total: Option<u64>) -> Self {
        self.bytes_done = done;
        self.bytes_total = total;
        self
    }
}

/// (pendentes, total) — zero se o banco não responder (só serve para exibir).
fn import_counts(db: &Db) -> (i64, i64) {
    db.with(|c| store::import_counts(c)).unwrap_or((0, 0))
}

/// Pasta onde os arquivos do IMDb ficam guardados.
pub(super) fn import_dir(app: &AppHandle) -> AppResult<PathBuf> {
    Ok(app.path().app_data_dir()?.join("imdb"))
}

// Os comandos de leitura abaixo são `async` + `blocking`: síncronos, rodariam na thread da janela
// e travariam a tela esperando o banco enquanto a importação grava.
#[tauri::command]
pub async fn import_status(app: AppHandle) -> AppResult<ImportProgress> {
    let running = app.state::<Jobs>().import.is_running();
    super::blocking(&app, move |db| {
        let (pending, total) = import_counts(db);
        let state = if running { ImportState::Running } else { ImportState::Idle };
        let mut p = ImportProgress::new(state, None).counts((total - pending) as usize, total as usize);
        p.pending = pending;
        p.cast_pending = db.with(|c| store::cast_pending_count(c)).unwrap_or(0);
        p.last_finished_at = db.with(|c| store::get_setting(c, keys::LAST_IMPORT_AT)).ok().flatten();
        Ok(p)
    })
    .await
}

/// Dispara a importação em segundo plano (erro se já houver uma rodando).
/// Pedido de nova rodada feito enquanto a importação já rodava (ex.: outro perfil terminou de
/// baixar): os filmes novos dele entram numa rodada logo em seguida, em vez de ficarem esperando.
static RERUN: AtomicBool = AtomicBool::new(false);

pub(super) fn launch(app: &AppHandle) -> AppResult<()> {
    if !app.state::<Jobs>().import.try_start() {
        RERUN.store(true, Ordering::SeqCst);
        return Err(AppError::ImportRunning);
    }
    RERUN.store(false, Ordering::SeqCst);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            run(&app).await;
            let jobs = app.state::<Jobs>();
            let again = RERUN.swap(false, Ordering::SeqCst) && !jobs.import.is_cancelled();
            if again {
                continue;
            }
            jobs.import.finish();
            // pedido que chegou entre a checagem e o `finish`
            if RERUN.swap(false, Ordering::SeqCst) && jobs.import.try_start() {
                continue;
            }
            break;
        }
    });
    Ok(())
}

#[tauri::command]
pub fn start_import(app: AppHandle) -> AppResult<()> {
    launch(&app)
}

#[tauri::command]
pub fn stop_import(jobs: State<Jobs>) {
    jobs.import.request_cancel();
}

async fn run(app: &AppHandle) {
    let db = app.state::<Db>();
    let jobs = app.state::<Jobs>();

    let send = |mut p: ImportProgress| {
        if p.state == ImportState::Finished {
            let _ = db.with(|c| store::touch_setting(c, keys::LAST_IMPORT_AT));
        }
        p.pending = import_counts(&db).0;
        p.cast_pending = db.with(|c| store::cast_pending_count(c)).unwrap_or(0);
        p.last_finished_at = db.with(|c| store::get_setting(c, keys::LAST_IMPORT_AT)).ok().flatten();
        let _ = app.emit(events::IMDB_PROGRESS, p);
    };

    let dir = match import_dir(app).and_then(|d| Ok(std::fs::create_dir_all(&d).map(|_| d)?)) {
        Ok(d) => d,
        Err(e) => return send(ImportProgress::at(ImportState::Error, Phase::Download).error(e)),
    };

    let mut force = false;
    loop {
        // 1) arquivos: só baixa se faltarem (ou no refresh forçado)
        let dl = imdb::ensure_files(&dir, jobs.import.cancel_flag(), force, &|d: imdb::Download| {
            let mut p = ImportProgress::at(ImportState::Running, Phase::Download).bytes(d.done, d.total);
            p.file = Some(d.file.to_string());
            p.file_index = d.index;
            p.file_count = d.count;
            send(p);
        })
        .await;
        match dl {
            Ok(()) => {}
            Err(AppError::Cancelled) => {
                return send(ImportProgress::at(ImportState::Stopped, Phase::Download).error(AppError::Cancelled))
            }
            Err(e) => {
                let e = if force { AppError::ImdbRefresh { cause: Box::new(e) } } else { e };
                return send(ImportProgress::at(ImportState::Error, Phase::Download).error(e));
            }
        }

        // 1b) enxuga os arquivos novos (ou os de versões antigas do app, uma única vez)
        let app2 = app.clone();
        let compacted = tauri::async_runtime::spawn_blocking(move || {
            let jobs = app2.state::<Jobs>();
            let tick = throttle();
            imdb::compact(&import_dir(&app2)?, jobs.import.cancel_flag(), &|file: &str, index: usize, count: usize, done: u64, total: u64| {
                if tick(Phase::Compact, done, total) {
                    let mut p = ImportProgress::at(ImportState::Running, Phase::Compact).bytes(done, Some(total));
                    p.file = Some(file.to_string());
                    p.file_index = index;
                    p.file_count = count;
                    let _ = app2.emit(events::IMDB_PROGRESS, p);
                }
            })
        })
        .await;
        match compacted {
            Ok(Ok(_)) => {}
            Ok(Err(AppError::Cancelled)) => {
                return send(ImportProgress::at(ImportState::Stopped, Phase::Compact).error(AppError::Cancelled))
            }
            Ok(Err(e)) => {
                // arquivo baixado corrompido: apaga para baixar de novo na próxima
                let _ = imdb::clear_cache(&dir);
                let e = AppError::ImdbRead { detail: e.to_string() };
                return send(ImportProgress::at(ImportState::Error, Phase::Compact).error(e));
            }
            Err(e) => return send(ImportProgress::at(ImportState::Error, Phase::Compact).error(e.into())),
        }

        // 2) quais filmes procurar
        let pending = match db.with(|c| store::pending_import(c)) {
            Ok(p) => p,
            Err(e) => return send(ImportProgress::at(ImportState::Error, Phase::Basics).error(e)),
        };
        let total = pending.len();
        // (casados, procurados) desta execução, para o aviso final
        let mut summary: Option<(usize, usize)> = None;
        if !pending.is_empty() {
            let wants: Vec<imdb::Want> = pending
                .iter()
                .map(|f| imdb::Want { film_id: f.id, title: f.title.clone(), year: f.year, imdb_id: None })
                .collect();

            // 3) leitura em streaming dos TSV (trabalho pesado: fora da thread async)
            let (app2, dir2) = (app.clone(), dir.clone());
            let joined = tauri::async_runtime::spawn_blocking(move || {
                let tick = throttle();
                imdb::match_films(&dir2, &wants, &|phase: Phase, done: u64, total: u64| {
                    if tick(phase, done, total) {
                        let p = ImportProgress::at(ImportState::Running, phase).counts(0, wants.len()).bytes(done, Some(total));
                        let _ = app2.emit(events::IMDB_PROGRESS, p);
                    }
                })
            })
            .await;
            let mut matched = match joined {
                Ok(Ok(m)) => m,
                Ok(Err(e)) => {
                    // arquivo corrompido/incompleto: apaga para baixar de novo
                    let _ = imdb::clear_cache(&dir);
                    let e = AppError::ImdbRead { detail: e.to_string() };
                    return send(ImportProgress::at(ImportState::Error, Phase::Basics).error(e).counts(0, total));
                }
                Err(e) => return send(ImportProgress::at(ImportState::Error, Phase::Basics).error(e.into()).counts(0, total)),
            };

            let ok: HashSet<i64> = matched.iter().map(|m| m.film_id).collect();
            let mut unmatched: Vec<i64> = pending.iter().map(|f| f.id).filter(|id| !ok.contains(id)).collect();
            // Sobraram filmes e os arquivos são velhos? Pode ser lançamento recente: atualiza e tenta de novo.
            let refresh = !unmatched.is_empty() && !force && imdb::is_stale(&dir);

            // 3b) o título não bateu (tradução, "Episode VI", série...): o Letterboxd linka o IMDb
            // na página do filme. Uma requisição por filme, no ritmo do cliente compartilhado.
            if !refresh && !unmatched.is_empty() {
                let slugs: Vec<(i64, String)> =
                    pending.iter().filter(|f| unmatched.contains(&f.id)).map(|f| (f.id, f.slug.clone())).collect();
                let known = lookup_imdb_ids(app, &slugs).await;
                if !known.is_empty() {
                    let (app2, dir2) = (app.clone(), dir.clone());
                    let joined = tauri::async_runtime::spawn_blocking(move || {
                        let tick = throttle();
                        imdb::match_films(&dir2, &known, &|phase: Phase, done: u64, total: u64| {
                            if tick(phase, done, total) {
                                let p = ImportProgress::at(ImportState::Running, phase).counts(0, known.len()).bytes(done, Some(total));
                                let _ = app2.emit(events::IMDB_PROGRESS, p);
                            }
                        })
                    })
                    .await;
                    if let Ok(Ok(found)) = joined {
                        matched.extend(found);
                        let ok: HashSet<i64> = matched.iter().map(|m| m.film_id).collect();
                        unmatched.retain(|id| !ok.contains(id));
                    }
                }
            }

            // 4) gravar em uma única transação (evita 1 flush de WAL por filme)
            send(ImportProgress::at(ImportState::Running, Phase::Saving).counts(matched.len(), total));

            let saved = db.with(|conn| {
                let pairs: Vec<(i64, &imdb::FilmDetails)> = matched.iter().map(|m| (m.film_id, &m.details)).collect();
                let failed: &[i64] = if refresh { &[] } else { &unmatched };
                store::save_film_details_batch(conn, &pairs, failed, NO_MATCH)
            });
            if let Err(e) = saved {
                return send(ImportProgress::at(ImportState::Error, Phase::Saving).error(e).counts(matched.len(), total));
            }
            if refresh {
                force = true;
                continue;
            }
            summary = Some((matched.len(), total));
        }

        // 5) elenco: filmes casados (agora ou antes) cujo elenco ainda não foi procurado
        let cast = match db.with(|c| store::pending_cast(c)) {
            Ok(c) => c,
            Err(e) => return send(ImportProgress::at(ImportState::Error, Phase::Cast).error(e)),
        };
        if !cast.is_empty() {
            let n = cast.len();
            let (app2, dir2) = (app.clone(), dir.clone());
            let joined = tauri::async_runtime::spawn_blocking(move || {
                let tick = throttle();
                imdb::match_cast(&dir2, &cast, &|done: u64, total: u64| {
                    if tick(Phase::Cast, done, total) {
                        let p = ImportProgress::at(ImportState::Running, Phase::Cast).counts(0, n).bytes(done, Some(total));
                        let _ = app2.emit(events::IMDB_PROGRESS, p);
                    }
                })
            })
            .await;
            let found = match joined {
                Ok(Ok(f)) => f,
                Ok(Err(e)) => {
                    let _ = imdb::clear_cache(&dir);
                    let e = AppError::ImdbRead { detail: e.to_string() };
                    return send(ImportProgress::at(ImportState::Error, Phase::Cast).error(e));
                }
                Err(e) => return send(ImportProgress::at(ImportState::Error, Phase::Cast).error(e.into())),
            };
            let saved = db.with(|conn| store::save_cast_batch(conn, &found));
            if let Err(e) = saved {
                return send(ImportProgress::at(ImportState::Error, Phase::Cast).error(e));
            }
        }

        let (matched, of) = summary.unwrap_or_else(|| {
            let all = import_counts(&db).1 as usize;
            (all, all)
        });
        return send(ImportProgress::at(ImportState::Finished, Phase::Saving).counts(matched, of));
    }
}

/// Lê o ID do IMDb na página de cada filme no Letterboxd. Para no primeiro bloqueio
/// (o site pediu calma) ou se a importação for cancelada; o que já achou é aproveitado.
async fn lookup_imdb_ids(app: &AppHandle, slugs: &[(i64, String)]) -> Vec<imdb::Want> {
    let lb = app.state::<Letterboxd>();
    let jobs = app.state::<Jobs>();
    let n = slugs.len();
    let mut known = Vec::new();
    for (i, (film_id, slug)) in slugs.iter().enumerate() {
        if jobs.import.is_cancelled() {
            break;
        }
        let p = ImportProgress::at(ImportState::Running, Phase::Lookup).counts(known.len(), n).bytes(i as u64, Some(n as u64));
        let _ = app.emit(events::IMDB_PROGRESS, p);
        lb.1.wait_idle().await; // download de perfil tem prioridade
        if jobs.import.is_cancelled() {
            break;
        }
        match lb.0.get(&format!("/film/{slug}/")).await {
            Ok(html) => {
                if let Some(tt) = parse_film_imdb_id(&html) {
                    known.push(imdb::Want { film_id: *film_id, title: String::new(), year: None, imdb_id: Some(tt) });
                }
            }
            Err(AppError::Blocked { .. } | AppError::CoolingDown { .. }) => break,
            Err(_) => {}
        }
    }
    known
}

/// Limita os avisos de progresso a um por [`PROGRESS_INTERVAL`] (mais o início e o fim de cada fase).
fn throttle() -> impl Fn(Phase, u64, u64) -> bool {
    let last: Mutex<(Option<Phase>, Instant)> = Mutex::new((None, Instant::now()));
    move |phase, done, total| {
        let mut g = last.lock().unwrap();
        let edge = done == 0 || done >= total;
        if g.0 == Some(phase) && !edge && g.1.elapsed() < PROGRESS_INTERVAL {
            return false;
        }
        *g = (Some(phase), Instant::now());
        true
    }
}

/// Filmes sem detalhes do IMDb (de um perfil ou de todos), com o motivo.
#[tauri::command]
pub async fn missing_films(app: AppHandle, profile_id: Option<i64>) -> AppResult<Vec<store::MissingFilm>> {
    super::blocking(&app, move |db| db.read(|c| store::missing_films(c, profile_id))).await
}

/// Coloca ou remove um filme da lista de ignorados (fora das filas do IMDb/pôsteres e sugestões).
#[tauri::command]
pub async fn set_film_ignored(app: AppHandle, film_id: i64, ignored: bool) -> AppResult<()> {
    super::blocking(&app, move |db| db.with(|c| store::set_film_ignored(c, film_id, ignored))).await
}

// ---- cache em disco ----

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImdbCache {
    #[serde(flatten)]
    info: imdb::CacheInfo,
    /// filmes que não casaram com o IMDb
    unmatched: i64,
}

#[tauri::command]
pub async fn imdb_cache_info(app: AppHandle) -> AppResult<ImdbCache> {
    let dir = import_dir(&app)?;
    super::blocking(&app, move |db| {
        let info = imdb::cache_info(&dir);
        let unmatched = db.with(|c| store::unmatched_count(c))?;
        Ok(ImdbCache { info, unmatched })
    })
    .await
}

/// Recoloca os "sem correspondência" na fila e já roda a importação.
#[tauri::command]
pub async fn retry_unmatched(app: AppHandle) -> AppResult<usize> {
    let n = super::blocking(&app, |db| db.with(|c| store::reset_unmatched(c))).await?;
    if n > 0 {
        launch(&app)?;
    }
    Ok(n)
}

#[tauri::command]
pub fn clear_imdb_cache(app: AppHandle, jobs: State<Jobs>) -> AppResult<()> {
    jobs.ensure_idle()?;
    Ok(imdb::clear_cache(&import_dir(&app)?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_json_matches_the_front() {
        let v = serde_json::to_value(ImportProgress::at(ImportState::Running, Phase::Basics).bytes(1, Some(2))).unwrap();
        assert_eq!((v["state"].as_str(), v["phase"].as_str()), (Some("running"), Some("basics")));
        assert_eq!((v["bytesDone"].as_u64(), v["bytesTotal"].as_u64(), v["fileCount"].as_u64()), (Some(1), Some(2), Some(5)));
        let idle = serde_json::to_value(ImportProgress::new(ImportState::Idle, None)).unwrap();
        assert!(idle["phase"].is_null());
    }
}
