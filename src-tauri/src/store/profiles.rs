//! Perfis do Letterboxd e seus vínculos com filmes (assistidos / watchlist).

use crate::imdb::normalize;
use crate::scraper::parse::{ListItem, ProfileInfo};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSummary {
    pub id: i64,
    pub username: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    /// último download completo (UTC, "AAAA-MM-DD HH:MM:SS")
    pub last_synced_at: Option<String>,
    pub watched_count: i64,
    pub watchlist_count: i64,
    /// erro da última tentativa (sincronização ou verificação), como `AppError` em JSON; `None` se deu certo
    pub last_error: Option<serde_json::Value>,
    pub last_attempt_at: Option<String>,
    /// quantos filmes o site mostrava no último download completo
    pub synced_films_count: Option<i64>,
    /// quantos filmes o site mostrava na última leitura (download ou verificação); maior que
    /// `synced_films_count` = há filmes novos para baixar
    pub remote_films_count: Option<i64>,
    /// última verificação rápida (só a página do perfil)
    pub checked_at: Option<String>,
    /// watchlist que o site mostrava na última verificação (compare com `watchlist_count`)
    pub remote_watchlist_count: Option<i64>,
    /// marca da última atividade do diário no download e na última verificação
    pub synced_activity: Option<String>,
    pub remote_activity: Option<String>,
}

/// O que a verificação rápida leu do site.
#[derive(Debug, Default)]
pub struct ProfileCheck {
    pub films: Option<u32>,
    pub watchlist: Option<usize>,
    pub activity: Option<String>,
}

/// Substitui por completo os vínculos do perfil (sync completo: trata filmes removidos
/// da watchlist, notas alteradas etc.). Tudo em uma transação.
pub fn save_profile(
    conn: &mut Connection,
    info: &ProfileInfo,
    username: &str,
    watched: &[ListItem],
    watchlist: &[ListItem],
    activity: Option<&str>,
) -> rusqlite::Result<i64> {
    let tx = conn.transaction()?;

    tx.execute(
        "INSERT INTO profile (username, display_name, avatar_url, last_synced_at, last_attempt_at, checked_at,
                              synced_films_count, remote_films_count, last_error,
                              remote_watchlist_count, synced_activity, remote_activity)
         VALUES (?1, ?2, ?3, datetime('now'), datetime('now'), datetime('now'), ?4, ?4, NULL, ?5, ?6, ?6)
         ON CONFLICT(username) DO UPDATE SET
            display_name = excluded.display_name,
            avatar_url = excluded.avatar_url,
            last_synced_at = excluded.last_synced_at,
            last_attempt_at = excluded.last_attempt_at,
            checked_at = excluded.checked_at,
            synced_films_count = excluded.synced_films_count,
            remote_films_count = excluded.remote_films_count,
            remote_watchlist_count = excluded.remote_watchlist_count,
            synced_activity = excluded.synced_activity,
            remote_activity = excluded.remote_activity,
            last_error = NULL",
        params![username, info.display_name, info.avatar_url, info.films_count, watchlist.len() as i64, activity],
    )?;
    let profile_id: i64 =
        tx.query_row("SELECT id FROM profile WHERE username = ?1", [username], |r| r.get(0))?;

    tx.execute("DELETE FROM profile_film WHERE profile_id = ?1", [profile_id])?;

    {
        let mut upsert_film = tx.prepare(
            "INSERT INTO film (slug, title, year) VALUES (?1, ?2, ?3)
             ON CONFLICT(slug) DO UPDATE SET
                title = excluded.title,
                year = COALESCE(excluded.year, film.year)
             RETURNING id",
        )?;
        let mut link = tx.prepare(
            "INSERT OR REPLACE INTO profile_film (profile_id, film_id, status, rating, liked)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;

        for (items, status) in [(watched, "watched"), (watchlist, "watchlist")] {
            for it in items {
                let film_id: i64 =
                    upsert_film.query_row(params![it.slug, it.title, it.year], |r| r.get(0))?;
                link.execute(params![profile_id, film_id, status, it.rating, it.liked as i64])?;
            }
        }
    }

    tx.commit()?;
    Ok(profile_id)
}

const SUMMARY_SQL: &str = "
    SELECT p.id, p.username, p.display_name, p.avatar_url, p.last_synced_at,
           (SELECT COUNT(*) FROM profile_film WHERE profile_id = p.id AND status = 'watched'),
           (SELECT COUNT(*) FROM profile_film WHERE profile_id = p.id AND status = 'watchlist'),
           p.last_error, p.last_attempt_at, p.synced_films_count, p.remote_films_count, p.checked_at,
           p.remote_watchlist_count, p.synced_activity, p.remote_activity
    FROM profile p";

