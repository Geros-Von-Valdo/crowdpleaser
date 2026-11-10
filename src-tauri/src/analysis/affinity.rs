//! Afinidade de gênero por pessoa — usada pela comparação e pelo recomendador.

use super::load::{Dataset, Status};
use std::collections::HashMap;

/// Peso de um filme assistido. Com `use_ratings`, nota 3★ = 1.0, 5★ ≈ 1.67, 1★ ≈ 0.33;
/// sem nota conta 1.0.
pub fn weight(rating: Option<f64>, use_ratings: bool) -> f64 {
    if use_ratings { rating.map(|r| r / 3.0).unwrap_or(1.0) } else { 1.0 }
}

/// Fatia (soma = 1) de cada gênero no que a pessoa assistiu.
/// Só conta filmes que já têm detalhes buscados.
pub fn genre_shares(ds: &Dataset, profile_id: i64, use_ratings: bool) -> HashMap<String, f64> {
    let mut shares: HashMap<String, f64> = HashMap::new();
    let mut total = 0.0;
    for l in ds.links_of(profile_id, Status::Watched) {
        let Some(f) = ds.films.get(&l.film_id) else { continue };
        let w = weight(l.rating, use_ratings);
        for g in &f.genres {
            *shares.entry(g.clone()).or_insert(0.0) += w;
            total += w;
        }
    }
    if total > 0.0 {
        for v in shares.values_mut() {
            *v /= total;
        }
    }
    shares
}

/// Mesma coisa, mas o gênero favorito vale 1.0 (escala relativa 0..1).
pub fn genre_affinity(ds: &Dataset, profile_id: i64, use_ratings: bool) -> HashMap<String, f64> {
    let mut a = genre_shares(ds, profile_id, use_ratings);
    let max = a.values().cloned().fold(0.0_f64, f64::max);
    if max > 0.0 {
        for v in a.values_mut() {
            *v /= max;
        }
    }
    a
}

/// 0..1 — quanto a pessoa "gosta" de cada diretor (uma obra de nota média = 0.5; duas = 1.0).
pub fn director_affinity(ds: &Dataset, profile_id: i64, use_ratings: bool) -> HashMap<String, f64> {
    let mut acc: HashMap<String, f64> = HashMap::new();
    for l in ds.links_of(profile_id, Status::Watched) {
        let Some(f) = ds.films.get(&l.film_id) else { continue };
        let w = weight(l.rating, use_ratings);
        for d in &f.directors {
            *acc.entry(d.clone()).or_insert(0.0) += w;
        }
    }
    for v in acc.values_mut() {
        *v = (0.5 * *v).min(1.0);
    }
    acc
}

pub fn cosine(a: &HashMap<String, f64>, b: &HashMap<String, f64>) -> Option<f64> {
    let dot: f64 = a.iter().filter_map(|(k, x)| b.get(k).map(|y| x * y)).sum();
    let na = a.values().map(|x| x * x).sum::<f64>().sqrt();
    let nb = b.values().map(|x| x * x).sum::<f64>().sqrt();
    (na > 0.0 && nb > 0.0).then(|| dot / (na * nb))
}
