use crate::analysis::{
    group::{self, Comparison},
    recommend::{self, RecommendConfig, Recommendation},
    stats::{self, Stats},
};
use crate::imdb;
use crate::posters::{PosterError, Posters};
use crate::scraper::{
    http::{Client, LIST_DELAY},
    parse::parse_username,
    sync::{scrape_profile, Progress},
};
use crate::store::{self, ProfileSummary};
use rusqlite::Connection;
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex,
    },
};
use tauri::{AppHandle, Emitter, Manager, State};

pub struct Db {
    pub conn: Mutex<Connection>,
    pub path: PathBuf,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DbStatus {
    schema_version: i64,
    db_path: String,
    tables: BTreeMap<String, i64>,
}

/// Comando de teste Rust ↔ Vue: mostra versão do schema e contagem de linhas por tabela.
#[tauri::command]
pub fn db_status(db: State<Db>) -> Result<DbStatus, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    let schema_version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;

    let mut tables = BTreeMap::new();
    for name in ["profile", "film", "genre", "person", "profile_film"] {
        // `name` vem de uma lista fixa, então a interpolação é segura.
        let n: i64 = conn
            .query_row(&format!("SELECT COUNT(*) FROM {name}"), [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        tables.insert(name.to_string(), n);
    }

    Ok(DbStatus {
        schema_version,
        db_path: db.path.display().to_string(),
        tables,
    })
}

// ---------------------------------------------------------------------------
// Perfis
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SyncProgress {
    username: String,
    stage: String, // profile | watched | watchlist | saving | done
    page: u32,
    count: usize,
    expected: Option<usize>,
}

fn db_err(e: impl std::fmt::Display) -> String {
    format!("Erro no banco de dados: {e}")
}

async fn sync_user(app: &AppHandle, db: &Db, username: &str) -> Result<ProfileSummary, String> {
    let emit = |stage: &str, page: u32, count: usize, expected: Option<usize>| {
        let _ = app.emit(
            "sync-progress",
            SyncProgress { username: username.to_string(), stage: stage.to_string(), page, count, expected },
        );
    };

    let client = Client::new(LIST_DELAY)?;
    let data = scrape_profile(&client, username, &|p: Progress| emit(p.stage, p.page, p.count, p.expected)).await?;

    emit("saving", 0, data.watched.len() + data.watchlist.len(), None);
    // O lock só é segurado aqui, sem nenhum `await` por perto.
    let summary = {
        let mut conn = db.conn.lock().map_err(db_err)?;
        let id = store::save_profile(&mut conn, &data.info, username, &data.watched, &data.watchlist)
            .map_err(db_err)?;
        store::get_profile(&conn, id).map_err(db_err)?
    };
    emit("done", 0, summary.watched_count as usize, None);
    // Completa gêneros/diretores/notas dos filmes novos sem o usuário precisar pedir.
    let _ = launch_import(app);
    Ok(summary)
}

/// Adiciona (ou re-sincroniza) um perfil a partir de URL ou username.
#[tauri::command]
pub async fn add_profile(app: AppHandle, db: State<'_, Db>, input: String) -> Result<ProfileSummary, String> {
    let username = parse_username(&input)?;
    sync_user(&app, &db, &username).await
}

#[tauri::command]
pub async fn sync_profile(app: AppHandle, db: State<'_, Db>, id: i64) -> Result<ProfileSummary, String> {
    let username = {
        let conn = db.conn.lock().map_err(db_err)?;
        store::username_of(&conn, id).map_err(db_err)?
    };
    sync_user(&app, &db, &username).await
}

#[tauri::command]
pub fn list_profiles(db: State<Db>) -> Result<Vec<ProfileSummary>, String> {
    let conn = db.conn.lock().map_err(db_err)?;
    store::list_profiles(&conn).map_err(db_err)
}

#[tauri::command]
pub fn remove_profile(db: State<Db>, id: i64) -> Result<(), String> {
    let conn = db.conn.lock().map_err(db_err)?;
    store::remove_profile(&conn, id).map_err(db_err)
}

// ---------------------------------------------------------------------------
// Detalhes dos filmes, em duas etapas:
//   1) Importação dos arquivos TSV oficiais do IMDb (sem chave, sem limite diário):
//      gêneros, diretores, duração, ano, nota, votos.
//   2) Pôsteres pelo autocompletar do IMDb, por ID exato (sem chave).
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct Enricher {
    // etapa 2 (pôsteres)
    running: AtomicBool,
    cancel: AtomicBool,
    // etapa 1 (importação)
    importing: AtomicBool,
    import_cancel: AtomicBool,
    // busca de pôsteres sob demanda: cada chamada nova cancela a anterior
    lazy_gen: AtomicU64,
}

// ---- etapa 1: importação do IMDb ----

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ImportProgress {
    /// idle | running | finished | stopped | error
    state: String,
    /// download | basics | ratings | crew | names | saving
    phase: String,
    message: Option<String>,
    bytes_done: u64,
    bytes_total: Option<u64>,
    /// arquivo atual do download (1..=file_count)
    file_index: usize,
    file_count: usize,
    matched: usize,
    total: usize,
    /// filmes ainda sem detalhes
    pending: i64,
}

impl ImportProgress {
    fn new(state: &str, phase: &str) -> Self {
        Self {
            state: state.into(),
            phase: phase.into(),
            message: None,
            bytes_done: 0,
            bytes_total: None,
            file_index: 0,
            file_count: imdb::FILES.len(),
            matched: 0,
            total: 0,
            pending: 0,
        }
    }
    fn msg(mut self, m: impl Into<String>) -> Self {
        self.message = Some(m.into());
        self
    }
    fn counts(mut self, matched: usize, total: usize) -> Self {
        self.matched = matched;
        self.total = total;
        self
    }
}

#[tauri::command]
pub fn import_status(db: State<Db>, enricher: State<Enricher>) -> ImportProgress {
    let (pending, total) = db
        .conn
        .lock()
        .ok()
        .and_then(|c| store::import_counts(&c).ok())
        .unwrap_or((0, 0));
    let state = if enricher.importing.load(Ordering::SeqCst) { "running" } else { "idle" };
    let mut p = ImportProgress::new(state, "").counts((total - pending) as usize, total as usize);
    p.pending = pending;
    p
}

/// Dispara a importação em segundo plano (erro se já houver uma rodando).
fn launch_import(app: &AppHandle) -> Result<(), String> {
    let enricher = app.state::<Enricher>();
    if enricher.importing.swap(true, Ordering::SeqCst) {
        return Err("A importação já está em andamento.".into());
    }
    enricher.import_cancel.store(false, Ordering::SeqCst);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        run_import(&app).await;
        app.state::<Enricher>().importing.store(false, Ordering::SeqCst);
    });
    Ok(())
}

