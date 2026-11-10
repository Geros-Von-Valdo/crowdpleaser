//! Estatísticas de um único perfil.

use super::load::{load, Status};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub totals: Totals,
    pub genres: Vec<CountStat>,
    pub directors: Vec<CountStat>,
    pub decades: Vec<CountStat>,
    pub ratings: Vec<RatingBucket>,
    pub countries: Vec<CountStat>,
    pub languages: Vec<CountStat>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub watched: usize,
    pub watchlist: usize,
    pub liked: usize,
    pub rated: usize,
    pub avg_rating: Option<f64>,
    pub total_runtime_minutes: i64,
    /// filmes (assistidos + watchlist) cujos detalhes ainda não foram baixados
    pub pending_details: usize,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CountStat {
    pub name: String,
    pub count: usize,
    pub avg_rating: Option<f64>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RatingBucket {
    pub stars: f64,
    pub count: usize,
}

#[derive(Default)]
struct Acc {
    count: usize,
    rating_sum: f64,
    rated: usize,
}

impl Acc {
    fn add(&mut self, rating: Option<f64>) {
        self.count += 1;
        if let Some(r) = rating {
            self.rating_sum += r;
            self.rated += 1;
        }
    }
    fn avg(&self) -> Option<f64> {
        (self.rated > 0).then(|| self.rating_sum / self.rated as f64)
    }
}

fn top(map: HashMap<String, Acc>, n: usize) -> Vec<CountStat> {
    let mut v: Vec<CountStat> = map
        .into_iter()
        .map(|(name, a)| CountStat { avg_rating: a.avg(), count: a.count, name })
        .collect();
    v.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    v.truncate(n);
    v
}

pub fn compute(conn: &Connection, profile_id: i64) -> rusqlite::Result<Stats> {
    let ds = load(conn, &[profile_id])?;

    let (mut watched, mut watchlist, mut liked, mut rated) = (0, 0, 0, 0);
    let (mut rating_sum, mut runtime, mut pending) = (0.0, 0_i64, 0);
    let mut genres: HashMap<String, Acc> = HashMap::new();
    let mut directors: HashMap<String, Acc> = HashMap::new();
    let mut countries: HashMap<String, Acc> = HashMap::new();
    let mut languages: HashMap<String, Acc> = HashMap::new();
    let mut decades: HashMap<i32, Acc> = HashMap::new();
    let mut buckets = [0usize; 10];

    for l in &ds.links {
        let Some(f) = ds.films.get(&l.film_id) else { continue };
        if !f.has_details {
            pending += 1;
        }
        match l.status {
            Status::Watchlist => watchlist += 1,
            Status::Watched => {
                watched += 1;
                liked += l.liked as usize;
                runtime += f.runtime.unwrap_or(0) as i64;
                if let Some(r) = l.rating {
                    rated += 1;
                    rating_sum += r;
                    let idx = ((r * 2.0).round() as usize).clamp(1, 10) - 1;
                    buckets[idx] += 1;
                }
                for g in &f.genres {
                    genres.entry(g.clone()).or_default().add(l.rating);
                }
                for d in &f.directors {
                    directors.entry(d.clone()).or_default().add(l.rating);
                }
                for c in &f.countries {
                    countries.entry(c.clone()).or_default().add(l.rating);
                }
                for c in &f.languages {
                    languages.entry(c.clone()).or_default().add(l.rating);
                }
                if let Some(y) = f.year {
                    decades.entry(y / 10 * 10).or_default().add(l.rating);
                }
            }
        }
    }

    let mut decade_list: Vec<(i32, Acc)> = decades.into_iter().collect();
    decade_list.sort_by_key(|(d, _)| *d);

    Ok(Stats {
        totals: Totals {
            watched,
            watchlist,
            liked,
            rated,
            avg_rating: (rated > 0).then(|| rating_sum / rated as f64),
            total_runtime_minutes: runtime,
            pending_details: pending,
        },
        genres: top(genres, 12),
        // diretores com 1 filme só poluem o ranking; mostra os de 2+ se houver, senão os top mesmo
        directors: {
            let all = top(directors, usize::MAX);
            let repeated: Vec<CountStat> = all.iter().filter(|d| d.count >= 2).map(|d| CountStat {
                name: d.name.clone(),
                count: d.count,
                avg_rating: d.avg_rating,
            }).collect();
            let mut v = if repeated.is_empty() { all } else { repeated };
            v.truncate(10);
            v
        },
        decades: decade_list
            .into_iter()
            .map(|(d, a)| CountStat { name: format!("{d}s"), avg_rating: a.avg(), count: a.count })
            .collect(),
        ratings: buckets
            .iter()
            .enumerate()
            .map(|(i, c)| RatingBucket { stars: (i + 1) as f64 / 2.0, count: *c })
            .collect(),
        countries: top(countries, 8),
        languages: top(languages, 8),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::testutil::*;
    use crate::db;

    #[test]
    fn profile_stats() {
        let conn = db::open_in_memory().unwrap();
        let ana = profile(&conn, "ana");
        let a = film(&conn, "a", 1994, &["Drama", "Crime"], &["Nolan"], 4.0);
        let b = film(&conn, "b", 1999, &["Drama"], &["Nolan"], 4.2);
        let c = film(&conn, "c", 2010, &["Comedy"], &["Other"], 3.0);
        let w = film(&conn, "w", 2020, &["Drama"], &["Other"], 3.5);
        watched(&conn, ana, a, Some(5.0));
        watched(&conn, ana, b, Some(4.0));
        watched(&conn, ana, c, None);
        watchlist(&conn, ana, w);
        conn.execute("UPDATE profile_film SET liked = 1 WHERE film_id = ?1", [a]).unwrap();

        let s = compute(&conn, ana).unwrap();
        assert_eq!((s.totals.watched, s.totals.watchlist, s.totals.liked, s.totals.rated), (3, 1, 1, 2));
        assert_eq!(s.totals.avg_rating, Some(4.5));
        assert_eq!(s.totals.total_runtime_minutes, 300);
        assert_eq!(s.totals.pending_details, 0);

        assert_eq!(s.genres[0], CountStat { name: "Drama".into(), count: 2, avg_rating: Some(4.5) });
        assert_eq!(s.directors.len(), 1); // só Nolan tem 2+
        assert_eq!(s.directors[0].name, "Nolan");
        assert_eq!(
            s.decades.iter().map(|d| (d.name.as_str(), d.count)).collect::<Vec<_>>(),
            vec![("1990s", 2), ("2010s", 1)]
        );
        assert_eq!(s.ratings.len(), 10);
        assert_eq!(s.ratings[9], RatingBucket { stars: 5.0, count: 1 });
        assert_eq!(s.ratings[7], RatingBucket { stars: 4.0, count: 1 });
    }
}
