//! Perfis: adicionar, sincronizar, verificar, listar e remover.

use super::{events, imdb_import, Db, Letterboxd, SyncCancel};
use crate::error::{AppError, AppResult};
use crate::scraper::{
    http::PROFILE_REST,
    parse::{parse_film_list, parse_profile, parse_username},
    sync::{latest_activity, scrape_profile, Known, Outcome, Progress, SyncStage},
};
use crate::store::{self, ProfileCheck, ProfileSummary};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SyncProgress {
    username: String,
    stage: SyncStage,
    page: u32,
    count: usize,
    expected: Option<usize>,
}

/// Guarda o erro no perfil (se ele já existe) para a tela mostrar o que aconteceu na última tentativa.
fn remember_error(db: &Db, username: &str, e: &AppError) {
    let json = serde_json::to_string(e).unwrap_or_default();
    let _ = db.with(|c| match store::profile_id_of(c, username)? {
        Some(id) => store::record_profile_error(c, id, &json),
        None => Ok(()),
    });
}

async fn sync_user(app: &AppHandle, db: &Db, lb: &Letterboxd, username: &str, full: bool, check_first: bool) -> AppResult<ProfileSummary> {
    let result = download(app, db, lb, username, full, check_first).await;
    // cancelar não é erro do perfil: nada fica registrado
    if let Err(e) = &result {
        // cancelar e a pausa pós-bloqueio (nada foi enviado) não são erros do perfil
        if !matches!(e, AppError::Cancelled | AppError::CoolingDown { .. }) {
            remember_error(db, username, e);
        }
    }
    result
}

/// Baixa (ou só confere, com `check_first`) um perfil. Em dia → só grava a conferência e devolve
/// o perfil com `last_synced_at` igual ao de antes (o front sabe que nada foi baixado).
async fn download(app: &AppHandle, db: &Db, lb: &Letterboxd, username: &str, full: bool, check_first: bool) -> AppResult<ProfileSummary> {
    let emit = |p: Progress| {
        let _ = app.emit(
            events::SYNC_PROGRESS,
            SyncProgress { username: username.to_string(), stage: p.stage, page: p.page, count: p.count, expected: p.expected },
        );
    };

    // Um perfil por vez: pedidos simultâneos (botão, sugestões, verificações) esperam a vez aqui,
    // e o cliente compartilhado ainda espaça cada requisição.
    let _turn = lb.1.lock().await;
    // Base da leitura incremental: o último download (a não ser que peçam ou já esteja na hora
    // de uma leitura completa).
    let base = if full || db.with(|c| store::needs_full_sync(c, username))? {
        None
    } else {
        db.with(|c| {
            let Some(id) = store::profile_id_of(c, username)? else { return Ok(None) };
            let p = store::get_profile(c, id)?;
            Ok(Some((store::watched_items(c, username)?, store::watchlist_items(c, username)?, p)))
        })?
    };
    let known = base.as_ref().map(|(watched, watchlist, p)| Known {
        watched,
        watchlist,
        films_count: p.synced_films_count,
        watchlist_count: p.watchlist_count,
        activity: p.synced_activity.as_deref(),
    });
    // O download pode ser cancelado (botão "Cancelar") enquanto lê as páginas; a gravação, rápida, não.
    let cancel = app.state::<SyncCancel>();
    let stop = cancel.notify.notified();
    tokio::pin!(stop);
    stop.as_mut().enable();
    cancel.begin(username);
    let scraped = tokio::select! {
        r = scrape_profile(&lb.0, username, known.as_ref(), check_first, &emit) => r,
        _ = &mut stop => Err(AppError::Cancelled),
    };
    cancel.end();
    // Pausa antes do próximo perfil (ou do mesmo, se a pessoa cancelar e mandar de novo).
    lb.0.rest(PROFILE_REST);
    let data = match scraped? {
        Outcome::Scraped(data) => data,
        Outcome::UpToDate { info, watchlist_total, activity } => {
            let check = ProfileCheck { films: info.films_count, watchlist: watchlist_total, activity };
            let id = db
                .with(|c| store::profile_id_of(c, username))?
                .ok_or_else(|| AppError::ProfileNotFound { username: username.to_string() })?;
            let summary = db.with(|c| {
                store::record_profile_check(c, id, &check)?;
                store::get_profile(c, id)
            })?;
            emit(Progress { stage: SyncStage::Done, page: 0, count: summary.watched_count as usize, expected: None });
            return Ok(summary);
        }
    };

    let found = data.watched.len() + data.watchlist.len();
    emit(Progress { stage: SyncStage::Saving, page: 0, count: found, expected: None });
    // O lock só é segurado aqui, sem nenhum `await` por perto.
    let summary = db.with(|conn| {
        let id = store::save_profile(conn, &data.info, username, &data.watched, &data.watchlist, data.activity.as_deref())?;
        if !data.incremental {
            store::touch_setting(conn, &store::keys::full_sync(username))?;
        }
        store::get_profile(conn, id)
    })?;
    emit(Progress { stage: SyncStage::Done, page: 0, count: summary.watched_count as usize, expected: None });
    // Completa gêneros/diretores/notas dos filmes novos sem o usuário precisar pedir.
    let _ = imdb_import::launch(app);
    Ok(summary)
}

