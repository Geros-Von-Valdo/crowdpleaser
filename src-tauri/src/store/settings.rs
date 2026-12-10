//! Configurações simples (chave → texto) e as chaves que o próprio backend usa.

use rusqlite::{params, Connection, OptionalExtension};

/// Chaves usadas também pelo front (ver `src/api.ts`).
pub mod keys {
    /// id do perfil principal ("eu")
    pub const MAIN_PROFILE_ID: &str = "main_profile_id";

    /// quando a última importação do IMDb terminou bem (UTC)
    pub const LAST_IMPORT_AT: &str = "last_import_at";
    /// quando a última busca de pôsteres chegou ao fim da fila (UTC)
    pub const LAST_POSTERS_AT: &str = "last_posters_at";

    /// Lista de sugestões de perfis guardada para o dono `owner`.
    pub fn suggestions(owner: &str) -> String {
        format!("suggestions:{owner}")
    }

    /// Quando o perfil teve a última leitura completa (UTC).
    pub fn full_sync(username: &str) -> String {
        format!("full_sync:{username}")
    }
}

pub fn get_setting(conn: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row("SELECT value FROM app_setting WHERE key = ?1", [key], |r| r.get(0))
        .optional()
}

/// Grava "agora" (UTC, mesmo formato do `datetime('now')` do SQLite) na chave.
pub fn touch_setting(conn: &Connection, key: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO app_setting (key, value) VALUES (?1, datetime('now'))
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [key],
    )?;
    Ok(())
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO app_setting (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}
