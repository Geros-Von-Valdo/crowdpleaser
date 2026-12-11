//! Carrega, em memória, tudo que as análises precisam para um conjunto de perfis.

use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Watched,
    Watchlist,
}

#[derive(Debug, Clone)]
pub struct FilmInfo {
    pub id: i64,
    pub slug: String,
    pub imdb_id: Option<String>,
    pub title: String,
    pub year: Option<i32>,
    pub poster_url: Option<String>,
    pub avg_rating: Option<f64>,
    pub runtime: Option<i32>,
    /// nº de votos no IMDb (popularidade)
    pub rating_count: Option<i64>,
    pub genres: Vec<String>,
    pub directors: Vec<String>,
    /// elenco principal, na ordem dos créditos
    pub actors: Vec<String>,
    /// false = ainda não buscamos gêneros/diretores deste filme
    pub has_details: bool,
    /// o elenco já foi procurado (pode ter vindo vazio)
    pub has_cast: bool,
    /// marcado pelo usuário na lista de ignorados
    pub ignored: bool,
}

/// O mínimo de um filme que as telas precisam para listar, linkar e mostrar o pôster.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilmBrief {
    pub id: i64,
    pub slug: String,
    pub imdb_id: Option<String>,
    pub title: String,
    pub year: Option<i32>,
    pub poster_url: Option<String>,
    pub avg_rating: Option<f64>,
}

impl From<&FilmInfo> for FilmBrief {
    fn from(f: &FilmInfo) -> Self {
        FilmBrief {
            id: f.id,
            slug: f.slug.clone(),
            imdb_id: f.imdb_id.clone(),
            title: f.title.clone(),
            year: f.year,
            poster_url: f.poster_url.clone(),
            avg_rating: f.avg_rating,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfileRef {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct Link {
    pub profile_id: i64,
    pub film_id: i64,
    pub status: Status,
    pub rating: Option<f64>,
    pub liked: bool,
}

pub struct Dataset {
    /// Na mesma ordem dos ids pedidos.
    pub profiles: Vec<ProfileRef>,
    pub films: HashMap<i64, FilmInfo>,
    pub links: Vec<Link>,
}

impl Dataset {
    /// Posição do perfil em `profiles` (o "índice do membro" usado nas análises).
    pub fn member_index(&self, profile_id: i64) -> Option<usize> {
        self.profiles.iter().position(|p| p.id == profile_id)
    }

    pub fn links_of(&self, profile_id: i64, status: Status) -> Vec<&Link> {
        self.links.iter().filter(|l| l.profile_id == profile_id && l.status == status).collect()
    }
}

fn id_list(ids: &[i64]) -> String {
    // só inteiros: interpolar na query é seguro
    ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",")
}

fn load_names(
    conn: &Connection,
    sql: &str,
    films: &mut HashMap<i64, FilmInfo>,
    push: fn(&mut FilmInfo, String),
) -> rusqlite::Result<()> {
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
    for row in rows {
        let (film_id, name) = row?;
        if let Some(f) = films.get_mut(&film_id) {
            push(f, name);
        }
    }
    Ok(())
}

pub fn load(conn: &Connection, ids: &[i64]) -> rusqlite::Result<Dataset> {
    if ids.is_empty() {
        return Ok(Dataset { profiles: vec![], films: HashMap::new(), links: vec![] });
    }
    let list = id_list(ids);
    let in_group = format!("SELECT film_id FROM profile_film WHERE profile_id IN ({list})");

    let mut profiles: Vec<ProfileRef> = {
        let mut st = conn.prepare(&format!(
            "SELECT id, coalesce(display_name, username) FROM profile WHERE id IN ({list})"
        ))?;
        let rows = st.query_map([], |r| Ok(ProfileRef { id: r.get(0)?, name: r.get(1)? }))?;
        rows.collect::<Result<_, _>>()?
    };
    profiles.sort_by_key(|p| ids.iter().position(|i| *i == p.id).unwrap_or(usize::MAX));

    let links: Vec<Link> = {
        let mut st = conn.prepare(&format!(
            "SELECT profile_id, film_id, status, rating, liked FROM profile_film WHERE profile_id IN ({list})"
        ))?;
        let rows = st.query_map([], |r| {
            let status: String = r.get(2)?;
            Ok(Link {
                profile_id: r.get(0)?,
                film_id: r.get(1)?,
                status: if status == "watched" { Status::Watched } else { Status::Watchlist },
                rating: r.get(3)?,
                liked: r.get::<_, i64>(4)? != 0,
            })
        })?;
        rows.collect::<Result<_, _>>()?
    };

    let mut films: HashMap<i64, FilmInfo> = HashMap::new();
    {
        let mut st = conn.prepare(&format!(
            "SELECT id, slug, title, year, poster_url, avg_rating, runtime,
                    (details_fetched_at IS NOT NULL AND details_error IS NULL), imdb_id,
                    cast_fetched_at IS NOT NULL, rating_count, ignored
             FROM film WHERE id IN ({in_group})"
        ))?;
        let rows = st.query_map([], |r| {
            Ok(FilmInfo {
                id: r.get(0)?,
                slug: r.get(1)?,
                title: r.get(2)?,
                year: r.get(3)?,
                poster_url: r.get(4)?,
                avg_rating: r.get(5)?,
                runtime: r.get(6)?,
                genres: vec![],
                directors: vec![],
                actors: vec![],
                has_details: r.get::<_, i64>(7)? != 0,
                imdb_id: r.get(8)?,
                has_cast: r.get::<_, i64>(9)? != 0,
                rating_count: r.get(10)?,
                ignored: r.get::<_, i64>(11)? != 0,
            })
        })?;
        for f in rows {
            let f = f?;
            films.insert(f.id, f);
        }
    }

    load_names(
        conn,
        &format!(
            "SELECT fg.film_id, g.name FROM film_genre fg JOIN genre g ON g.id = fg.genre_id
             WHERE fg.film_id IN ({in_group}) ORDER BY g.name"
        ),
        &mut films,
        |f, n| f.genres.push(n),
    )?;
    load_names(
        conn,
        &format!(
            "SELECT fd.film_id, p.name FROM film_director fd JOIN person p ON p.id = fd.person_id
             WHERE fd.film_id IN ({in_group}) ORDER BY p.name"
        ),
        &mut films,
        |f, n| f.directors.push(n),
    )?;
    load_names(
        conn,
        &format!(
            "SELECT fa.film_id, p.name FROM film_actor fa JOIN person p ON p.id = fa.person_id
             WHERE fa.film_id IN ({in_group}) ORDER BY fa.film_id, fa.ord"
        ),
        &mut films,
        |f, n| f.actors.push(n),
    )?;

    Ok(Dataset { profiles, films, links })
}
