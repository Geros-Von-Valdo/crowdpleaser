//! Sugestões de filmes para um grupo. Tudo configurável via `RecommendConfig`.

use super::affinity::{director_affinity, genre_affinity};
use super::load::{Dataset, FilmBrief, FilmInfo, Status};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum GenreMode {
    /// média da afinidade dos membros
    #[default]
    Mean,
    /// a afinidade do membro que MENOS gosta (ninguém detesta)
    Min,
    /// fração de membros que gostam do gênero
    Majority,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RecommendConfig {
    /// quantas pessoas do grupo podem já ter visto o filme
    pub max_seen: usize,
    /// mínimo de pessoas com o filme na watchlist (que ainda não viram)
    pub min_watchlist: usize,
    pub weight_watchlist: f64,
    pub weight_genre: f64,
    pub weight_rating: f64,
    pub weight_director: f64,
    /// penalidade proporcional à fração do grupo que já viu
    pub seen_penalty: f64,
    pub genre_mode: GenreMode,
    /// ponderar o gosto pelas notas dadas
    pub use_ratings: bool,
    /// afinidade (0..1) a partir da qual o membro "gosta" — usado no modo `majority`
    pub like_threshold: f64,
    pub year_min: Option<i32>,
    pub year_max: Option<i32>,
    pub max_runtime: Option<i32>,
    pub excluded_genres: Vec<String>,
    pub limit: usize,
    /// Roleta: perfil cujo gosto e watchlist pesam mais (filmes que ele já viu ficam de fora)
    pub focus: Option<i64>,
    /// fatia (0..0.95) do peso total que fica com `focus`; o resto se divide entre os demais
    pub focus_share: f64,
}

impl Default for RecommendConfig {
    fn default() -> Self {
        Self {
            max_seen: 1,
            min_watchlist: 1,
            weight_watchlist: 0.40,
            weight_genre: 0.30,
            weight_rating: 0.15,
            weight_director: 0.10,
            seen_penalty: 0.15,
            genre_mode: GenreMode::Mean,
            use_ratings: true,
            like_threshold: 0.4,
            year_min: None,
            year_max: None,
            max_runtime: None,
            excluded_genres: vec![],
            limit: 30,
            focus: None,
            focus_share: 0.6,
        }
    }
}

/// Tipo de motivo de uma sugestão.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ReasonKind {
    /// quantos membros têm na watchlist
    Watchlist,
    /// ninguém do grupo viu
    Unseen,
    /// quantos já viram
    Seen,
    /// afinidade de gênero (0–100)
    Genres,
    /// diretores que o grupo já assistiu
    Director,
    /// nota do IMDb (0–10)
    Rating,
}

/// Motivo estruturado (o texto é montado no front, no idioma escolhido).
#[derive(Debug, Clone, Serialize)]
pub struct Reason {
    pub kind: ReasonKind,
    pub count: usize,
    pub total: usize,
    pub names: String,
    pub value: f64,
}

