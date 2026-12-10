//! Estado do banco e "apagar tudo".

use super::{imdb_import, Db, Jobs};
use crate::error::AppResult;
use crate::{imdb, store};
use serde::Serialize;
use std::collections::BTreeMap;
use tauri::{AppHandle, State};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DbStatus {
    schema_version: i64,
    db_path: String,
    tables: BTreeMap<String, i64>,
}

/// Versão do schema e contagem de linhas por tabela (tela de Configurações).
#[tauri::command]
pub async fn db_status(app: AppHandle) -> AppResult<DbStatus> {
    super::blocking(&app, db_status_now).await
}

fn db_status_now(db: &Db) -> AppResult<DbStatus> {
    let (schema_version, tables) = db.with(|conn| {
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let mut tables = BTreeMap::new();
        for name in ["profile", "film", "genre", "person", "film_actor", "profile_film"] {
            // `name` vem de uma lista fixa, então a interpolação é segura.
            let n: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {name}"), [], |r| r.get(0))?;
            tables.insert(name.to_string(), n);
        }
        Ok((version, tables))
    })?;
    Ok(DbStatus { schema_version, db_path: db.path.display().to_string(), tables })
}

/// Apaga TUDO que o app guarda: banco (perfis, filmes, pôsteres, configurações) e arquivos do IMDb.
#[tauri::command]
pub fn wipe_all_data(app: AppHandle, db: State<Db>, jobs: State<Jobs>) -> AppResult<()> {
    jobs.ensure_idle()?;
    jobs.next_lazy_generation(); // cancela buscas de pôster sob demanda
    db.with(store::wipe_all)?;
    Ok(imdb::clear_cache(&imdb_import::import_dir(&app)?)?)
}