#[tauri::command]
pub fn start_import(app: AppHandle) -> Result<(), String> {
    launch_import(&app)
}

#[tauri::command]
pub fn stop_import(enricher: State<Enricher>) {
    enricher.import_cancel.store(true, Ordering::SeqCst);
}

fn emit_import(app: &AppHandle, p: ImportProgress) {
    let _ = app.emit("imdb-progress", p);
}

fn import_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path().app_data_dir().map(|d| d.join("imdb")).map_err(|e| e.to_string())
}

async fn run_import(app: &AppHandle) {
    let db = app.state::<Db>();
    let enricher = app.state::<Enricher>();

    let pending_now =
        || db.conn.lock().ok().and_then(|c| store::import_counts(&c).ok()).unwrap_or((0, 0));
    let send = |mut p: ImportProgress| {
        p.pending = pending_now().0;
        emit_import(app, p);
    };

    let dir = match import_dir(app).and_then(|d| std::fs::create_dir_all(&d).map(|_| d).map_err(|e| e.to_string())) {
        Ok(d) => d,
        Err(e) => return send(ImportProgress::new("error", "download").msg(e)),
    };

    let mut force = false;
    loop {
        // 1) arquivos: só baixa se faltarem (ou no refresh forçado)
        let dl = imdb::ensure_files(&dir, &enricher.import_cancel, force, &|d: imdb::Download| {
            let mut p = ImportProgress::new("running", "download").msg(d.file);
            p.bytes_done = d.done;
            p.bytes_total = d.total;
            p.file_index = d.index;
            p.file_count = d.count;
            send(p);
        })
        .await;
        if let Err(e) = dl {
            let state = if e == "cancelado" { "stopped" } else { "error" };
            let msg = if force { format!("Não consegui atualizar os arquivos do IMDb ({e}). Os filmes sem correspondência continuam na fila.") } else { e };
            return send(ImportProgress::new(state, "download").msg(msg));
        }

        // 2) quais filmes procurar
        let pending = match db.conn.lock().map_err(db_err).and_then(|c| store::pending_import(&c).map_err(db_err)) {
            Ok(p) => p,
            Err(e) => return send(ImportProgress::new("error", "basics").msg(e)),
        };
        if pending.is_empty() {
            let (_, total) = pending_now();
            return send(
                ImportProgress::new("finished", "saving")
                    .msg("Nenhum filme novo para importar.")
                    .counts(total as usize, total as usize),
            );
        }
        let total = pending.len();
        let wants: Vec<imdb::Want> = pending
            .iter()
            .map(|f| imdb::Want { film_id: f.id, title: f.title.clone(), year: f.year })
            .collect();

        // 3) leitura em streaming dos TSV (trabalho pesado: fora da thread async)
        let app2 = app.clone();
        let dir2 = dir.clone();
        let joined = tauri::async_runtime::spawn_blocking(move || {
            // notificações de progresso no máximo a cada 150 ms (o arquivo tem milhões de linhas)
            let last = std::sync::Mutex::new((String::new(), std::time::Instant::now()));
            imdb::match_films(&dir2, &wants, &|phase: &str, done: u64, total: u64| {
                let mut g = last.lock().unwrap();
                let edge = done == 0 || done >= total;
                if g.0 == phase && !edge && g.1.elapsed() < std::time::Duration::from_millis(150) {
                    return;
                }
                *g = (phase.to_string(), std::time::Instant::now());
                let mut p = ImportProgress::new("running", phase).counts(0, wants.len());
                p.bytes_done = done;
                p.bytes_total = Some(total);
                emit_import(&app2, p);
            })
        })
        .await;
        let matched = match joined {
            Ok(Ok(m)) => m,
            Ok(Err(e)) => {
                // arquivo corrompido/incompleto: apaga para baixar de novo
                let _ = imdb::clear_cache(&dir);
                return send(
                    ImportProgress::new("error", "basics")
                        .msg(format!("Falha ao ler os arquivos do IMDb ({e}). Eles serão baixados de novo na próxima tentativa."))
                        .counts(0, total),
                );
            }
            Err(e) => return send(ImportProgress::new("error", "basics").msg(e.to_string()).counts(0, total)),
        };

        // 4) gravar
        send(ImportProgress::new("running", "saving").counts(matched.len(), total));
        let ok: HashSet<i64> = matched.iter().map(|m| m.film_id).collect();
        let unmatched = pending.iter().filter(|f| !ok.contains(&f.id)).count();
        // Sobraram filmes e os arquivos são velhos? Pode ser lançamento recente: atualiza e tenta de novo.
        let refresh = unmatched > 0 && !force && imdb::is_stale(&dir);

        let saved: Result<(), String> = (|| {
            let mut conn = db.conn.lock().map_err(db_err)?;
            for m in &matched {
                store::save_film_details(&mut conn, m.film_id, &m.details).map_err(db_err)?;
            }
            if !refresh {
                for f in pending.iter().filter(|f| !ok.contains(&f.id)) {
                    store::mark_film_failed(&conn, f.id, "imdb_no_match").map_err(db_err)?;
                }
            }
            Ok(())
        })();
        if let Err(e) = saved {
            return send(ImportProgress::new("error", "saving").msg(e).counts(matched.len(), total));
        }
        if refresh {
            force = true;
            continue;
        }
        return send(ImportProgress::new("finished", "saving").counts(matched.len(), total));
    }
}

