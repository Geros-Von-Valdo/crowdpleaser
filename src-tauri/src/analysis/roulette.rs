//! Roleta: consulta rápida de um filme ("alguém do grupo já viu?"). As sugestões para quem saiu
//! na roleta vêm do recomendador (`recommend.rs`, com `focus`).

use super::load::FilmBrief;
use crate::imdb::normalize;
use rusqlite::{params, Connection};
use serde::Serialize;

/// Situação de uma pessoa com um filme.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PersonFilm {
    pub id: i64,
    pub watched: bool,
    pub rating: Option<f64>,
    pub liked: bool,
    pub watchlist: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilmLookup {
    #[serde(flatten)]
    pub film: FilmBrief,
    pub has_details: bool,
    /// uma linha por id pedido, na mesma ordem (mesmo quem não tem o filme)
    pub people: Vec<PersonFilm>,
}

/// "duna 2021" → ("duna", Some(2021)); só um ano plausível no fim vira filtro.
fn split_year(q: &str) -> (&str, Option<i32>) {
    let q = q.trim();
    if let Some((rest, last)) = q.rsplit_once(char::is_whitespace) {
        if last.len() == 4 {
            if let Ok(y) = last.parse::<i32>() {
                if (1870..=2100).contains(&y) && !rest.trim().is_empty() {
                    return (rest.trim(), Some(y));
                }
            }
        }
    }
    (q, None)
}

/// Busca um filme pelo título entre os filmes que algum perfil já baixou (sem acento, sem
/// diferenciar maiúsculas; um ano no fim filtra). Exato > começa com > contém; empate: mais
/// gente com o filme, depois o mais recente.
pub fn lookup(conn: &Connection, query: &str, ids: &[i64], limit: usize) -> rusqlite::Result<Vec<FilmLookup>> {
    let (text, year) = split_year(query);
    let key = normalize(text);
    if key.is_empty() {
        return Ok(vec![]);
    }
    let mut st = conn.prepare(
        "SELECT f.id, f.title, f.year, (SELECT count(*) FROM profile_film pf WHERE pf.film_id = f.id) AS n
         FROM film f WHERE n > 0",
    )?;
    let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<i32>>(2)?, r.get::<_, i64>(3)?)))?;
    let mut hits: Vec<(u8, i64, i32, i64)> = vec![];
    for row in rows {
        let (id, title, y, n) = row?;
        if year.is_some() && y != year {
            continue;
        }
        let t = normalize(&title);
        let rank = if t == key {
            0
        } else if t.starts_with(&key) {
            1
        } else if t.contains(&key) {
            2
        } else {
            continue;
        };
        hits.push((rank, -n, -y.unwrap_or(0), id));
    }
    hits.sort();
    hits.truncate(limit);

    let mut brief = conn.prepare(
        "SELECT id, slug, imdb_id, title, year, poster_url, avg_rating,
                (details_fetched_at IS NOT NULL AND details_error IS NULL)
         FROM film WHERE id = ?1",
    )?;
    let mut links = conn.prepare("SELECT profile_id, status, rating, liked FROM profile_film WHERE film_id = ?1")?;
    let mut out = vec![];
    for (_, _, _, id) in hits {
        let (film, has_details) = brief.query_row([id], |r| {
            Ok((
                FilmBrief {
                    id: r.get(0)?,
                    slug: r.get(1)?,
                    imdb_id: r.get(2)?,
                    title: r.get(3)?,
                    year: r.get(4)?,
                    poster_url: r.get(5)?,
                    avg_rating: r.get(6)?,
                },
                r.get::<_, i64>(7)? != 0,
            ))
        })?;
        let mut people: Vec<PersonFilm> =
            ids.iter().map(|&id| PersonFilm { id, watched: false, rating: None, liked: false, watchlist: false }).collect();
        let rows = links.query_map(params![id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<f64>>(2)?, r.get::<_, i64>(3)? != 0))
        })?;
        for row in rows {
            let (pid, status, rating, liked) = row?;
            if let Some(p) = people.iter_mut().find(|p| p.id == pid) {
                if status == "watched" {
                    p.watched = true;
                    p.rating = rating;
                    p.liked = liked;
                } else {
                    p.watchlist = true;
                }
            }
        }
        out.push(FilmLookup { film, has_details, people });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::testutil::*;
    use crate::db;

    #[test]
    fn lookup_ranks_and_reports_each_person() {
        let conn = db::open_in_memory().unwrap();
        let (ana, bia) = (profile(&conn, "ana"), profile(&conn, "bia"));
        let exact = film(&conn, "Amélie", 2001, &[], &[], 4.0);
        let longer = film(&conn, "Amelie Returns", 2010, &[], &[], 3.0);
        let other = film(&conn, "Duna", 2021, &[], &[], 3.0);
        let orphan = film(&conn, "Amelie Orphan", 2005, &[], &[], 3.0); // sem nenhum perfil
        watched(&conn, ana, exact, Some(4.5));
        watchlist(&conn, bia, exact);
        watchlist(&conn, ana, longer);
        watched(&conn, bia, other, None);

        let r = lookup(&conn, "  AMELIE ", &[ana, bia], 10).unwrap();
        let got: Vec<i64> = r.iter().map(|f| f.film.id).collect();
        assert_eq!(got, vec![exact, longer]);
        assert!(!got.contains(&orphan));
        assert_eq!(r[0].people[0], PersonFilm { id: ana, watched: true, rating: Some(4.5), liked: false, watchlist: false });
        assert_eq!(r[0].people[1], PersonFilm { id: bia, watched: false, rating: None, liked: false, watchlist: true });

        // ano no fim filtra
        assert_eq!(lookup(&conn, "amelie 2010", &[ana], 10).unwrap()[0].film.id, longer);
        assert!(lookup(&conn, "duna 1984", &[ana], 10).unwrap().is_empty());
        assert!(lookup(&conn, "  ", &[ana], 10).unwrap().is_empty());
    }

    #[test]
    fn split_year_only_when_plausible() {
        assert_eq!(split_year("duna 2021"), ("duna", Some(2021)));
        assert_eq!(split_year("2001"), ("2001", None));
        assert_eq!(split_year("blade runner 2049"), ("blade runner", Some(2049)));
        assert_eq!(split_year("apollo 13"), ("apollo 13", None));
    }
}