impl Reason {
    fn new(kind: ReasonKind) -> Self {
        Reason { kind, count: 0, total: 0, names: String::new(), value: 0.0 }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    /// id, slug, título, ano, pôster, nota… (achatados no mesmo objeto JSON)
    #[serde(flatten)]
    pub film: FilmBrief,
    pub runtime: Option<i32>,
    pub genres: Vec<String>,
    pub directors: Vec<String>,
    pub watchlist_by: Vec<String>,
    pub seen_by: Vec<String>,
    /// 0..1, None se o filme ainda não tem gêneros baixados
    pub genre_affinity: Option<f64>,
    /// 0..100
    pub score: f64,
    pub reasons: Vec<Reason>,
    pub has_details: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recommendation {
    /// vistos por até `max_seen` pessoas, melhores primeiro
    pub candidates: Vec<Suggestion>,
    /// subconjunto: ninguém do grupo viu
    pub unseen: Vec<Suggestion>,
    /// filmes que passaram pelos filtros
    pub pool_size: usize,
    /// filmes do pool sem gênero/diretor baixados (a sugestão fica menos precisa)
    pub missing_details: usize,
}

/// Nota do IMDb (guardada em 0–5) → 0..1. Notas ficam concentradas entre 5 e 9, então 5 = 0 e 9 = 1;
/// dividir por 10 deixaria quase todos os filmes com a mesma pontuação.
fn rating_norm(avg_rating: f64) -> f64 {
    ((avg_rating * 2.0 - 5.0) / 4.0).clamp(0.0, 1.0)
}

fn fmt_names(names: &[String]) -> String {
    names.join(", ")
}

/// Sugestões para o grupo de `ds` (carregado uma vez e reaproveitado pela comparação).
pub fn recommend_dataset(ds: &Dataset, cfg: &RecommendConfig) -> Recommendation {
    let n = ds.profiles.len();
    if n == 0 {
        return Recommendation { candidates: vec![], unseen: vec![], pool_size: 0, missing_details: 0 };
    }

    let genre_aff: Vec<HashMap<String, f64>> =
        ds.profiles.iter().map(|p| genre_affinity(ds, p.id, cfg.use_ratings)).collect();
    let dir_aff: Vec<HashMap<String, f64>> =
        ds.profiles.iter().map(|p| director_affinity(ds, p.id, cfg.use_ratings)).collect();

    // por filme: quem viu / quem tem na watchlist (índices dos membros)
    let mut seen: HashMap<i64, Vec<usize>> = HashMap::new();
    let mut wish: HashMap<i64, Vec<usize>> = HashMap::new();
    for l in &ds.links {
        let Some(i) = ds.member_index(l.profile_id) else { continue };
        match l.status {
            Status::Watched => seen.entry(l.film_id).or_default().push(i),
            Status::Watchlist => wish.entry(l.film_id).or_default().push(i),
        }
    }

    // Peso de cada membro: todos iguais, ou `focus` com `focus_share` do total (Roleta).
    let focus = cfg.focus.and_then(|id| ds.member_index(id));
    let member_w: Vec<f64> = (0..n)
        .map(|i| match focus {
            Some(f) if n > 1 && i == f => {
                let share = cfg.focus_share.clamp(0.0, 0.95);
                (share * (n - 1) as f64 / (1.0 - share)).max(f64::MIN_POSITIVE)
            }
            _ => 1.0,
        })
        .collect();
    let member_sum: f64 = member_w.iter().sum();

    let weight_sum = cfg.weight_watchlist + cfg.weight_genre + cfg.weight_rating + cfg.weight_director;

    // 1ª passada: componentes de cada candidato. `None` = ainda não sabemos (sem gêneros/diretores/nota).
    struct Draft<'a> {
        film: &'a FilmInfo,
        pending: Vec<usize>,
        seers: Vec<usize>,
        genre: Option<f64>,
        director: Option<f64>,
        known_directors: Vec<String>,
        rating: Option<f64>,
    }
    let mut drafts: Vec<Draft> = Vec::new();
    let mut missing = 0;

    for (fid, wishers) in &wish {
        let Some(film) = ds.films.get(fid) else { continue };
        if film.ignored {
            continue;
        }
        let seers = seen.get(fid).cloned().unwrap_or_default();
        let pending: Vec<usize> = wishers.iter().copied().filter(|i| !seers.contains(i)).collect();

        if pending.len() < cfg.min_watchlist.max(1)
            || seers.len() > cfg.max_seen
            || focus.is_some_and(|f| seers.contains(&f))
        {
            continue;
        }
        if cfg.year_min.zip(film.year).is_some_and(|(min, y)| y < min)
            || cfg.year_max.zip(film.year).is_some_and(|(max, y)| y > max)
            || cfg.max_runtime.zip(film.runtime).is_some_and(|(max, r)| r > max)
            || film.genres.iter().any(|g| cfg.excluded_genres.contains(g))
        {
            continue;
        }
        if !film.has_details {
            missing += 1;
        }

        // gênero: afinidade de cada membro, combinada conforme o modo
        let genre = (!film.genres.is_empty()).then(|| {
            let member: Vec<f64> = (0..n)
                .map(|i| {
                    film.genres.iter().map(|g| genre_aff[i].get(g).copied().unwrap_or(0.0)).sum::<f64>()
                        / film.genres.len() as f64
                })
                .collect();
            match cfg.genre_mode {
                GenreMode::Mean => member.iter().zip(&member_w).map(|(a, w)| a * w).sum::<f64>() / member_sum,
                GenreMode::Min => member.iter().cloned().fold(f64::MAX, f64::min),
                GenreMode::Majority => {
                    member.iter().zip(&member_w).filter(|(a, _)| **a >= cfg.like_threshold).map(|(_, w)| w).sum::<f64>() / member_sum
                }
            }
        });

        // direção: só os diretores que algum membro já assistiu contam (e aparecem no motivo)
        let known_directors: Vec<String> = film
            .directors
            .iter()
            .filter(|d| dir_aff.iter().any(|m| m.get(*d).copied().unwrap_or(0.0) > 0.0))
            .cloned()
            .collect();
        let director = (!film.directors.is_empty()).then(|| {
            (0..n)
                .map(|i| member_w[i] * film.directors.iter().map(|d| dir_aff[i].get(d).copied().unwrap_or(0.0)).fold(0.0, f64::max))
                .sum::<f64>()
                / member_sum
        });

        drafts.push(Draft { film, pending, seers, genre, director, known_directors, rating: film.avg_rating.map(rating_norm) });
    }

    // Componente desconhecido = média dos candidatos que o têm: nem premia nem pune quem ainda não tem detalhes.
    let mean_of = |f: fn(&Draft) -> Option<f64>, fallback: f64| -> f64 {
        let v: Vec<f64> = drafts.iter().filter_map(f).collect();
        if v.is_empty() { fallback } else { v.iter().sum::<f64>() / v.len() as f64 }
    };
    let (mean_genre, mean_dir, mean_rating) =
        (mean_of(|d| d.genre, 0.5), mean_of(|d| d.director, 0.0), mean_of(|d| d.rating, 0.5));

    let mut all: Vec<Suggestion> = Vec::new();
    for d in drafts {
        let film = d.film;
        let genre_score = d.genre.unwrap_or(mean_genre);
        let dir_score = d.director.unwrap_or(mean_dir);
        let rating_score = d.rating.unwrap_or(mean_rating);
        let wish_score = d.pending.iter().map(|i| member_w[*i]).sum::<f64>() / member_sum;
        let seen_frac = d.seers.len() as f64 / n as f64;

        let raw = cfg.weight_watchlist * wish_score
            + cfg.weight_genre * genre_score
            + cfg.weight_rating * rating_score
            + cfg.weight_director * dir_score
            - cfg.seen_penalty * seen_frac;
        let score = if weight_sum > 0.0 { (raw / weight_sum * 100.0).clamp(0.0, 100.0) } else { 0.0 };

        let name = |i: &usize| ds.profiles[*i].name.clone();
        let watchlist_by: Vec<String> = d.pending.iter().map(name).collect();
        let seen_by: Vec<String> = d.seers.iter().map(name).collect();

        let mut reasons = vec![Reason {
            count: d.pending.len(),
            total: n,
            names: fmt_names(&watchlist_by),
            ..Reason::new(ReasonKind::Watchlist)
        }];
        reasons.push(if seen_by.is_empty() {
            Reason::new(ReasonKind::Unseen)
        } else {
            Reason { count: seen_by.len(), total: n, names: fmt_names(&seen_by), ..Reason::new(ReasonKind::Seen) }
        });
        if d.genre.is_some() {
            reasons.push(Reason { names: fmt_names(&film.genres), value: (genre_score * 100.0).round(), ..Reason::new(ReasonKind::Genres) });
        }
        if !d.known_directors.is_empty() {
            reasons.push(Reason { names: fmt_names(&d.known_directors), ..Reason::new(ReasonKind::Director) });
        }
        if let Some(r) = film.avg_rating {
            reasons.push(Reason { value: ((r * 2.0) * 10.0).round() / 10.0, ..Reason::new(ReasonKind::Rating) });
        }

        all.push(Suggestion {
            film: film.into(),
            runtime: film.runtime,
            genres: film.genres.clone(),
            directors: film.directors.clone(),
            watchlist_by,
            seen_by,
            genre_affinity: d.genre,
            score,
            reasons,
            has_details: film.has_details,
        });
    }

    all.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| b.watchlist_by.len().cmp(&a.watchlist_by.len()))
            .then_with(|| a.film.title.cmp(&b.film.title))
    });

    let pool_size = all.len();
    let limit = cfg.limit.max(1);
    let unseen: Vec<Suggestion> = all.iter().filter(|s| s.seen_by.is_empty()).take(limit).cloned().collect();
    all.truncate(limit);

    Recommendation { candidates: all, unseen, pool_size, missing_details: missing }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::{load::load, testutil::*};
    use crate::db;
    use rusqlite::Connection;

    fn recommend(conn: &Connection, ids: &[i64], cfg: &RecommendConfig) -> rusqlite::Result<Recommendation> {
        Ok(recommend_dataset(&load(conn, ids)?, cfg))
    }

    /// Grupo de 3 que gosta de terror/ficção; cenários de watchlist variados.
    fn setup() -> (Connection, Vec<i64>) {
        let conn = db::open_in_memory().unwrap();
        let ids = vec![profile(&conn, "ana"), profile(&conn, "bia"), profile(&conn, "caio")];

        // histórico: todos assistiram terror/ficção
        for (i, g) in [["Horror"], ["Science Fiction"], ["Horror"], ["Science Fiction"]].iter().enumerate() {
            let f = film(&conn, &format!("hist{i}"), 2000 + i as i32, g, &["Carpenter"], 4.0);
            for p in &ids {
                watched(&conn, *p, f, Some(4.5));
            }
        }

        let alien = film(&conn, "alien-like", 1979, &["Horror", "Science Fiction"], &["Carpenter"], 4.2);
        let romcom = film(&conn, "romcom", 2010, &["Romance"], &["Other"], 3.8);
        let drama = film(&conn, "drama", 2015, &["Drama"], &["Other"], 4.5);
        let solo = film(&conn, "solo", 2020, &["Horror"], &["Other"], 3.0);

        for p in &ids {
            watchlist(&conn, *p, alien); // todos querem, ninguém viu
        }
        watchlist(&conn, ids[0], romcom);
        watchlist(&conn, ids[1], romcom);
        watched(&conn, ids[2], romcom, Some(3.0)); // caio já viu → seen=1
        for p in &ids {
            watchlist(&conn, *p, drama);
        }
        watched(&conn, ids[0], drama, Some(4.0));
        watched(&conn, ids[1], drama, Some(4.0)); // 2 já viram → fora com max_seen=1
        watchlist(&conn, ids[0], solo); // só ana quer
        (conn, ids)
    }

    fn slugs(v: &[Suggestion]) -> Vec<&str> {
        v.iter().map(|s| s.film.slug.as_str()).collect()
    }

    #[test]
    fn default_config() {
        let (conn, ids) = setup();
        let r = recommend(&conn, &ids, &RecommendConfig::default()).unwrap();
        // "solo" (terror, que o grupo adora) vence "romcom" apesar de menos watchlists
        assert_eq!(slugs(&r.candidates), vec!["alien-like", "solo", "romcom"]);
        assert!(!slugs(&r.candidates).contains(&"drama")); // visto por 2 > max_seen
        assert_eq!(slugs(&r.unseen), vec!["alien-like", "solo"]);
        assert_eq!(r.pool_size, 3);

        let top = &r.candidates[0];
        assert!(top.score > r.candidates[1].score);
        assert_eq!(top.seen_by.len(), 0);
        assert!(top.reasons.iter().any(|x| x.kind == ReasonKind::Unseen));
        assert!(top.genre_affinity.unwrap() > 0.9);
    }

    #[test]
    fn tolerance_and_min_watchlist() {
        let (conn, ids) = setup();
        let strict = RecommendConfig { max_seen: 0, ..Default::default() };
        let r = recommend(&conn, &ids, &strict).unwrap();
        assert_eq!(slugs(&r.candidates), vec!["alien-like", "solo"]);

        let loose = RecommendConfig { max_seen: 2, ..Default::default() };
        assert!(slugs(&recommend(&conn, &ids, &loose).unwrap().candidates).contains(&"drama"));

        let consensus = RecommendConfig { min_watchlist: 2, ..Default::default() };
        let r = recommend(&conn, &ids, &consensus).unwrap();
        assert_eq!(slugs(&r.candidates), vec!["alien-like", "romcom"]); // solo só tem 1
    }

    #[test]
    fn filters() {
        let (conn, ids) = setup();
        let cfg = RecommendConfig { excluded_genres: vec!["Romance".into()], year_min: Some(1990), ..Default::default() };
        let r = recommend(&conn, &ids, &cfg).unwrap();
        assert_eq!(slugs(&r.candidates), vec!["solo"]); // alien (1979) e romcom saem

        let cfg = RecommendConfig { max_runtime: Some(90), ..Default::default() };
        assert!(recommend(&conn, &ids, &cfg).unwrap().candidates.is_empty()); // todos têm 100 min
    }

    #[test]
    fn genre_modes_and_weights() {
        let (conn, ids) = setup();
        // só gênero conta
        let only_genre = RecommendConfig {
            weight_watchlist: 0.0,
            weight_rating: 0.0,
            weight_director: 0.0,
            weight_genre: 1.0,
            seen_penalty: 0.0,
            ..Default::default()
        };
        let r = recommend(&conn, &ids, &only_genre).unwrap();
        // romcom: só o Caio assistiu Romance (afinidade relativa 1/3) → média ≈ 11%
        let romcom = r.candidates.iter().find(|s| s.film.slug == "romcom").unwrap();
        assert!((romcom.score - 11.11).abs() < 0.1, "{}", romcom.score);
        assert_eq!(r.candidates[0].film.slug, "alien-like");

        for mode in [GenreMode::Min, GenreMode::Majority] {
            let cfg = RecommendConfig { genre_mode: mode, ..only_genre.clone() };
            let r = recommend(&conn, &ids, &cfg).unwrap();
            assert_eq!(r.candidates[0].film.slug, "alien-like");
        }

        // pesos zerados não dividem por zero
        let zero = RecommendConfig {
            weight_watchlist: 0.0, weight_genre: 0.0, weight_rating: 0.0, weight_director: 0.0, ..Default::default()
        };
        assert!(recommend(&conn, &ids, &zero).unwrap().candidates.iter().all(|s| s.score == 0.0));
    }

    #[test]
    fn missing_details_are_counted_not_dropped() {
        let (conn, ids) = setup();
        let f = film(&conn, "nodetails", 2022, &[], &[], 3.0);
        conn.execute("UPDATE film SET details_fetched_at = NULL, avg_rating = NULL WHERE id = ?1", [f]).unwrap();
        watchlist(&conn, ids[0], f);
        watchlist(&conn, ids[1], f);
        let r = recommend(&conn, &ids, &RecommendConfig::default()).unwrap();
        assert_eq!(r.missing_details, 1);
        let s = r.candidates.iter().find(|s| s.film.slug == "nodetails").unwrap();
        assert_eq!(s.genre_affinity, None);
    }

    #[test]
    fn unknown_details_are_neutral_and_director_reason_lists_only_known() {
        let (conn, ids) = setup();
        let f = film(&conn, "nodetails", 2022, &[], &[], 3.0);
        conn.execute("UPDATE film SET details_fetched_at = NULL, avg_rating = NULL WHERE id = ?1", [f]).unwrap();
        for p in &ids {
            watchlist(&conn, *p, f); // todos querem, sem detalhes
        }
        let r = recommend(&conn, &ids, &RecommendConfig::default()).unwrap();
        let pos = |slug: &str| r.candidates.iter().position(|s| s.film.slug == slug).unwrap();
        // mesmo com a watchlist cheia, quem não tem detalhes não passa à frente de quem o grupo claramente curte
        assert!(pos("alien-like") < pos("nodetails"));
        let alien = &r.candidates[pos("alien-like")];
        let dir = alien.reasons.iter().find(|x| x.kind == ReasonKind::Director).unwrap();
        assert_eq!(dir.names, "Carpenter");
        // sem diretor conhecido não há motivo de direção
        assert!(r.candidates[pos("nodetails")].reasons.iter().all(|x| x.kind != ReasonKind::Director && x.kind != ReasonKind::Genres));
    }

    #[test]
    fn json_shape_matches_the_front() {
        let (conn, ids) = setup();
        let r = recommend(&conn, &ids, &RecommendConfig::default()).unwrap();
        let v = serde_json::to_value(&r.candidates[0]).unwrap();
        // o filme vem achatado no mesmo objeto, como o tipo `Suggestion` do front espera
        assert_eq!(v["slug"], "alien-like");
        assert!(v.get("film").is_none() && v.get("posterUrl").is_some() && v.get("watchlistBy").is_some());
        assert_eq!(v["reasons"][0]["kind"], "watchlist");
    }

    #[test]
    fn empty_group() {
        let (conn, _) = setup();
        let r = recommend(&conn, &[], &RecommendConfig::default()).unwrap();
        assert!(r.candidates.is_empty());
    }

    #[test]
    fn config_deserializes_partial_json() {
        let c: RecommendConfig = serde_json::from_str(r#"{"maxSeen":2,"genreMode":"min"}"#).unwrap();
        assert_eq!((c.max_seen, c.genre_mode, c.limit), (2, GenreMode::Min, 30));
    }

    #[test]
    fn focus_favors_that_member_and_drops_what_they_saw() {
        let conn = db::open_in_memory().unwrap();
        let (ana, bia, caio) = (profile(&conn, "ana"), profile(&conn, "bia"), profile(&conn, "caio"));
        let h = film(&conn, "hist_h", 2000, &["Horror"], &[], 4.0);
        let c = film(&conn, "hist_c", 2000, &["Comedy"], &[], 4.0);
        watched(&conn, ana, h, Some(5.0));
        watched(&conn, bia, c, Some(5.0));
        watched(&conn, caio, c, Some(5.0));
        let horror = film(&conn, "horror", 2010, &["Horror"], &[], 3.5);
        let comedy = film(&conn, "comedy", 2010, &["Comedy"], &[], 3.5);
        let seen = film(&conn, "seen_by_ana", 2010, &["Horror"], &[], 3.5);
        for f in [horror, comedy] {
            watchlist(&conn, ana, f);
            watchlist(&conn, bia, f);
        }
        watchlist(&conn, bia, seen);
        watched(&conn, ana, seen, None);

        let ids = [ana, bia, caio];
        let base = recommend(&conn, &ids, &RecommendConfig::default()).unwrap();
        assert_eq!(slugs(&base.candidates)[0], "comedy"); // a maioria gosta de comédia
        assert!(slugs(&base.candidates).contains(&"seen_by_ana"));

        let cfg = RecommendConfig { focus: Some(ana), ..Default::default() };
        let r = recommend(&conn, &ids, &cfg).unwrap();
        assert_eq!(slugs(&r.candidates)[0], "horror"); // o gosto da Ana pesa mais
        assert!(!slugs(&r.candidates).contains(&"seen_by_ana"));
    }
}