// ---- sugestão de perfis (a partir do perfil principal) ----

#[derive(Serialize, serde::Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Suggested {
    username: String,
    display_name: Option<String>,
    avatar_url: Option<String>,
    /// você segue e a pessoa segue você de volta
    mutual: bool,
}

#[derive(Serialize, serde::Deserialize, Clone)]
pub struct SuggestedList {
    owner: String,
    items: Vec<Suggested>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SuggestProgress {
    kind: String,
    page: u32,
    count: usize,
}

const MAX_PEOPLE_PAGES: u32 = 20;

/// Quem o perfil principal segue, com "mútuo" primeiro. Usa o resultado guardado, a menos que `refresh`.
#[tauri::command]
pub async fn suggest_profiles(app: AppHandle, db: State<'_, Db>, refresh: bool) -> Result<SuggestedList, String> {
    let (owner, key) = {
        let conn = db.conn.lock().map_err(db_err)?;
        let id: i64 = store::get_setting(&conn, "main_profile_id")
            .map_err(db_err)?
            .and_then(|v| v.parse().ok())
            .ok_or("Defina um perfil principal primeiro.")?;
        let owner = store::username_of(&conn, id).map_err(db_err)?;
        let key = format!("suggestions:{owner}");
        if !refresh {
            if let Some(list) = store::get_setting(&conn, &key)
                .map_err(db_err)?
                .and_then(|j| serde_json::from_str::<SuggestedList>(&j).ok())
            {
                return Ok(list);
            }
        }
        (owner, key)
    };

    let client = Client::new(LIST_DELAY)?;
    let emit = |kind: &'static str| {
        let app = app.clone();
        move |page: u32, count: usize| {
            let _ = app.emit("suggest-progress", SuggestProgress { kind: kind.into(), page, count });
        }
    };
    let following = crate::scraper::sync::fetch_people(&client, &owner, "following", MAX_PEOPLE_PAGES, &emit("following")).await?;
    // Seguidores só servem para marcar "mútuo": se falhar, segue sem isso.
    let followers = crate::scraper::sync::fetch_people(&client, &owner, "followers", MAX_PEOPLE_PAGES, &emit("followers"))
        .await
        .unwrap_or_default();