fn map_summary(r: &rusqlite::Row) -> rusqlite::Result<ProfileSummary> {
    let last_error: Option<String> = r.get(7)?;
    Ok(ProfileSummary {
        id: r.get(0)?,
        username: r.get(1)?,
        display_name: r.get(2)?,
        avatar_url: r.get(3)?,
        last_synced_at: r.get(4)?,
        watched_count: r.get(5)?,
        watchlist_count: r.get(6)?,
        last_error: last_error.and_then(|j| serde_json::from_str(&j).ok()),
        last_attempt_at: r.get(8)?,
        synced_films_count: r.get(9)?,
        remote_films_count: r.get(10)?,
        checked_at: r.get(11)?,
        remote_watchlist_count: r.get(12)?,
        synced_activity: r.get(13)?,
        remote_activity: r.get(14)?,
    })
}

pub fn list_profiles(conn: &Connection) -> rusqlite::Result<Vec<ProfileSummary>> {
    let mut stmt = conn.prepare(&format!("{SUMMARY_SQL} ORDER BY lower(coalesce(p.display_name, p.username))"))?;
    let rows = stmt.query_map([], map_summary)?;
    rows.collect()
}

pub fn get_profile(conn: &Connection, id: i64) -> rusqlite::Result<ProfileSummary> {
    conn.query_row(&format!("{SUMMARY_SQL} WHERE p.id = ?1"), [id], map_summary)
}

pub fn profile_id_of(conn: &Connection, username: &str) -> rusqlite::Result<Option<i64>> {
    conn.query_row("SELECT id FROM profile WHERE username = ?1", [username], |r| r.get(0)).optional()
}

/// Verificação rápida que deu certo: guarda o que o site mostra agora e limpa o erro.
/// Um dado que não pôde ser lido (`None`) mantém o valor anterior.
pub fn record_profile_check(conn: &Connection, id: i64, check: &ProfileCheck) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE profile SET remote_films_count = COALESCE(?2, remote_films_count),
                remote_watchlist_count = COALESCE(?3, remote_watchlist_count),
                remote_activity = COALESCE(?4, remote_activity),
                checked_at = datetime('now'), last_attempt_at = datetime('now'), last_error = NULL
         WHERE id = ?1",
        params![id, check.films, check.watchlist.map(|n| n as i64), check.activity],
    )?;
    Ok(())
}

/// Guarda o erro da última tentativa (`error_json` é um `AppError` serializado).
pub fn record_profile_error(conn: &Connection, id: i64, error_json: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE profile SET last_error = ?2, last_attempt_at = datetime('now') WHERE id = ?1",
        params![id, error_json],
    )?;
    Ok(())
}

/// Assistidos do último download (a base da leitura incremental), do mais novo para o mais antigo
/// na ordem em que foram gravados.
pub fn watched_items(conn: &Connection, username: &str) -> rusqlite::Result<Vec<ListItem>> {
    list_items(conn, username, "watched")
}

/// Watchlist do último download (base da leitura incremental da watchlist), na ordem gravada.
pub fn watchlist_items(conn: &Connection, username: &str) -> rusqlite::Result<Vec<ListItem>> {
    list_items(conn, username, "watchlist")
}

fn list_items(conn: &Connection, username: &str, status: &str) -> rusqlite::Result<Vec<ListItem>> {
    let mut st = conn.prepare(
        "SELECT f.slug, f.title, f.year, pf.rating, pf.liked
         FROM profile_film pf JOIN profile p ON p.id = pf.profile_id JOIN film f ON f.id = pf.film_id
         WHERE p.username = ?1 AND pf.status = ?2
         ORDER BY pf.rowid",
    )?;
    let rows = st.query_map(params![username, status], |r| {
        Ok(ListItem { slug: r.get(0)?, title: r.get(1)?, year: r.get(2)?, rating: r.get(3)?, liked: r.get::<_, i64>(4)? != 0 })
    })?;
    rows.collect()
}

/// Dias entre leituras completas: a incremental não vê nota ou curtida mudadas em filmes antigos.
pub const FULL_SYNC_EVERY_DAYS: i64 = 30;

/// A última leitura completa do perfil foi há mais de [`FULL_SYNC_EVERY_DAYS`] (ou nunca)?
pub fn needs_full_sync(conn: &Connection, username: &str) -> rusqlite::Result<bool> {
    let key = super::keys::full_sync(username);
    let recent: Option<bool> = conn
        .query_row(
            "SELECT value >= datetime('now', ?2) FROM app_setting WHERE key = ?1",
            params![key, format!("-{FULL_SYNC_EVERY_DAYS} days")],
            |r| r.get(0),
        )
        .optional()?;
    Ok(recent != Some(true))
}

pub fn username_of(conn: &Connection, id: i64) -> rusqlite::Result<String> {
    conn.query_row("SELECT username FROM profile WHERE id = ?1", [id], |r| r.get(0))
}

/// Filme vindo de um export oficial do Letterboxd (CSV/ZIP).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvFilm {
    pub title: String,
    pub year: Option<i32>,
    pub rating: Option<f32>,
    #[serde(default)]
    pub liked: bool,
    pub slug: Option<String>,
}

