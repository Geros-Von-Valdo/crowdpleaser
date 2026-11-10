//! Persistência dos dados raspados + consultas de resumo.

use crate::imdb::FilmDetails;
use crate::scraper::parse::{ListItem, ProfileInfo};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSummary {
    pub id: i64,
    pub username: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub last_synced_at: Option<String>,
    pub watched_count: i64,
    pub watchlist_count: i64,
}

/// Substitui por completo os vínculos do perfil (sync completo: trata filmes removidos
/// da watchlist, notas alteradas etc.). Tudo em uma transação.
pub fn save_profile(
    conn: &mut Connection,
    info: &ProfileInfo,
    username: &str,
    watched: &[ListItem],
    watchlist: &[ListItem],
) -> rusqlite::Result<i64> {
    let tx = conn.transaction()?;

    tx.execute(
        "INSERT INTO profile (username, display_name, avatar_url, last_synced_at)
         VALUES (?1, ?2, ?3, datetime('now'))
         ON CONFLICT(username) DO UPDATE SET
            display_name = excluded.display_name,
            avatar_url = excluded.avatar_url,
            last_synced_at = excluded.last_synced_at",
        params![username, info.display_name, info.avatar_url],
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
           (SELECT COUNT(*) FROM profile_film WHERE profile_id = p.id AND status = 'watchlist')
    FROM profile p";

fn map_summary(r: &rusqlite::Row) -> rusqlite::Result<ProfileSummary> {
    Ok(ProfileSummary {
        id: r.get(0)?,
        username: r.get(1)?,
        display_name: r.get(2)?,
        avatar_url: r.get(3)?,
        last_synced_at: r.get(4)?,
        watched_count: r.get(5)?,
        watchlist_count: r.get(6)?,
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

pub fn username_of(conn: &Connection, id: i64) -> rusqlite::Result<String> {
    conn.query_row("SELECT username FROM profile WHERE id = ?1", [id], |r| r.get(0))
}

pub fn remove_profile(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    // ON DELETE CASCADE limpa profile_film; os filmes ficam no cache.
    conn.execute("DELETE FROM profile WHERE id = ?1", [id])?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Detalhes dos filmes
//   etapa 1 (TSV do IMDb): gêneros, diretores, duração, ano, nota, votos, imdb_id
//   etapa 2 (autocompletar do IMDb, por imdb_id): pôster
// ---------------------------------------------------------------------------

#[derive(Debug, PartialEq)]
pub struct PendingFilm {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub year: Option<i32>,
}

/// Filmes de algum perfil cujos detalhes ainda não foram tentados.
pub fn pending_import(conn: &Connection) -> rusqlite::Result<Vec<PendingFilm>> {
    let mut stmt = conn.prepare(
        "SELECT f.id, f.slug, f.title, f.year FROM film f
         WHERE f.details_fetched_at IS NULL
           AND EXISTS (SELECT 1 FROM profile_film pf WHERE pf.film_id = f.id)
         ORDER BY f.id",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(PendingFilm { id: r.get(0)?, slug: r.get(1)?, title: r.get(2)?, year: r.get(3)? })
    })?;
    rows.collect()
}

/// (pendentes, total) entre os filmes que pertencem a algum perfil.
pub fn import_counts(conn: &Connection) -> rusqlite::Result<(i64, i64)> {
    conn.query_row(
        "SELECT COALESCE(SUM(f.details_fetched_at IS NULL), 0), COUNT(*)
         FROM film f WHERE EXISTS (SELECT 1 FROM profile_film pf WHERE pf.film_id = f.id)",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
}

/// Grava o resultado da importação dos TSV. Um pôster já baixado é preservado.
pub fn save_film_details(conn: &mut Connection, film_id: i64, d: &FilmDetails) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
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
        // O IMDb dá só o nome: reaproveita a pessoa se já existir (senão a contagem por diretor racharia).
        let existing: Option<i64> = tx
            .query_row("SELECT id FROM person WHERE name = ?1 AND letterboxd_slug IS NULL", [name], |r| r.get(0))
            .optional()?;
        let person_id = match existing {
            Some(id) => id,
            None => {
                tx.execute("INSERT INTO person (name) VALUES (?1)", [name])?;
                tx.last_insert_rowid()
            }
        };
        tx.execute(
            "INSERT OR IGNORE INTO film_director (film_id, person_id) VALUES (?1, ?2)",
            params![film_id, person_id],
        )?;
    }
    tx.commit()
}

/// Marca o filme como "tentado" para que não fique na fila para sempre (ex.: sem correspondência no IMDb).
pub fn mark_film_failed(conn: &Connection, film_id: i64, reason: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE film SET details_fetched_at = datetime('now'), details_error = ?2 WHERE id = ?1",
        params![film_id, reason],
    )?;
    Ok(())
}

#[derive(Debug, PartialEq)]
pub struct PosterJob {
    pub id: i64,
    pub imdb_id: String,
    pub title: String,
}

/// Próximo filme com `imdb_id` ainda sem pôster. Quem aparece em mais perfis vem primeiro.
pub fn next_poster(conn: &Connection) -> rusqlite::Result<Option<PosterJob>> {
    conn.query_row(
        "SELECT f.id, f.imdb_id, f.title FROM film f
         WHERE f.imdb_id IS NOT NULL AND f.poster_fetched_at IS NULL
           AND EXISTS (SELECT 1 FROM profile_film pf WHERE pf.film_id = f.id)
         ORDER BY (SELECT COUNT(DISTINCT pf.profile_id) FROM profile_film pf WHERE pf.film_id = f.id) DESC, f.id
         LIMIT 1",
        [],
        |r| Ok(PosterJob { id: r.get(0)?, imdb_id: r.get(1)?, title: r.get(2)? }),
    )
    .optional()
}

/// Filmes (de algum perfil) que não tiveram correspondência no IMDb.
pub fn unmatched_count(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT COUNT(*) FROM film f WHERE f.details_error = 'imdb_no_match'
           AND EXISTS (SELECT 1 FROM profile_film pf WHERE pf.film_id = f.id)",
        [],
        |r| r.get(0),
    )
}

/// Devolve os "sem correspondência" para a fila de importação.
pub fn reset_unmatched(conn: &Connection) -> rusqlite::Result<usize> {
    conn.execute(
        "UPDATE film SET details_fetched_at = NULL, details_error = NULL WHERE details_error = 'imdb_no_match'",
        [],
    )
}

/// Apaga TUDO que o app guardou (perfis, filmes, pôsteres, configurações). O schema continua.
pub fn wipe_all(conn: &mut Connection) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    for table in [
        "profile_film", "film_genre", "film_director", "film_country", "film_language",
        "film", "genre", "person", "profile", "app_setting",
    ] {
        tx.execute(&format!("DELETE FROM {table}"), [])?;
    }
    tx.commit()?;
    conn.execute_batch("VACUUM")?; // devolve o espaço em disco
    Ok(())
}

/// Pôster pendente de UM filme específico (para a busca sob demanda). `None` se já foi tentado
/// ou se o filme não tem `imdb_id`.
pub fn poster_job(conn: &Connection, film_id: i64) -> rusqlite::Result<Option<PosterJob>> {
    conn.query_row(
        "SELECT id, imdb_id, title FROM film
         WHERE id = ?1 AND imdb_id IS NOT NULL AND poster_fetched_at IS NULL",
        [film_id],
        |r| Ok(PosterJob { id: r.get(0)?, imdb_id: r.get(1)?, title: r.get(2)? }),
    )
    .optional()
}

/// (já feitos, total) entre os filmes com imdb_id.
pub fn poster_counts(conn: &Connection) -> rusqlite::Result<(i64, i64)> {
    conn.query_row(
        "SELECT COALESCE(SUM(f.poster_fetched_at IS NOT NULL), 0), COUNT(*)
         FROM film f WHERE f.imdb_id IS NOT NULL AND EXISTS (SELECT 1 FROM profile_film pf WHERE pf.film_id = f.id)",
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

pub fn get_setting(conn: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    match conn.query_row("SELECT value FROM app_setting WHERE key = ?1", [key], |r| r.get(0)) {
        Ok(v) => Ok(Some(v)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO app_setting (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::scraper::parse::{parse_film_list, parse_profile};

    const FILMS_P1: &str = include_str!("../../tests/fixtures/films_p1.html");
    const FILMS_P2: &str = include_str!("../../tests/fixtures/films_p2.html");
    const WATCHLIST: &str = include_str!("../../tests/fixtures/watchlist.html");
    const PROFILE: &str = include_str!("../../tests/fixtures/profile.html");

    #[test]
    fn save_list_resync_remove() {
        let mut conn = db::open_in_memory().unwrap();
        let info = parse_profile(PROFILE).unwrap();
        let mut watched = parse_film_list(FILMS_P1).items;
        watched.extend(parse_film_list(FILMS_P2).items);
        let watchlist = parse_film_list(WATCHLIST).items;

        let id = save_profile(&mut conn, &info, "test_user", &watched, &watchlist).unwrap();
        let s = get_profile(&conn, id).unwrap();
        assert_eq!(s.watched_count, 144);
        assert_eq!(s.watchlist_count, 100);
        assert!(s.last_synced_at.is_some());

        // sync de novo não duplica nada
        let id2 = save_profile(&mut conn, &info, "test_user", &watched, &watchlist).unwrap();
        assert_eq!(id, id2);
        assert_eq!(list_profiles(&conn).unwrap().len(), 1);
        assert_eq!(get_profile(&conn, id).unwrap().watched_count, 144);

        // filme removido da watchlist some no resync
        save_profile(&mut conn, &info, "test_user", &watched, &watchlist[..10]).unwrap();
        assert_eq!(get_profile(&conn, id).unwrap().watchlist_count, 10);

        // nota e like gravados
        let (rating, liked): (f64, i64) = conn
            .query_row(
                "SELECT pf.rating, pf.liked FROM profile_film pf JOIN film f ON f.id = pf.film_id
                 WHERE f.slug = 'ersatz-short-trench-dogs' AND pf.status = 'watched'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((rating, liked), (3.5, 0));

        assert_eq!(username_of(&conn, id).unwrap(), "test_user");
        remove_profile(&conn, id).unwrap();
        assert!(list_profiles(&conn).unwrap().is_empty());
        let links: i64 = conn.query_row("SELECT COUNT(*) FROM profile_film", [], |r| r.get(0)).unwrap();
        assert_eq!(links, 0);
    }

    fn details(director: &str) -> FilmDetails {
        FilmDetails {
            imdb_id: Some("tt0137523".into()),
            year: Some(1999),
            runtime: Some(139),
            avg_rating: Some(4.4),
            rating_count: Some(10),
            genres: vec!["Drama".into(), "Thriller".into()],
            directors: vec![director.into()],
            ..Default::default()
        }
    }

    fn count(conn: &Connection, sql: &str) -> i64 {
        conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn import_then_posters() {
        let mut conn = db::open_in_memory().unwrap();
        let info = parse_profile(PROFILE).unwrap();
        save_profile(&mut conn, &info, "test_user", &parse_film_list(FILMS_P1).items, &[]).unwrap();

        assert_eq!(import_counts(&conn).unwrap(), (72, 72));
        let pending = pending_import(&conn).unwrap();
        assert_eq!(pending.len(), 72);
        assert!(!pending[0].title.is_empty() && pending[0].year.is_some());
        assert_eq!(poster_counts(&conn).unwrap(), (0, 0)); // ainda sem imdb_id

        // etapa 1: TSV
        let (a, b, c) = (pending[0].id, pending[1].id, pending[2].id);
        save_film_details(&mut conn, a, &details("David Fincher")).unwrap();
        save_film_details(&mut conn, a, &details("David Fincher")).unwrap(); // idempotente
        let mut d2 = details("David Fincher"); // mesmo diretor em outro filme → mesma pessoa
        d2.imdb_id = Some("tt0000002".into());
        save_film_details(&mut conn, b, &d2).unwrap();
        mark_film_failed(&conn, c, "imdb_no_match").unwrap();

        assert_eq!(count(&conn, "SELECT COUNT(*) FROM person"), 1);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM film_director"), 2);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM film_genre"), 4);
        assert_eq!(import_counts(&conn).unwrap(), (69, 72));
        assert!(pending_import(&conn).unwrap().iter().all(|f| f.id != a && f.id != b && f.id != c));

        // etapa 2: pôsteres (só filmes com imdb_id)
        assert_eq!(poster_counts(&conn).unwrap(), (0, 2));
        let job = next_poster(&conn).unwrap().unwrap();
        assert_eq!(job.imdb_id, "tt0137523");
        save_poster(&conn, job.id, Some("https://example.com/p.jpg")).unwrap();
        assert_eq!(poster_counts(&conn).unwrap(), (1, 2));

        // reimportar o TSV NÃO apaga o pôster já baixado
        save_film_details(&mut conn, job.id, &details("David Fincher")).unwrap();
        let poster: String =
            conn.query_row("SELECT poster_url FROM film WHERE id = ?1", [job.id], |r| r.get(0)).unwrap();
        assert_eq!(poster, "https://example.com/p.jpg");

        // busca sob demanda: só devolve filmes com imdb_id e ainda sem tentativa
        assert!(poster_job(&conn, job.id).unwrap().is_none()); // já tem pôster
        let other = next_poster(&conn).unwrap().unwrap();
        assert_eq!(poster_job(&conn, other.id).unwrap().unwrap().imdb_id, other.imdb_id);
        let no_imdb = pending_import(&conn).unwrap()[0].id;
        assert!(poster_job(&conn, no_imdb).unwrap().is_none()); // sem imdb_id

        // sem pôster no IMDb: sai da fila mesmo assim
        let next = next_poster(&conn).unwrap().unwrap();
        assert_ne!(next.id, job.id);
        save_poster(&conn, next.id, None).unwrap();
        assert!(next_poster(&conn).unwrap().is_none());
        assert_eq!(poster_counts(&conn).unwrap(), (2, 2));
    }

    #[test]
    fn unmatched_retry_and_wipe() {
        let mut conn = db::open_in_memory().unwrap();
        let info = parse_profile(PROFILE).unwrap();
        save_profile(&mut conn, &info, "test_user", &parse_film_list(FILMS_P1).items, &parse_film_list(WATCHLIST).items).unwrap();
        set_setting(&conn, "k", "v").unwrap();

        let ids: Vec<i64> = pending_import(&conn).unwrap().iter().take(3).map(|f| f.id).collect();
        for id in &ids {
            mark_film_failed(&conn, *id, "imdb_no_match").unwrap();
        }
        assert_eq!(unmatched_count(&conn).unwrap(), 3);
        assert_eq!(reset_unmatched(&conn).unwrap(), 3);
        assert_eq!(unmatched_count(&conn).unwrap(), 0);
        assert_eq!(pending_import(&conn).unwrap().len() as i64, import_counts(&conn).unwrap().1);

        wipe_all(&mut conn).unwrap();
        for t in ["profile", "film", "profile_film", "genre", "person", "app_setting"] {
            assert_eq!(count(&conn, &format!("SELECT COUNT(*) FROM {t}")), 0, "{t}");
        }
        // o schema segue funcionando depois de apagar
        save_profile(&mut conn, &info, "test_user", &[], &[]).unwrap();
        assert_eq!(list_profiles(&conn).unwrap().len(), 1);
    }

    #[test]
    fn settings_roundtrip() {
        let conn = db::open_in_memory().unwrap();
        assert_eq!(get_setting(&conn, "k").unwrap(), None);
        set_setting(&conn, "k", "1").unwrap();
        set_setting(&conn, "k", "2").unwrap();
        assert_eq!(get_setting(&conn, "k").unwrap().as_deref(), Some("2"));
    }
}