    let mut items: Vec<Suggested> = following
        .into_iter()
        .map(|p| Suggested {
            mutual: followers.iter().any(|f| f.username == p.username),
            username: p.username,
            display_name: p.display_name,
            avatar_url: p.avatar_url,
        })
        .collect();
    items.sort_by_key(|s| !s.mutual); // sort estável: mantém a ordem original dentro de cada grupo

    let list = SuggestedList { owner, items };
    if let Ok(json) = serde_json::to_string(&list) {
        let conn = db.conn.lock().map_err(db_err)?;
        let _ = store::set_setting(&conn, &key, &json);
    }
    Ok(list)
}

// ---- cache do IMDb e "apagar tudo" ----

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImdbCache {
    #[serde(flatten)]
    info: imdb::CacheInfo,
    /// filmes que não casaram com o IMDb
    unmatched: i64,
}

#[tauri::command]
pub fn imdb_cache_info(app: AppHandle, db: State<Db>) -> Result<ImdbCache, String> {
    let info = imdb::cache_info(&import_dir(&app)?);
    let unmatched = {
        let conn = db.conn.lock().map_err(db_err)?;
        store::unmatched_count(&conn).map_err(db_err)?
    };
    Ok(ImdbCache { info, unmatched })
}

/// Recoloca os "sem correspondência" na fila e já roda a importação.
#[tauri::command]
pub fn retry_unmatched(app: AppHandle, db: State<Db>) -> Result<usize, String> {
    let n = {
        let conn = db.conn.lock().map_err(db_err)?;
        store::reset_unmatched(&conn).map_err(db_err)?
    };
    if n > 0 {
        launch_import(&app)?;
    }
    Ok(n)
}

