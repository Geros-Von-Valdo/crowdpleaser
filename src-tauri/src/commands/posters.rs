//! Etapa 2 dos detalhes dos filmes: pôsteres pelo autocompletar do IMDb, por ID exato (sem chave).
//! Dois modos: a fila inteira em segundo plano, ou só os filmes que estão na tela (sob demanda).

use super::{events, Db, Jobs};
use crate::error::{AppError, AppResult};
use crate::posters::Posters;
use crate::store::{self, keys, PosterJob};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

/// Falhas seguidas (sem ser bloqueio) até desistir.
const MAX_CONSECUTIVE_FAILURES: u32 = 3;
/// Limite de filmes por pedido sob demanda.
const MAX_LAZY_IDS: usize = 200;

#[derive(Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PostersState {
    Idle,
    Running,
    Stopped,
    Finished,
    Blocked,
    Error,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PostersProgress {
    state: PostersState,
    done: i64,
    total: i64,
    current: Option<String>,
    error: Option<AppError>,
    /// quando a última busca chegou ao fim da fila (UTC)
    last_finished_at: Option<String>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct PosterReady {
    film_id: i64,
    url: Option<String>,
}

/// Resultado de uma tentativa, já com a política de falhas aplicada.
enum Attempt {
    Saved(Option<String>),
    /// falhou, mas ainda vale tentar o próximo
    Failed,
    /// parar tudo (bloqueio, banco ou falhas demais)
    Stop(AppError),
}

/// Busca e grava o pôster de um filme. Bloqueio (403/429) para na hora, sem insistir.
async fn fetch_and_save(client: &Posters, db: &Db, job: &PosterJob, failures: &mut u32) -> Attempt {
    match client.poster_for(&job.imdb_id).await {
        Ok(url) => {
            if let Err(e) = db.with(|c| store::save_poster(c, job.id, url.as_deref())) {
                return Attempt::Stop(e);
            }
            *failures = 0;
            Attempt::Saved(url)
        }
        Err(e @ AppError::Blocked { .. }) => Attempt::Stop(e),
        Err(e) => {
            *failures += 1;
            if *failures >= MAX_CONSECUTIVE_FAILURES {
                Attempt::Stop(e)
            } else {
                Attempt::Failed
            }
        }
    }
}

// ---- fila inteira ----

// `async` + `blocking`: fora da thread da janela (não trava a tela esperando o banco).
#[tauri::command]
pub async fn posters_status(app: AppHandle) -> AppResult<PostersProgress> {
    let running = app.state::<Jobs>().posters.is_running();
    super::blocking(&app, move |db| {
        let (done, total) = db.with(|c| store::poster_counts(c)).unwrap_or((0, 0));
        let state = if running { PostersState::Running } else { PostersState::Idle };
        let last_finished_at = db.with(|c| store::get_setting(c, keys::LAST_POSTERS_AT)).ok().flatten();
        Ok(PostersProgress { state, done, total, current: None, error: None, last_finished_at })
    })
    .await
}

#[tauri::command]
pub fn start_posters(app: AppHandle, jobs: State<Jobs>) -> AppResult<()> {
    if !jobs.posters.try_start() {
        return Err(AppError::PostersRunning);
    }
    tauri::async_runtime::spawn(async move {
        run(&app).await;
        app.state::<Jobs>().posters.finish();
    });
    Ok(())
}

#[tauri::command]
pub fn stop_posters(jobs: State<Jobs>) {
    jobs.posters.request_cancel();
}

async fn run(app: &AppHandle) {
    let db = app.state::<Db>();
    let emit = |state: PostersState, done: i64, total: i64, current: Option<String>, error: Option<AppError>| {
        if state == PostersState::Finished {
            let _ = db.with(|c| store::touch_setting(c, keys::LAST_POSTERS_AT));
        }
        let last_finished_at = db.with(|c| store::get_setting(c, keys::LAST_POSTERS_AT)).ok().flatten();
        let _ = app.emit(events::POSTERS_PROGRESS, PostersProgress { state, done, total, current, error, last_finished_at });
    };
    let jobs = app.state::<Jobs>();

    let client = match Posters::new() {
        Ok(c) => c,
        Err(e) => return emit(PostersState::Error, 0, 0, None, Some(e)),
    };

    let mut failures = 0;
    loop {
        let peek = db.with(|c| Ok((store::next_poster(c)?, store::poster_counts(c)?)));
        let (job, (done, total)) = match peek {
            Ok(x) => x,
            Err(e) => return emit(PostersState::Error, 0, 0, None, Some(e)),
        };
        if jobs.posters.is_cancelled() {
            return emit(PostersState::Stopped, done, total, None, None);
        }
        let Some(job) = job else {
            return emit(PostersState::Finished, done, total, None, None);
        };
        emit(PostersState::Running, done, total, Some(job.title.clone()), None);

        if let Attempt::Stop(e) = fetch_and_save(&client, &db, &job, &mut failures).await {
            let state = if matches!(e, AppError::Blocked { .. }) { PostersState::Blocked } else { PostersState::Error };
            return emit(state, done, total, None, Some(e));
        }
    }
}

// ---- sob demanda ----

/// Busca o pôster só dos filmes pedidos (os que estão aparecendo nas sugestões), um por vez,
/// avisando a tela a cada um (`poster-ready`). Uma chamada nova cancela a anterior.
#[tauri::command]
pub async fn fetch_posters(app: AppHandle, db: State<'_, Db>, jobs: State<'_, Jobs>, ids: Vec<i64>) -> AppResult<()> {
    let generation = jobs.next_lazy_generation();

    let queue: Vec<PosterJob> = db.with(|c| {
        let mut v = Vec::new();
        for id in ids.iter().take(MAX_LAZY_IDS) {
            if let Some(j) = store::poster_job(c, *id)? {
                v.push(j);
            }
        }
        Ok(v)
    })?;
    if queue.is_empty() {
        return Ok(());
    }

    let client = Posters::new()?;
    let mut failures = 0;
    for job in queue {
        if jobs.lazy_generation() != generation {
            return Ok(()); // substituída por uma chamada mais nova
        }
        match fetch_and_save(&client, &db, &job, &mut failures).await {
            Attempt::Saved(url) => {
                let _ = app.emit(events::POSTER_READY, PosterReady { film_id: job.id, url });
            }
            Attempt::Failed => {}
            Attempt::Stop(e) => return Err(e),
        }
    }
    Ok(())
}
