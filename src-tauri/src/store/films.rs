//! Detalhes dos filmes vindos dos arquivos TSV do IMDb (etapa 1): gêneros, diretores,
//! elenco, duração, ano, nota, votos e `imdb_id`.

use super::IN_ANY_PROFILE;
use crate::imdb::FilmDetails;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;

/// Motivo gravado em `film.details_error` quando o filme não casou com nenhum título do IMDb.
pub const NO_MATCH: &str = "imdb_no_match";

#[derive(Debug, PartialEq)]
pub struct PendingFilm {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub year: Option<i32>,
}

/// Filmes de algum perfil cujos detalhes ainda não foram tentados (exceto ignorados).
pub fn pending_import(conn: &Connection) -> rusqlite::Result<Vec<PendingFilm>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT f.id, f.slug, f.title, f.year FROM film f
         WHERE f.details_fetched_at IS NULL AND f.ignored = 0 AND {IN_ANY_PROFILE}
         ORDER BY f.id"
    ))?;
    let rows = stmt.query_map([], |r| {
        Ok(PendingFilm { id: r.get(0)?, slug: r.get(1)?, title: r.get(2)?, year: r.get(3)? })
    })?;
    rows.collect()
}

/// (pendentes, total) entre os filmes ativos (não ignorados) que pertencem a algum perfil.
pub fn import_counts(conn: &Connection) -> rusqlite::Result<(i64, i64)> {
    conn.query_row(
        &format!("SELECT COALESCE(SUM(f.details_fetched_at IS NULL), 0), COUNT(*) FROM film f WHERE f.ignored = 0 AND {IN_ANY_PROFILE}"),
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
}

fn write_film_details(tx: &Transaction, film_id: i64, d: &FilmDetails) -> rusqlite::Result<()> {
    tx.execute(
        "UPDATE film SET year = COALESCE(?2, year), runtime = ?3, avg_rating = ?4, rating_count = ?5,
                imdb_id = ?6, details_fetched_at = datetime('now'), details_error = NULL
         WHERE id = ?1",
        params![film_id, d.year, d.runtime, d.avg_rating, d.rating_count, d.imdb_id],
    )?;

    for table in ["film_genre", "film_director"] {
        tx.execute(&format!("DELETE FROM {table} WHERE film_id = ?1"), [film_id])?;
    }
    for g in &d.genres {
        tx.execute("INSERT OR IGNORE INTO genre (name) VALUES (?1)", [g])?;
        tx.execute(
            "INSERT OR IGNORE INTO film_genre (film_id, genre_id) SELECT ?1, id FROM genre WHERE name = ?2",
            params![film_id, g],
        )?;
    }
    for name in &d.directors {
        let person_id = person_id(tx, name)?;
        tx.execute(
            "INSERT OR IGNORE INTO film_director (film_id, person_id) VALUES (?1, ?2)",
            params![film_id, person_id],
        )?;
    }
    Ok(())
}

/// Grava o resultado da importação dos TSV para um único filme. Um pôster já baixado é preservado.
#[cfg(test)]
pub fn save_film_details(conn: &mut Connection, film_id: i64, d: &FilmDetails) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    write_film_details(&tx, film_id, d)?;
    tx.commit()
}

/// Grava um lote inteiro de detalhes + falhas em uma única transação (muito mais rápido no SQLite WAL).
pub fn save_film_details_batch(
    conn: &mut Connection,
    matched: &[(i64, &FilmDetails)],
    failed: &[i64],
    fail_reason: &str,
) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    for (film_id, d) in matched {
        write_film_details(&tx, *film_id, d)?;
    }
    for film_id in failed {
        tx.execute(
            "UPDATE film SET details_fetched_at = datetime('now'), details_error = ?2 WHERE id = ?1",
            params![film_id, fail_reason],
        )?;
    }
    tx.commit()
}

/// O IMDb dá só o nome: reaproveita a pessoa se já existir (senão a contagem por pessoa racharia).
fn person_id(tx: &Transaction, name: &str) -> rusqlite::Result<i64> {
    let existing: Option<i64> = tx
        .query_row("SELECT id FROM person WHERE name = ?1 AND letterboxd_slug IS NULL", [name], |r| r.get(0))
        .optional()?;
    match existing {
        Some(id) => Ok(id),
        None => {
            tx.execute("INSERT INTO person (name) VALUES (?1)", [name])?;
            Ok(tx.last_insert_rowid())
        }
    }
}

/// Filmes de algum perfil já casados com o IMDb cujo elenco ainda não foi procurado: `(id, tconst)`.
pub fn pending_cast(conn: &Connection) -> rusqlite::Result<Vec<(i64, String)>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT f.id, f.imdb_id FROM film f
         WHERE f.imdb_id IS NOT NULL AND f.cast_fetched_at IS NULL AND f.ignored = 0 AND {IN_ANY_PROFILE}
         ORDER BY f.id"
    ))?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    rows.collect()
}

