pub mod affinity;
pub mod group;
pub mod load;
pub mod recommend;
pub mod roulette;
pub mod stats;

#[cfg(test)]
pub mod testutil {
    use rusqlite::{params, Connection};

    pub fn profile(conn: &Connection, name: &str) -> i64 {
        conn.execute("INSERT INTO profile (username, display_name) VALUES (?1, ?1)", [name]).unwrap();
        conn.last_insert_rowid()
    }

    pub fn film(conn: &Connection, slug: &str, year: i32, genres: &[&str], directors: &[&str], avg: f64) -> i64 {
        conn.execute(
            "INSERT INTO film (slug, title, year, avg_rating, runtime, details_fetched_at)
             VALUES (?1, ?1, ?2, ?3, 100, datetime('now'))",
            params![slug, year, avg],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        for g in genres {
            conn.execute("INSERT OR IGNORE INTO genre (name) VALUES (?1)", [g]).unwrap();
            conn.execute(
                "INSERT INTO film_genre (film_id, genre_id) SELECT ?1, id FROM genre WHERE name = ?2",
                params![id, g],
            )
            .unwrap();
        }
        for d in directors {
            conn.execute("INSERT OR IGNORE INTO person (name, letterboxd_slug) VALUES (?1, ?1)", [d]).unwrap();
            conn.execute(
                "INSERT INTO film_director (film_id, person_id) SELECT ?1, id FROM person WHERE letterboxd_slug = ?2",
                params![id, d],
            )
            .unwrap();
        }
        id
    }

    pub fn watched(conn: &Connection, pid: i64, fid: i64, rating: Option<f64>) {
        conn.execute(
            "INSERT INTO profile_film (profile_id, film_id, status, rating) VALUES (?1, ?2, 'watched', ?3)",
            params![pid, fid, rating],
        )
        .unwrap();
    }

    pub fn watchlist(conn: &Connection, pid: i64, fid: i64) {
        conn.execute(
            "INSERT INTO profile_film (profile_id, film_id, status) VALUES (?1, ?2, 'watchlist')",
            params![pid, fid],
        )
        .unwrap();
    }
}