/// Adiciona (ou re-sincroniza) um perfil a partir de URL ou username.
#[tauri::command]
pub async fn add_profile(
    app: AppHandle,
    db: State<'_, Db>,
    lb: State<'_, Letterboxd>,
    input: String,
) -> AppResult<ProfileSummary> {
    let username = parse_username(&input)?;
    sync_user(&app, &db, &lb, &username, false, false).await
}

#[tauri::command]
pub async fn sync_profile(
    app: AppHandle,
    db: State<'_, Db>,
    lb: State<'_, Letterboxd>,
    id: i64,
    full: Option<bool>,
    check_first: Option<bool>,
) -> AppResult<ProfileSummary> {
    let username = db.with(|c| store::username_of(c, id))?;
    sync_user(&app, &db, &lb, &username, full.unwrap_or(false), check_first.unwrap_or(false)).await
}

/// Verificação rápida (até 3 requisições pequenas: página do perfil, 1ª página da watchlist e RSS
/// do diário): guarda quantos filmes e itens de watchlist o site mostra e a última atividade, para a
/// tela comparar com o último download. Iguais = em dia; diferentes = precisa atualizar.
/// Um erro também fica guardado no perfil.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct CheckProgress {
    id: i64,
    /// etapa começando agora: 1 = perfil, 2 = watchlist, 3 = diário
    step: u8,
    steps: u8,
}

#[tauri::command]
pub async fn check_profile(app: AppHandle, db: State<'_, Db>, lb: State<'_, Letterboxd>, id: i64) -> AppResult<ProfileSummary> {
    let username = db.with(|c| store::username_of(c, id))?;
    let step = |step: u8| {
        let _ = app.emit(events::CHECK_PROGRESS, CheckProgress { id, step, steps: 3 });
    };
    step(1);
    let checked = match lb.0.get(&format!("/{username}/")).await {
        Ok(html) => parse_profile(&html),
        Err(AppError::PageNotFound) => Err(AppError::ProfileNotFound { username: username.clone() }),
        Err(e) => Err(e),
    };
    let checked = match checked {
        Ok(info) => {
            // watchlist privada ou sem contador: só não entra na comparação
            step(2);
            let watchlist = match lb.0.get(&format!("/{username}/watchlist/")).await {
                Ok(html) => parse_film_list(&html).total,
                Err(AppError::PageNotFound) => Some(0),
                Err(_) => None,
            };
            step(3);
            let activity = latest_activity(&lb.0, &username).await;
            Ok(ProfileCheck { films: info.films_count, watchlist, activity })
        }
        Err(e) => Err(e),
    };
    match checked {
        Ok(check) => db.with(|c| {
            store::record_profile_check(c, id, &check)?;
            store::get_profile(c, id)
        }),
        Err(e) => {
            if !matches!(e, AppError::CoolingDown { .. }) {
                remember_error(&db, &username, &e);
            }
            Err(e)
        }
    }
}

// Comandos que tocam o banco são `async` + `blocking`: um comando síncrono roda na thread da
// janela, e esperar o lock do banco (ocupado por um download ou pela importação) travaria a tela.
#[tauri::command]
pub async fn list_profiles(app: AppHandle) -> AppResult<Vec<ProfileSummary>> {
    super::blocking(&app, |db| db.with(|c| store::list_profiles(c))).await
}

#[tauri::command]
pub async fn remove_profile(app: AppHandle, id: i64) -> AppResult<()> {
    super::blocking(&app, move |db| db.with(|c| store::remove_profile(c, id))).await
}

/// Cancela o download de perfil em andamento (`username` = só se for ele). `true` se havia um.
#[tauri::command]
pub fn cancel_sync(cancel: State<'_, SyncCancel>, username: Option<String>) -> bool {
    cancel.cancel(username.as_deref())
}

/// Importa um perfil direto do export oficial do Letterboxd (CSV/ZIP), sem fazer requisições ao site.
#[tauri::command]
pub async fn import_profile_csv(
    app: AppHandle,
    username: String,
    display_name: Option<String>,
    watched: Vec<store::CsvFilm>,
    watchlist: Vec<store::CsvFilm>,
) -> AppResult<ProfileSummary> {
    let username = parse_username(&username)?;
    let display = display_name.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let summary = super::blocking(&app, move |db| {
        db.with(|c| {
            let id = store::save_csv_profile(c, &username, display.as_deref(), &watched, &watchlist)?;
            store::get_profile(c, id)
        })
    })
    .await?;
    let _ = imdb_import::launch(&app);
    Ok(summary)
}
