//! Fila de pôsteres (etapa 2): filmes com `imdb_id` cujo pôster ainda não foi buscado.

use super::IN_ANY_PROFILE;
use rusqlite::{params, Connection, OptionalExtension};

#[derive(Debug, PartialEq)]
pub struct PosterJob {
    pub id: i64,
    pub imdb_id: String,
    pub title: String,
}

fn map_job(r: &rusqlite::Row) -> rusqlite::Result<PosterJob> {
    Ok(PosterJob { id: r.get(0)?, imdb_id: r.get(1)?, title: r.get(2)? })
}

/// Próximo filme com `imdb_id` ainda sem pôster. Quem aparece em mais perfis vem primeiro.
pub fn next_poster(conn: &Connection) -> rusqlite::Result<Option<PosterJob>> {
    conn.query_row(
        &format!(
            "SELECT f.id, f.imdb_id, f.title FROM film f
             WHERE f.imdb_id IS NOT NULL AND f.poster_fetched_at IS NULL AND f.ignored = 0 AND {IN_ANY_PROFILE}
             ORDER BY (SELECT COUNT(DISTINCT pf.profile_id) FROM profile_film pf WHERE pf.film_id = f.id) DESC, f.id
             LIMIT 1"
        ),
        [],
        map_job,
    )
    .optional()
}

/// Pôster pendente de UM filme específico (para a busca sob demanda). `None` se já foi tentado
/// ou se o filme não tem `imdb_id`.
pub fn poster_job(conn: &Connection, film_id: i64) -> rusqlite::Result<Option<PosterJob>> {
    conn.query_row(
        "SELECT id, imdb_id, title FROM film
         WHERE id = ?1 AND imdb_id IS NOT NULL AND poster_fetched_at IS NULL AND ignored = 0",
        [film_id],
        map_job,
    )
    .optional()
}

/// (já feitos, total) entre os filmes com `imdb_id`.
pub fn poster_counts(conn: &Connection) -> rusqlite::Result<(i64, i64)> {
    conn.query_row(
        &format!(
            "SELECT COALESCE(SUM(f.poster_fetched_at IS NOT NULL), 0), COUNT(*)
             FROM film f WHERE f.imdb_id IS NOT NULL AND f.ignored = 0 AND {IN_ANY_PROFILE}"
        ),
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
}

/// Grava o pôster (ou `None` se o IMDb não tem) e tira o filme da fila.
pub fn save_poster(conn: &Connection, film_id: i64, url: Option<&str>) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE film SET poster_url = COALESCE(?2, poster_url), poster_fetched_at = datetime('now') WHERE id = ?1",
        params![film_id, url],
    )?;
    Ok(())
}
