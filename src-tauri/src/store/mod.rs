//! Persistência no SQLite, separada por assunto. Os submódulos são reexportados aqui,
//! então quem usa escreve só `store::list_profiles`, `store::save_poster` etc.

mod films;
mod posters;
mod profiles;
mod settings;

pub use films::*;
pub use posters::*;
pub use profiles::*;
pub use settings::*;

use rusqlite::Connection;

/// Filtro SQL "o filme `f` pertence a algum perfil" (filmes órfãos ficam no cache, mas fora das filas).
const IN_ANY_PROFILE: &str = "EXISTS (SELECT 1 FROM profile_film pf WHERE pf.film_id = f.id)";

/// Apaga TUDO que o app guardou (perfis, filmes, pôsteres, configurações). O schema continua.
pub fn wipe_all(conn: &mut Connection) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    for table in [
        "profile_film", "film_genre", "film_director", "film_actor", "film_country", "film_language",
        "film", "genre", "person", "profile", "app_setting",
    ] {
        tx.execute(&format!("DELETE FROM {table}"), [])?;
    }
    tx.commit()?;
    conn.execute_batch("VACUUM")?; // devolve o espaço em disco
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::imdb::FilmDetails;
    use crate::scraper::parse::{parse_film_list, parse_profile};

    const FILMS_P1: &str = include_str!("../../../tests/fixtures/films_p1.html");
    const FILMS_P2: &str = include_str!("../../../tests/fixtures/films_p2.html");
    const WATCHLIST: &str = include_str!("../../../tests/fixtures/watchlist.html");
    const PROFILE: &str = include_str!("../../../tests/fixtures/profile.html");

    #[test]
    fn save_list_resync_remove() {
        let mut conn = db::open_in_memory().unwrap();
        let info = parse_profile(PROFILE).unwrap();
        let mut watched = parse_film_list(FILMS_P1).items;
        watched.extend(parse_film_list(FILMS_P2).items);
        let watchlist = parse_film_list(WATCHLIST).items;

        let id = save_profile(&mut conn, &info, "test_user", &watched, &watchlist, None).unwrap();
        let s = get_profile(&conn, id).unwrap();
        assert_eq!(s.watched_count, 144);
        assert_eq!(s.watchlist_count, 100);
        assert!(s.last_synced_at.is_some());

        // sync de novo não duplica nada
        let id2 = save_profile(&mut conn, &info, "test_user", &watched, &watchlist, None).unwrap();
        assert_eq!(id, id2);
        assert_eq!(list_profiles(&conn).unwrap().len(), 1);
        assert_eq!(get_profile(&conn, id).unwrap().watched_count, 144);

        // filme removido da watchlist some no resync
        save_profile(&mut conn, &info, "test_user", &watched, &watchlist[..10], None).unwrap();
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

    #[test]
    fn profile_health_is_tracked() {
        let mut conn = db::open_in_memory().unwrap();
        let info = parse_profile(PROFILE).unwrap();
        let id = save_profile(&mut conn, &info, "test_user", &parse_film_list(FILMS_P1).items, &[], Some("act-1")).unwrap();
        let s = get_profile(&conn, id).unwrap();
        assert_eq!((s.synced_films_count, s.remote_films_count), (Some(201), Some(201))); // contador do site no sync
        assert_eq!((s.remote_watchlist_count, s.synced_activity.as_deref(), s.remote_activity.as_deref()), (Some(0), Some("act-1"), Some("act-1")));
        assert!(s.last_error.is_none() && s.checked_at.is_some() && s.last_attempt_at.is_some());
        assert_eq!(profile_id_of(&conn, "test_user").unwrap(), Some(id));
        assert_eq!(profile_id_of(&conn, "ninguem").unwrap(), None);

        // falha registrada com o erro em JSON
        record_profile_error(&conn, id, r#"{"code":"blocked","site":"Letterboxd","reason":"forbidden"}"#).unwrap();
        let s = get_profile(&conn, id).unwrap();
        assert_eq!(s.last_error.unwrap()["code"], "blocked");

        // verificação bem-sucedida limpa o erro e atualiza o contador
        let check = ProfileCheck { films: Some(230), watchlist: Some(3), activity: Some("act-2".into()) };
        record_profile_check(&conn, id, &check).unwrap();
        let s = get_profile(&conn, id).unwrap();
        assert!(s.last_error.is_none());
        assert_eq!((s.synced_films_count, s.remote_films_count), (Some(201), Some(230))); // 29 filmes novos
        assert_eq!((s.remote_watchlist_count, s.remote_activity.as_deref()), (Some(3), Some("act-2")));
        assert_eq!(s.synced_activity.as_deref(), Some("act-1"));
        // o que não deu para ler mantém o valor anterior
        record_profile_check(&conn, id, &ProfileCheck { films: Some(231), ..Default::default() }).unwrap();
        let s = get_profile(&conn, id).unwrap();
        assert_eq!((s.remote_films_count, s.remote_watchlist_count), (Some(231), Some(3)));

        // e um novo sync também limpa
        record_profile_error(&conn, id, r#"{"code":"cancelled"}"#).unwrap();
        save_profile(&mut conn, &info, "test_user", &[], &[], None).unwrap();
        assert!(get_profile(&conn, id).unwrap().last_error.is_none());
    }

    #[test]
    fn incremental_base_and_full_sync_age() {
        let mut conn = db::open_in_memory().unwrap();
        let info = parse_profile(PROFILE).unwrap();
        let watched = parse_film_list(FILMS_P1).items;
        save_profile(&mut conn, &info, "test_user", &watched, &parse_film_list(WATCHLIST).items, None).unwrap();
        // mesma ordem e mesmos dados do download, sem a watchlist
        assert_eq!(watched_items(&conn, "test_user").unwrap(), watched);
        assert!(watched_items(&conn, "outro").unwrap().is_empty());
        assert_eq!(watchlist_items(&conn, "test_user").unwrap(), parse_film_list(WATCHLIST).items);

        assert!(needs_full_sync(&conn, "test_user").unwrap()); // nunca leu tudo
        touch_setting(&conn, &keys::full_sync("test_user")).unwrap();
        assert!(!needs_full_sync(&conn, "test_user").unwrap());
        set_setting(&conn, &keys::full_sync("test_user"), "2000-01-01 00:00:00").unwrap();
        assert!(needs_full_sync(&conn, "test_user").unwrap());
    }

    #[test]
    fn touch_setting_stores_now() {
        let conn = db::open_in_memory().unwrap();
        touch_setting(&conn, keys::LAST_IMPORT_AT).unwrap();
        let v = get_setting(&conn, keys::LAST_IMPORT_AT).unwrap().unwrap();
        assert_eq!(v.len(), 19); // "AAAA-MM-DD HH:MM:SS"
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
        }
    }

    fn count(conn: &Connection, sql: &str) -> i64 {
        conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn import_then_posters() {
        let mut conn = db::open_in_memory().unwrap();
        let info = parse_profile(PROFILE).unwrap();
        save_profile(&mut conn, &info, "test_user", &parse_film_list(FILMS_P1).items, &[], None).unwrap();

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
        mark_film_failed(&conn, c, NO_MATCH).unwrap();

        assert_eq!(count(&conn, "SELECT COUNT(*) FROM person"), 1);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM film_director"), 2);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM film_genre"), 4);
        assert_eq!(import_counts(&conn).unwrap(), (69, 72));
        assert!(pending_import(&conn).unwrap().iter().all(|f| f.id != a && f.id != b && f.id != c));

        // sem detalhes: os pendentes e o sem correspondência, com o motivo
        let missing = missing_films(&conn, None).unwrap();
        assert_eq!(missing.len(), 70);
        assert_eq!(missing.iter().find(|m| m.id == c).unwrap().reason, MissingReason::NoMatch);
        assert!(missing.iter().all(|m| m.id != a && m.id != b && m.watched));
        let pid: i64 = conn.query_row("SELECT id FROM profile", [], |r| r.get(0)).unwrap();
        assert_eq!(missing_films(&conn, Some(pid)).unwrap().len(), 70);
        assert!(missing_films(&conn, Some(pid + 1)).unwrap().is_empty());

        // elenco: só filmes com imdb_id; ator repetido vira a mesma pessoa (e a mesma do diretor, se homônimo)
        assert_eq!(pending_cast(&conn).unwrap().len(), 2);
        save_cast(&mut conn, a, &["Brad Pitt".into(), "Edward Norton".into()]).unwrap();
        save_cast(&mut conn, b, &["Brad Pitt".into()]).unwrap();
        save_cast(&mut conn, b, &["Brad Pitt".into()]).unwrap(); // idempotente
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM film_actor"), 3);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM person"), 3);
        assert_eq!(cast_pending_count(&conn).unwrap(), 0);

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
        save_profile(&mut conn, &info, "test_user", &parse_film_list(FILMS_P1).items, &parse_film_list(WATCHLIST).items, None).unwrap();
        set_setting(&conn, "k", "v").unwrap();

        let ids: Vec<i64> = pending_import(&conn).unwrap().iter().take(3).map(|f| f.id).collect();
        for id in &ids {
            mark_film_failed(&conn, *id, NO_MATCH).unwrap();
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
        save_profile(&mut conn, &info, "test_user", &[], &[], None).unwrap();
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
