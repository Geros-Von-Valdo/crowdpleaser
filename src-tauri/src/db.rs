use rusqlite::Connection;
use std::path::Path;

/// Cada item é uma migração; o índice + 1 é a versão (`PRAGMA user_version`).
/// Para mudar o schema depois, adicione uma nova migração no fim — nunca edite as antigas.
const MIGRATIONS: &[&str] = &[
    // v1 — schema inicial
    r#"
    CREATE TABLE profile (
        id              INTEGER PRIMARY KEY,
        username        TEXT NOT NULL UNIQUE,
        display_name    TEXT,
        avatar_url      TEXT,
        last_synced_at  TEXT
    );

    CREATE TABLE film (
        id                  INTEGER PRIMARY KEY,
        slug                TEXT NOT NULL UNIQUE,
        title               TEXT NOT NULL,
        year                INTEGER,
        poster_url          TEXT,
        runtime             INTEGER,
        avg_rating          REAL,
        tmdb_id             INTEGER,
        details_fetched_at  TEXT
    );

    CREATE TABLE genre (
        id    INTEGER PRIMARY KEY,
        name  TEXT NOT NULL UNIQUE
    );

    CREATE TABLE film_genre (
        film_id   INTEGER NOT NULL REFERENCES film(id)  ON DELETE CASCADE,
        genre_id  INTEGER NOT NULL REFERENCES genre(id) ON DELETE CASCADE,
        PRIMARY KEY (film_id, genre_id)
    );

    CREATE TABLE person (
        id                 INTEGER PRIMARY KEY,
        name               TEXT NOT NULL,
        letterboxd_slug    TEXT UNIQUE
    );

    CREATE TABLE film_director (
        film_id    INTEGER NOT NULL REFERENCES film(id)   ON DELETE CASCADE,
        person_id  INTEGER NOT NULL REFERENCES person(id) ON DELETE CASCADE,
        PRIMARY KEY (film_id, person_id)
    );

    CREATE TABLE profile_film (
        profile_id    INTEGER NOT NULL REFERENCES profile(id) ON DELETE CASCADE,
        film_id       INTEGER NOT NULL REFERENCES film(id)    ON DELETE CASCADE,
        status        TEXT NOT NULL CHECK (status IN ('watched', 'watchlist')),
        rating        REAL,
        liked         INTEGER NOT NULL DEFAULT 0,
        watched_date  TEXT,
        PRIMARY KEY (profile_id, film_id, status)
    );

    CREATE INDEX idx_profile_film_film   ON profile_film(film_id, status);
    CREATE INDEX idx_film_genre_genre    ON film_genre(genre_id);
    CREATE INDEX idx_film_director_person ON film_director(person_id);

    CREATE TABLE app_setting (
        key    TEXT PRIMARY KEY,
        value  TEXT NOT NULL
    );
    "#,
    // v2 — detalhes extras do filme (países, idiomas, nº de avaliações, erro de busca)
    r#"
    ALTER TABLE film ADD COLUMN rating_count INTEGER;
    ALTER TABLE film ADD COLUMN details_error TEXT;

    CREATE TABLE film_country (
        film_id  INTEGER NOT NULL REFERENCES film(id) ON DELETE CASCADE,
        name     TEXT NOT NULL,
        PRIMARY KEY (film_id, name)
    );

    CREATE TABLE film_language (
        film_id  INTEGER NOT NULL REFERENCES film(id) ON DELETE CASCADE,
        code     TEXT NOT NULL,
        PRIMARY KEY (film_id, code)
    );
    "#,
    // v3 — detalhes passam a vir do IMDb (via OMDb): guardamos o ID do IMDb
    r#"
    ALTER TABLE film ADD COLUMN imdb_id TEXT;
    "#,
    // v4 — pôster/países/idiomas vêm da OMDb numa etapa separada (por ID do IMDb)
    r#"
    ALTER TABLE film ADD COLUMN poster_fetched_at TEXT;
    CREATE INDEX idx_film_imdb ON film(imdb_id);
    "#,
];

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let mut conn = Connection::open(path)?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    migrate(&mut conn)?;
    Ok(conn)
}

#[cfg(test)]
pub fn open_in_memory() -> rusqlite::Result<Connection> {
    let mut conn = Connection::open_in_memory()?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrate(&mut conn)?;
    Ok(conn)
}

fn migrate(conn: &mut Connection) -> rusqlite::Result<()> {
    let current: usize = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}