fn ensure_idle(enricher: &Enricher) -> Result<(), String> {
    if enricher.importing.load(Ordering::SeqCst) || enricher.running.load(Ordering::SeqCst) {
        return Err("Há um download em andamento. Pare-o antes de apagar.".into());
    }
    Ok(())
}

#[tauri::command]
pub fn clear_imdb_cache(app: AppHandle, enricher: State<Enricher>) -> Result<(), String> {
    ensure_idle(&enricher)?;
    imdb::clear_cache(&import_dir(&app)?).map_err(|e| e.to_string())
}

/// Apaga TUDO que o app guarda: banco (perfis, filmes, pôsteres, configurações) e arquivos do IMDb.
#[tauri::command]
pub fn wipe_all_data(app: AppHandle, db: State<Db>, enricher: State<Enricher>) -> Result<(), String> {
    ensure_idle(&enricher)?;
    enricher.lazy_gen.fetch_add(1, Ordering::SeqCst); // cancela buscas de pôster sob demanda
    {
        let mut conn = db.conn.lock().map_err(db_err)?;
        store::wipe_all(&mut conn).map_err(db_err)?;
    }
    imdb::clear_cache(&import_dir(&app)?).map_err(|e| e.to_string())
}

// ---- etapa 2: pôsteres (IMDb, sem chave) ----

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EnrichProgress {
    /// idle | running | stopped | finished | blocked | error
    state: String,
    done: i64,
    total: i64,
    current: Option<String>,
    message: Option<String>,
}

fn counts(db: &Db) -> (i64, i64) {
    db.conn
        .lock()
        .ok()
        .and_then(|c| store::poster_counts(&c).ok())
        .unwrap_or((0, 0))
}

#[tauri::command]
pub fn enrichment_status(db: State<Db>, enricher: State<Enricher>) -> EnrichProgress {
    let (done, total) = counts(&db);
    let running = enricher.running.load(Ordering::SeqCst);
    EnrichProgress {
        state: if running { "running" } else { "idle" }.into(),
        done,
        total,
        current: None,
        message: None,
    }
}

#[tauri::command]
pub fn start_enrichment(app: AppHandle, enricher: State<Enricher>) -> Result<(), String> {
    if enricher.running.swap(true, Ordering::SeqCst) {
        return Err("A busca de pôsteres já está em andamento.".into());
    }
    enricher.cancel.store(false, Ordering::SeqCst);
    tauri::async_runtime::spawn(async move {
        run_enrichment(&app).await;
        app.state::<Enricher>().running.store(false, Ordering::SeqCst);
    });
    Ok(())
}