/// Gera um slug estável no estilo do Letterboxd quando o CSV só traz link curto (`boxd.it`).
fn slugify(title: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in title.nfd() {
        if c.is_alphanumeric() {
            for lc in c.to_lowercase() {
                if lc.is_ascii_alphanumeric() {
                    out.push(lc);
                    dash = false;
                }
            }
        } else if !out.is_empty() && !dash {
            out.push('-');
            dash = true;
        }
    }
    let s = out.trim_end_matches('-').to_string();
    if s.is_empty() { "film".into() } else { s }
}

/// Grava um perfil importado direto do CSV/ZIP oficial do Letterboxd (sem bater no site).
/// Casa filmes já existentes no banco por slug ou por `(título normalizado, ano)` para não duplicar
/// nada com perfis sincronizados pela web. Tudo em uma única transação.
pub fn save_csv_profile(
    conn: &mut Connection,
    username: &str,
    display_name: Option<&str>,
    watched: &[CsvFilm],
    watchlist: &[CsvFilm],
) -> rusqlite::Result<i64> {
    let tx = conn.transaction()?;

    tx.execute(
        "INSERT INTO profile (username, display_name, last_synced_at, last_attempt_at, checked_at,
                              synced_films_count, remote_films_count, last_error, remote_watchlist_count)
         VALUES (?1, ?2, datetime('now'), datetime('now'), datetime('now'), ?3, ?3, NULL, ?4)
         ON CONFLICT(username) DO UPDATE SET
            display_name = COALESCE(excluded.display_name, profile.display_name),
            last_synced_at = excluded.last_synced_at,
            last_attempt_at = excluded.last_attempt_at,
            checked_at = excluded.checked_at,
            synced_films_count = excluded.synced_films_count,
            remote_films_count = excluded.remote_films_count,
            remote_watchlist_count = excluded.remote_watchlist_count,
            last_error = NULL",
        params![username, display_name, watched.len() as i64, watchlist.len() as i64],
    )?;
    let profile_id: i64 = tx.query_row("SELECT id FROM profile WHERE username = ?1", [username], |r| r.get(0))?;
    tx.execute("DELETE FROM profile_film WHERE profile_id = ?1", [profile_id])?;

    // Índice em memória dos filmes já existentes para casar com perfis baixados do site.
    let mut by_slug: HashMap<String, i64> = HashMap::new();
    let mut by_title_year: HashMap<(String, Option<i32>), i64> = HashMap::new();
    {
        let mut st = tx.prepare("SELECT id, slug, title, year FROM film")?;
        let rows = st.query_map([], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<i32>>(3)?))
        })?;
        for row in rows {
            let (id, slug, title, year) = row?;
            by_slug.insert(slug, id);
            by_title_year.entry((normalize(&title), year)).or_insert(id);
        }
    }

    {
        let mut insert_film = tx.prepare("INSERT INTO film (slug, title, year) VALUES (?1, ?2, ?3) RETURNING id")?;
        let mut link = tx.prepare(
            "INSERT OR REPLACE INTO profile_film (profile_id, film_id, status, rating, liked)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        let mut seen_pair: HashSet<(i64, &str)> = HashSet::new();

        for (items, status) in [(watched, "watched"), (watchlist, "watchlist")] {
            for it in items {
                let title = it.title.trim();
                if title.is_empty() {
                    continue;
                }
                let norm = normalize(title);
                let film_id = if let Some(id) = it.slug.as_deref().and_then(|s| by_slug.get(s).copied()) {
                    id
                } else if let Some(id) = by_title_year.get(&(norm.clone(), it.year)).copied() {
                    id
                } else {
                    let base = it.slug.clone().unwrap_or_else(|| slugify(title));
                    let mut candidate = base.clone();
                    if by_slug.contains_key(&candidate) {
                        if let Some(y) = it.year {
                            candidate = format!("{base}-{y}");
                        }
                    }
                    let mut n = 2u32;
                    while by_slug.contains_key(&candidate) {
                        candidate = format!("{base}-{n}");
                        n += 1;
                    }
                    let id: i64 = insert_film.query_row(params![candidate, title, it.year], |r| r.get(0))?;
                    by_slug.insert(candidate, id);
                    by_title_year.entry((norm, it.year)).or_insert(id);
                    id
                };
                if seen_pair.insert((film_id, status)) {
                    let rating = it.rating.filter(|r| (0.5..=5.0).contains(r));
                    link.execute(params![profile_id, film_id, status, rating, it.liked as i64])?;
                }
            }
        }
    }

    tx.commit()?;
    Ok(profile_id)
}

pub fn remove_profile(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    // ON DELETE CASCADE limpa profile_film; os filmes ficam no cache.
    conn.execute("DELETE FROM profile WHERE id = ?1", [id])?;
    Ok(())
}
