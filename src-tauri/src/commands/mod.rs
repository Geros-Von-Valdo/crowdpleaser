//! Comandos chamados pelo front (`invoke`), um submódulo por assunto. O estado compartilhado
//! (banco e tarefas em segundo plano) e os nomes de eventos ficam aqui.
//!
//! Todo comando devolve [`AppResult`]: em caso de erro o front recebe um código
//! (`{ code, ...params }`) e monta a mensagem no idioma escolhido.

pub mod analysis;
pub mod data;
pub mod imdb_import;
pub mod posters;
pub mod profiles;
pub mod settings;
pub mod share;
pub mod suggestions;

use crate::error::{AppError, AppResult};
use crate::scraper::http::{Client, LIST_DELAY};
use rusqlite::Connection;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex, MutexGuard,
    },
};
use tauri::{AppHandle, Manager};

/// Nomes dos eventos emitidos para o front (espelhados em `src/api.ts`).
pub mod events {
    pub const SYNC_PROGRESS: &str = "sync-progress";
    /// etapa da verificação rápida de um perfil (1 de 3: perfil, watchlist, diário)
    pub const CHECK_PROGRESS: &str = "check-progress";
    pub const IMDB_PROGRESS: &str = "imdb-progress";
    pub const POSTERS_PROGRESS: &str = "posters-progress";
    pub const POSTER_READY: &str = "poster-ready";
    pub const SUGGEST_PROGRESS: &str = "suggest-progress";
}

/// Banco local: uma conexão de escrita e uma só de leitura (para as análises, que podem ser
/// pesadas e não devem esperar uma importação terminar). Nunca segure um lock durante um `await`.
pub struct Db {
    writer: Mutex<Connection>,
    reader: Mutex<Connection>,
    pub path: PathBuf,
}

fn lock(m: &Mutex<Connection>) -> AppResult<MutexGuard<'_, Connection>> {
    m.lock().map_err(|e| AppError::Database { detail: e.to_string() })
}

impl Db {
    pub fn new(writer: Connection, reader: Connection, path: PathBuf) -> Self {
        Self { writer: Mutex::new(writer), reader: Mutex::new(reader), path }
    }

    /// Conexão de escrita, para quando várias operações precisam do mesmo lock.
    pub fn lock(&self) -> AppResult<MutexGuard<'_, Connection>> {
        lock(&self.writer)
    }

    /// Roda `f` com a conexão de escrita.
    pub fn with<T>(&self, f: impl FnOnce(&mut Connection) -> rusqlite::Result<T>) -> AppResult<T> {
        Ok(f(&mut *self.lock()?)?)
    }

    /// Roda `f` com a conexão só de leitura.
    pub fn read<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> AppResult<T> {
        Ok(f(&*lock(&self.reader)?)?)
    }
}

/// Roda trabalho pesado (consultas e cálculos) fora da thread principal, para não travar a janela.
pub(crate) async fn blocking<T, F>(app: &AppHandle, f: F) -> AppResult<T>
where
    T: Send + 'static,
    F: FnOnce(&Db) -> AppResult<T> + Send + 'static,
{
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || f(&app.state::<Db>())).await?
}

/// Cliente único do Letterboxd: sincronizações, verificações e sugestões dividem o mesmo ritmo
/// de requisições, mesmo quando acontecem ao mesmo tempo.
pub struct Letterboxd(pub Client, pub ProfileTurn);

/// Fila dos downloads de perfil: um por vez (os demais esperam a vez, na ordem de chegada).
#[derive(Default)]
pub struct ProfileTurn(tokio::sync::Mutex<()>);

impl ProfileTurn {
    pub async fn lock(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.0.lock().await
    }

    /// Espera até nenhum perfil estar baixando (nem na fila do backend). Tarefas de fundo que
    /// usam o mesmo cliente (ex.: busca do link do IMDb) chamam isto antes de cada requisição,
    /// para o download que o usuário pediu passar na frente.
    pub async fn wait_idle(&self) {
        drop(self.0.lock().await);
    }
}

/// Cancelar o download de perfil em andamento (botão "Cancelar"). Quem baixa registra o
/// username em `begin` e corre o download contra `notify`; `cancel` acorda quem está baixando.
#[derive(Default)]
pub struct SyncCancel {
    current: std::sync::Mutex<Option<String>>,
    pub notify: tokio::sync::Notify,
}

impl SyncCancel {
    pub fn begin(&self, username: &str) {
        *self.current.lock().unwrap_or_else(|e| e.into_inner()) = Some(username.to_string());
    }
    pub fn end(&self) {
        *self.current.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    /// Cancela o download de `username` (ou o que estiver rodando, se `None`). `true` se havia um.
    pub fn cancel(&self, username: Option<&str>) -> bool {
        let cur = self.current.lock().unwrap_or_else(|e| e.into_inner());
        let hit = match (cur.as_deref(), username) {
            (Some(c), Some(u)) => c == u,
            (Some(_), None) => true,
            _ => false,
        };
        if hit {
            self.notify.notify_waiters();
        }
        hit
    }
}

impl Letterboxd {
    pub fn new() -> AppResult<Self> {
        Ok(Self(Client::new(LIST_DELAY)?, ProfileTurn::default()))
    }
}

/// Uma tarefa em segundo plano: só uma por vez, e pode receber pedido de parada.
#[derive(Default)]
pub struct Job {
    running: AtomicBool,
    cancel: AtomicBool,
}

impl Job {
    /// Marca como em andamento; `false` se já estava rodando.
    fn try_start(&self) -> bool {
        if self.running.swap(true, Ordering::SeqCst) {
            return false;
        }
        self.cancel.store(false, Ordering::SeqCst);
        true
    }

    fn finish(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    fn request_cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// Para quem precisa checar o pedido de parada por conta própria (ex.: o download do IMDb).
    fn cancel_flag(&self) -> &AtomicBool {
        &self.cancel
    }
}

/// Tarefas em segundo plano do app.
#[derive(Default)]
pub struct Jobs {
    /// etapa 1: importação dos arquivos do IMDb
    pub import: Job,
    /// etapa 2: busca de todos os pôsteres pendentes
    pub posters: Job,
    /// busca de pôsteres sob demanda: cada chamada nova incrementa e invalida a anterior
    lazy_posters: AtomicU64,
}

impl Jobs {
    /// Erro se houver download em andamento (para ações que apagam dados).
    fn ensure_idle(&self) -> AppResult<()> {
        if self.import.is_running() || self.posters.is_running() {
            return Err(AppError::DownloadRunning);
        }
        Ok(())
    }

    /// Nova geração da busca sob demanda (cancela a que estiver rodando).
    fn next_lazy_generation(&self) -> u64 {
        self.lazy_posters.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn lazy_generation(&self) -> u64 {
        self.lazy_posters.load(Ordering::SeqCst)
    }
}
