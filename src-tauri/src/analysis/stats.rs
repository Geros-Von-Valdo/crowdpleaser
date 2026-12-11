//! Estatísticas de um único perfil.

use super::load::{load, FilmBrief, FilmInfo, Status};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub totals: Totals,
    pub genres: Vec<CountStat>,
    pub directors: Vec<CountStat>,
    pub actors: Vec<CountStat>,
    pub decades: Vec<CountStat>,
    /// faixas de duração (minutos), da mais curta para a mais longa; só faixas com filmes
    pub runtimes: Vec<CountStat>,
    pub ratings: Vec<RatingBucket>,
    pub taste: Taste,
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
    /// assistidos com detalhes (gêneros etc.): base do % dos gêneros
    pub detailed: usize,
    /// assistidos com detalhes cujo elenco ainda não foi procurado
    pub without_cast: usize,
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

/// "Você × público": sua nota comparada à nota média do público (IMDb, mesma escala 0–5).
#[derive(Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Taste {
    /// assistidos com nota sua e nota do público
    pub compared: usize,
    /// média de (sua nota − nota do público); positiva = você dá notas mais altas
    pub avg_diff: Option<f64>,
    /// diferença média por gênero (gêneros com pelo menos [`TASTE_MIN_FILMS`] filmes), da maior para a menor
    pub genres: Vec<TasteGenre>,
    /// onde você mais gostou acima do público
    pub above: Vec<TasteFilm>,
    /// onde você mais gostou abaixo do público
    pub below: Vec<TasteFilm>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TasteGenre {
    pub name: String,
    pub diff: f64,
    pub count: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TasteFilm {
    #[serde(flatten)]
    pub film: FilmBrief,
    pub rating: f64,
    pub diff: f64,
}

/// Tamanho dos rankings devolvidos.
const TOP_GENRES: usize = 12;
const TOP_DIRECTORS: usize = 10;
const TOP_ACTORS: usize = 10;
const TASTE_MIN_FILMS: usize = 3;
const TASTE_GENRES: usize = 10;
const TASTE_FILMS: usize = 5;
/// Limites (em minutos) das faixas de duração: `< 80`, `80–99`, …, `150+`.
const RUNTIME_EDGES: [i32; 4] = [80, 100, 120, 150];

/// Nome da faixa de duração (o front traduz o formato `"<80"`, `"80-99"`, `"150+"`).
fn runtime_bucket(minutes: i32) -> (usize, String) {
    let i = RUNTIME_EDGES.iter().position(|e| minutes < *e).unwrap_or(RUNTIME_EDGES.len());
    let name = match i {
        0 => format!("<{}", RUNTIME_EDGES[0]),
        i if i == RUNTIME_EDGES.len() => format!("{}+", RUNTIME_EDGES[i - 1]),
        i => format!("{}-{}", RUNTIME_EDGES[i - 1], RUNTIME_EDGES[i] - 1),
    };
    (i, name)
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

/// Ranking de pessoas: quem aparece em 1 filme só polui a lista; mostra as de 2+ se houver.
fn top_people(map: HashMap<String, Acc>, n: usize) -> Vec<CountStat> {
    let all = top(map, usize::MAX);
    let mut v: Vec<CountStat> =
        if all.iter().any(|d| d.count >= 2) { all.into_iter().filter(|d| d.count >= 2).collect() } else { all };
    v.truncate(n);
    v
}

pub fn compute(conn: &Connection, profile_id: i64) -> rusqlite::Result<Stats> {
    let ds = load(conn, &[profile_id])?;

    let (mut watched, mut watchlist, mut liked, mut rated) = (0, 0, 0, 0);
    let (mut rating_sum, mut runtime) = (0.0, 0_i64);
    let (mut detailed, mut without_cast) = (0, 0);
    let mut pending: HashSet<i64> = HashSet::new();
    let mut genres: HashMap<String, Acc> = HashMap::new();
    let mut directors: HashMap<String, Acc> = HashMap::new();
    let mut actors: HashMap<String, Acc> = HashMap::new();
    // você × público: diferenças por filme e por gênero
    let mut diffs: Vec<(f64, f64, &FilmInfo)> = Vec::new();
    let mut genre_diffs: HashMap<String, (f64, usize)> = HashMap::new();
    let mut decades: HashMap<i32, Acc> = HashMap::new();
    let mut runtimes: Vec<(String, Acc)> = Vec::new();
    for i in 0..=RUNTIME_EDGES.len() {
        let minutes = if i == 0 { 0 } else { RUNTIME_EDGES[i - 1] };
        runtimes.push((runtime_bucket(minutes).1, Acc::default()));
    }
    let mut buckets = [0usize; 10];

    for l in &ds.links {
        let Some(f) = ds.films.get(&l.film_id) else { continue };
        if !f.has_details && !f.ignored {
            pending.insert(f.id);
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
                if f.has_details {
                    detailed += 1;
                    without_cast += !f.has_cast as usize;
                }
                for d in &f.directors {
                    directors.entry(d.clone()).or_default().add(l.rating);
                }
                for a in &f.actors {
                    actors.entry(a.clone()).or_default().add(l.rating);
                }
                if let (Some(mine), Some(public)) = (l.rating, f.avg_rating) {
                    let diff = mine - public;
                    diffs.push((diff, mine, f));
                    for g in &f.genres {
                        let e = genre_diffs.entry(g.clone()).or_default();
                        e.0 += diff;
                        e.1 += 1;
                    }
                }
                if let Some(y) = f.year {
                    decades.entry(y / 10 * 10).or_default().add(l.rating);
                }
                if let Some(m) = f.runtime.filter(|m| *m > 0) {
                    runtimes[runtime_bucket(m).0].1.add(l.rating);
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
            pending_details: pending.len(),
            detailed,
            without_cast,
        },
        genres: top(genres, TOP_GENRES),
        // diretores com 1 filme só poluem o ranking; mostra os de 2+ se houver, senão os top mesmo
        directors: top_people(directors, TOP_DIRECTORS),
        actors: top_people(actors, TOP_ACTORS),
        decades: decade_list
            .into_iter()
            .map(|(d, a)| CountStat { name: format!("{d}s"), avg_rating: a.avg(), count: a.count })
            .collect(),
        runtimes: runtimes
            .into_iter()
            .filter(|(_, a)| a.count > 0)
            .map(|(name, a)| CountStat { name, avg_rating: a.avg(), count: a.count })
            .collect(),
        ratings: buckets
            .iter()
            .enumerate()
            .map(|(i, c)| RatingBucket { stars: (i + 1) as f64 / 2.0, count: *c })
            .collect(),
        taste: taste(diffs, genre_diffs),
    })
}

fn taste(mut diffs: Vec<(f64, f64, &FilmInfo)>, genre_diffs: HashMap<String, (f64, usize)>) -> Taste {
    let compared = diffs.len();
    let avg_diff = (compared > 0).then(|| diffs.iter().map(|d| d.0).sum::<f64>() / compared as f64);

    // os gêneros mais vistos (entre os que têm filmes suficientes), ordenados pela diferença
    let mut genres: Vec<TasteGenre> = genre_diffs
        .into_iter()
        .filter(|(_, (_, n))| *n >= TASTE_MIN_FILMS)
        .map(|(name, (sum, n))| TasteGenre { name, diff: sum / n as f64, count: n })
        .collect();
    genres.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    genres.truncate(TASTE_GENRES);
    genres.sort_by(|a, b| b.diff.total_cmp(&a.diff).then_with(|| a.name.cmp(&b.name)));

    let film = |(diff, rating, f): &(f64, f64, &FilmInfo)| TasteFilm { film: FilmBrief::from(*f), rating: *rating, diff: *diff };
    diffs.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.2.title.cmp(&b.2.title)));
    let above = diffs.iter().filter(|d| d.0 > 0.0).take(TASTE_FILMS).map(film).collect();
    let below = diffs.iter().rev().filter(|d| d.0 < 0.0).take(TASTE_FILMS).map(film).collect();
    Taste { compared, avg_diff, genres, above, below }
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
        assert_eq!((s.totals.detailed, s.totals.without_cast), (3, 3));

        // você × público: a (5 vs 4.0) +1, b (4 vs 4.2) −0.2; c sem nota sua fica de fora
        assert_eq!(s.taste.compared, 2);
        assert!((s.taste.avg_diff.unwrap() - 0.4).abs() < 1e-9);
        assert_eq!(s.taste.above.iter().map(|f| f.film.slug.as_str()).collect::<Vec<_>>(), vec!["a"]);
        assert_eq!(s.taste.below.iter().map(|f| f.film.slug.as_str()).collect::<Vec<_>>(), vec!["b"]);
        assert!(s.taste.genres.is_empty()); // nenhum gênero com 3+ filmes comparáveis
        assert!(s.actors.is_empty());
        // testutil grava 100 min em todos os filmes
        assert_eq!(s.runtimes, vec![CountStat { name: "100-119".into(), count: 3, avg_rating: Some(4.5) }]);
    }

    #[test]
    fn runtime_buckets() {
        assert_eq!(runtime_bucket(5).1, "<80");
        assert_eq!(runtime_bucket(80).1, "80-99");
        assert_eq!(runtime_bucket(149).1, "120-149");
        assert_eq!(runtime_bucket(200), (4, "150+".to_string()));
    }

    #[test]
    fn actors_ranking_and_pending_once() {
        let mut conn = db::open_in_memory().unwrap();
        let ana = profile(&conn, "ana");
        let a = film(&conn, "a", 2000, &["Drama"], &["X"], 3.0);
        let b = film(&conn, "b", 2001, &["Drama"], &["Y"], 3.0);
        let c = film(&conn, "c", 2002, &["Drama"], &["Z"], 3.0);
        for f in [a, b, c] {
            watched(&conn, ana, f, Some(4.0));
        }
        crate::store::save_cast(&mut conn, a, &["Pitt".into(), "Norton".into()]).unwrap();
        crate::store::save_cast(&mut conn, b, &["Pitt".into()]).unwrap();
        // filme sem detalhes na watchlist e também assistido: conta uma vez só
        conn.execute("INSERT INTO film (slug, title) VALUES ('p', 'p')", []).unwrap();
        let p = conn.last_insert_rowid();
        watched(&conn, ana, p, None);
        watchlist(&conn, ana, p);

        let s = compute(&conn, ana).unwrap();
        assert_eq!(s.actors, vec![CountStat { name: "Pitt".into(), count: 2, avg_rating: Some(4.0) }]);
        assert_eq!((s.totals.detailed, s.totals.without_cast, s.totals.pending_details), (3, 1, 1));
        assert_eq!(s.taste.genres, vec![TasteGenre { name: "Drama".into(), diff: 1.0, count: 3 }]);
    }
}