#[tauri::command]
pub fn stop_enrichment(enricher: State<Enricher>) {
    enricher.cancel.store(true, Ordering::SeqCst);
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct PosterReady {
    film_id: i64,
    url: Option<String>,
}

/// Busca o pôster só dos filmes pedidos (os que estão aparecendo nas sugestões), um por vez,
/// avisando a tela a cada um (`poster-ready`). Uma chamada nova cancela a anterior.
#[tauri::command]
pub async fn fetch_posters(
    app: AppHandle,
    db: State<'_, Db>,
    enricher: State<'_, Enricher>,
    ids: Vec<i64>,
) -> Result<(), String> {
    let my_gen = enricher.lazy_gen.fetch_add(1, Ordering::SeqCst) + 1;

    let jobs: Vec<store::PosterJob> = {
        let conn = db.conn.lock().map_err(db_err)?;
        let mut v = Vec::new();
        for id in ids.iter().take(200) {
            if let Some(j) = store::poster_job(&conn, *id).map_err(db_err)? {
                v.push(j);
            }
        }
        v
    };
    if jobs.is_empty() {
        return Ok(());
    }

    let client = Posters::new()?;
    let mut failures = 0;
    for job in jobs {
        if enricher.lazy_gen.load(Ordering::SeqCst) != my_gen {
            return Ok(()); // substituída por uma chamada mais nova
        }
        match client.poster_for(&job.imdb_id).await {
            Ok(url) => {
                {
                    let conn = db.conn.lock().map_err(db_err)?;
                    store::save_poster(&conn, job.id, url.as_deref()).map_err(db_err)?;
                }
                let _ = app.emit("poster-ready", PosterReady { film_id: job.id, url });
                failures = 0;
            }
            Err(e @ PosterError::Blocked(_)) => return Err(e.to_string()),
            Err(e) => {
                failures += 1;
                if failures >= 3 {
                    return Err(e.to_string());
                }
            }
        }
    }
    Ok(())
}

fn peek_poster(db: &Db) -> Result<(Option<store::PosterJob>, i64, i64), String> {
    let conn = db.conn.lock().map_err(db_err)?;
    let next = store::next_poster(&conn).map_err(db_err)?;
    let (done, total) = store::poster_counts(&conn).map_err(db_err)?;
    Ok((next, done, total))
}

async fn run_enrichment(app: &AppHandle) {
    let emit = |state: &str, done: i64, total: i64, current: Option<String>, message: Option<String>| {
        let _ = app.emit(
            "enrich-progress",
            EnrichProgress { state: state.into(), done, total, current, message },
        );
    };
    let db = app.state::<Db>();
    let enricher = app.state::<Enricher>();

    let client = match Posters::new() {
        Ok(c) => c,
        Err(e) => return emit("error", 0, 0, None, Some(e)),
    };

    let mut failures = 0;
    loop {
        let (job, done, total) = match peek_poster(&db) {
            Ok(x) => x,
            Err(e) => return emit("error", 0, 0, None, Some(e)),
        };
        if enricher.cancel.load(Ordering::SeqCst) {
            return emit("stopped", done, total, None, None);
        }
        let Some(job) = job else {
            return emit("finished", done, total, None, None);
        };
        emit("running", done, total, Some(job.title.clone()), None);

        match client.poster_for(&job.imdb_id).await {
            Ok(url) => {
                let saved = db
                    .conn
                    .lock()
                    .map_err(db_err)
                    .and_then(|c| store::save_poster(&c, job.id, url.as_deref()).map_err(db_err));
                if let Err(e) = saved {
                    return emit("error", done, total, None, Some(e));
                }
                failures = 0;
            }
            // Bloqueio: parar IMEDIATAMENTE, sem insistir.
            Err(e @ PosterError::Blocked(_)) => return emit("blocked", done, total, None, Some(e.to_string())),
            Err(e) => {
                failures += 1;
                if failures >= 3 {
                    return emit("error", done, total, None, Some(e.to_string()));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Análises
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn profile_stats(db: State<Db>, id: i64) -> Result<Stats, String> {
    let conn = db.conn.lock().map_err(db_err)?;
    stats::compute(&conn, id).map_err(db_err)
}

#[tauri::command]
pub fn compare_profiles(db: State<Db>, ids: Vec<i64>) -> Result<Comparison, String> {
    let conn = db.conn.lock().map_err(db_err)?;
    group::compare(&conn, &ids).map_err(db_err)
}

#[tauri::command]
pub fn recommend_group(db: State<Db>, ids: Vec<i64>, config: RecommendConfig) -> Result<Recommendation, String> {
    let conn = db.conn.lock().map_err(db_err)?;
    recommend::recommend(&conn, &ids, &config).map_err(db_err)
}

// ---------------------------------------------------------------------------
// Configurações simples (chave → texto)
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn get_setting(db: State<Db>, key: String) -> Result<Option<String>, String> {
    let conn = db.conn.lock().map_err(db_err)?;
    store::get_setting(&conn, &key).map_err(db_err)
}

#[tauri::command]
pub fn set_setting(db: State<Db>, key: String, value: String) -> Result<(), String> {
    let conn = db.conn.lock().map_err(db_err)?;
    store::set_setting(&conn, &key, &value).map_err(db_err)
}
