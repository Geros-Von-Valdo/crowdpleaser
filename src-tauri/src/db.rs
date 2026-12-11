use rusqlite::{Connection, OpenFlags};
use std::{path::Path, time::Duration};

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
    // v5 — saúde de cada perfil: último erro (sincronização ou verificação) e o contador de filmes
    // do site no último download e na última verificação (a diferença = filmes novos a baixar)
    r#"
    ALTER TABLE profile ADD COLUMN last_error TEXT;
    ALTER TABLE profile ADD COLUMN last_attempt_at TEXT;
    ALTER TABLE profile ADD COLUMN synced_films_count INTEGER;
    ALTER TABLE profile ADD COLUMN remote_films_count INTEGER;
    ALTER TABLE profile ADD COLUMN checked_at TEXT;
    "#,
    // v6 — elenco principal de cada filme (title.principals do IMDb), na ordem dos créditos.
    // `cast_fetched_at` marca os filmes já procurados (mesmo sem nenhum ator encontrado).
    r#"
    CREATE TABLE film_actor (
        film_id    INTEGER NOT NULL REFERENCES film(id)   ON DELETE CASCADE,
        person_id  INTEGER NOT NULL REFERENCES person(id) ON DELETE CASCADE,
        ord        INTEGER NOT NULL,
        PRIMARY KEY (film_id, person_id)
    );
    CREATE INDEX idx_film_actor_person ON film_actor(person_id);
    ALTER TABLE film ADD COLUMN cast_fetched_at TEXT;
    "#,
    // v7 — verificação por contagem: watchlist do site e marca da última atividade (RSS do diário),
    // no último download e na última verificação. Iguais = nada mudou; diferentes = atualizar.
    r#"
    ALTER TABLE profile ADD COLUMN remote_watchlist_count INTEGER;
    ALTER TABLE profile ADD COLUMN synced_activity TEXT;
    ALTER TABLE profile ADD COLUMN remote_activity TEXT;
    "#,
    // v8 — índice em person(name) (acelera gravação de diretores/elenco do IMDb) e lista de filmes
    // ignorados (ex.: curtas que não existem no IMDb e não devem poluir filas nem sugestões).
    r#"
    CREATE INDEX IF NOT EXISTS idx_person_name ON person(name);
    ALTER TABLE film ADD COLUMN ignored INTEGER NOT NULL DEFAULT 0;
    "#,
];

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let mut conn = Connection::open(path)?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    migrate(&mut conn)?;
    Ok(conn)
}

/// Segunda conexão, só de leitura, para as análises: no modo WAL ela lê em paralelo com as
/// gravações (sincronização, importação) sem disputar o lock da conexão principal.
/// Abra depois de [`open`], que cria o arquivo e aplica as migrações.
pub fn open_reader(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    conn.busy_timeout(Duration::from_secs(5))?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reader_sees_writes_and_cannot_write() {
        let dir = std::env::temp_dir().join(format!("lb-db-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.db");

        let writer = open(&path).unwrap();
        let reader = open_reader(&path).unwrap();
        writer.execute("INSERT INTO app_setting (key, value) VALUES ('k', 'v')", []).unwrap();
        let v: String = reader.query_row("SELECT value FROM app_setting WHERE key = 'k'", [], |r| r.get(0)).unwrap();
        assert_eq!(v, "v");
        assert!(reader.execute("DELETE FROM app_setting", []).is_err());

        drop((writer, reader));
        let _ = std::fs::remove_dir_all(dir);
    }
}