/// Quantos filmes aguardam a busca de elenco.
pub fn cast_pending_count(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row(
        &format!("SELECT COUNT(*) FROM film f WHERE f.imdb_id IS NOT NULL AND f.cast_fetched_at IS NULL AND f.ignored = 0 AND {IN_ANY_PROFILE}"),
        [],
        |r| r.get(0),
    )
}

fn write_cast(tx: &Transaction, film_id: i64, actors: &[String]) -> rusqlite::Result<()> {
    tx.execute("DELETE FROM film_actor WHERE film_id = ?1", [film_id])?;
    for (ord, name) in actors.iter().enumerate() {
        let person_id = person_id(tx, name)?;
        tx.execute(
            "INSERT OR IGNORE INTO film_actor (film_id, person_id, ord) VALUES (?1, ?2, ?3)",
            params![film_id, person_id, ord as i64],
        )?;
    }
    tx.execute("UPDATE film SET cast_fetched_at = datetime('now') WHERE id = ?1", [film_id])?;
    Ok(())
}

/// Grava o elenco (na ordem dos créditos) e marca o filme como procurado.
#[cfg(test)]
pub fn save_cast(conn: &mut Connection, film_id: i64, actors: &[String]) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    write_cast(&tx, film_id, actors)?;
    tx.commit()
}

/// Grava um lote inteiro de elencos numa única transação.
pub fn save_cast_batch(conn: &mut Connection, items: &[(i64, Vec<String>)]) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    for (film_id, actors) in items {
        write_cast(&tx, *film_id, actors)?;
    }
    tx.commit()
}

/// Por que um filme está sem detalhes (ou ignorado).
#[derive(Debug, Serialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum MissingReason {
    /// a importação ainda não passou por ele
    Pending,
    /// não casou com nenhum título do IMDb
    NoMatch,
    /// outro erro gravado
    Error,
    /// colocado pelo usuário na lista de ignorados
    Ignored,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingFilm {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub year: Option<i32>,
    pub reason: MissingReason,
    /// assistido por este perfil (ou por algum, sem perfil)
    pub watched: bool,
}

/// Filmes sem detalhes do IMDb (ou ignorados): de um perfil, ou de todos os perfis (`None`).
pub fn missing_films(conn: &Connection, profile_id: Option<i64>) -> rusqlite::Result<Vec<MissingFilm>> {
    let scope = match profile_id {
        Some(_) => "pf.profile_id = ?1",
        None => "?1 IS NULL",
    };
    let mut stmt = conn.prepare(&format!(
        "SELECT f.id, f.slug, f.title, f.year, f.details_fetched_at IS NULL, f.details_error,
                MAX(pf.status = 'watched'), f.ignored
         FROM film f JOIN profile_film pf ON pf.film_id = f.id
         WHERE (f.details_fetched_at IS NULL OR f.details_error IS NOT NULL OR f.ignored = 1) AND {scope}
         GROUP BY f.id
         ORDER BY f.title COLLATE NOCASE, f.year"
    ))?;
    let rows = stmt.query_map([profile_id], |r| {
        let pending: bool = r.get(4)?;
        let error: Option<String> = r.get(5)?;
        let ignored: bool = r.get::<_, i64>(7)? != 0;
        let reason = if ignored {
            MissingReason::Ignored
        } else if pending {
            MissingReason::Pending
        } else if error.as_deref() == Some(NO_MATCH) {
            MissingReason::NoMatch
        } else {
            MissingReason::Error
        };
        Ok(MissingFilm { id: r.get(0)?, slug: r.get(1)?, title: r.get(2)?, year: r.get(3)?, reason, watched: r.get(6)? })
    })?;
    rows.collect()
}

/// Coloca ou remove um filme da lista de ignorados (fora das filas do IMDb/pôsteres e sugestões).
pub fn set_film_ignored(conn: &Connection, film_id: i64, ignored: bool) -> rusqlite::Result<()> {
    conn.execute("UPDATE film SET ignored = ?2 WHERE id = ?1", params![film_id, ignored as i64])?;
    Ok(())
}

/// Marca o filme como "tentado" para que não fique na fila para sempre (ex.: [`NO_MATCH`]).
#[cfg(test)]
pub fn mark_film_failed(conn: &Connection, film_id: i64, reason: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE film SET details_fetched_at = datetime('now'), details_error = ?2 WHERE id = ?1",
        params![film_id, reason],
    )?;
    Ok(())
}

/// Filmes ativos (de algum perfil) que não tiveram correspondência no IMDb.
pub fn unmatched_count(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row(
        &format!("SELECT COUNT(*) FROM film f WHERE f.details_error = ?1 AND f.ignored = 0 AND {IN_ANY_PROFILE}"),
        [NO_MATCH],
        |r| r.get(0),
    )
}

/// Devolve os "sem correspondência" (não ignorados) para a fila de importação.
pub fn reset_unmatched(conn: &Connection) -> rusqlite::Result<usize> {
    conn.execute(
        "UPDATE film SET details_fetched_at = NULL, details_error = NULL WHERE details_error = ?1 AND ignored = 0",
        [NO_MATCH],
    )
}
