//! Comparação entre vários perfis: interseções, compatibilidade e divergências.

use super::affinity::{cosine, director_affinity, genre_shares};
use super::load::{load, Dataset, FilmBrief, ProfileRef, Status};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub profiles: Vec<ProfileRef>,
    pub pairs: Vec<PairStat>,
    /// filmes assistidos por 2+ pessoas
    pub watched_overlap: Vec<Overlap>,
    /// filmes na watchlist de 2+ pessoas (que ainda não assistiram)
    pub watchlist_overlap: Vec<Overlap>,
    pub watched_by_all: usize,
    pub group_genres: Vec<GroupGenre>,
    pub disagreements: Vec<Disagreement>,
    /// filmes em que todos que deram nota concordam (diferença de até meia estrela)
    pub agreements: Vec<Disagreement>,
    /// média do match entre todos os pares (None com menos de 2 pessoas)
    pub group_match: Option<f64>,
    /// selos divertidos do grupo (o texto vem do front, pelo `kind`)
    pub awards: Vec<GroupAward>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AwardKind {
    /// mais filmes assistidos no grupo
    Cinephile,
    /// maior diferença média entre a própria nota e a do IMDb
    Contrarian,
    /// menor diferença média entre a própria nota e a do IMDb (extra condicional)
    CrowdPleaser,
    /// menor nota média
    HarshCritic,
    /// maior nota média
    Generous,
    /// menor mediana de votos no IMDb dos filmes assistidos
    Underground,
    /// maior mediana de votos no IMDb dos filmes assistidos (extra condicional)
    Mainstream,
    /// maior duração média
    Marathoner,
    /// menor duração média (extra condicional)
    SpeedRunner,
    /// ano médio de lançamento mais antigo
    TimeTraveler,
    /// ano médio de lançamento mais recente (extra condicional)
    FreshReleases,
    /// maior watchlist pendente (extra condicional)
    Procrastinator,
    /// maior % de filmes curtidos com coração (extra condicional)
    HeartMachine,
    /// maior % de notas 5 estrelas (extra condicional)
    FiveStarFan,
    /// mais filmes assistidos de um mesmo diretor (extra condicional, com nome em `label`)
    DirectorFan,
    /// maior concentração num mesmo gênero fora Drama (extra condicional, com nome em `label`)
    GenreLoyalist,
    /// dupla com maior match
    Soulmates,
    /// dupla com menor match (3+ pessoas)
    OilAndWater,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupAward {
    pub kind: AwardKind,
    pub profile_ids: Vec<i64>,
    pub names: Vec<String>,
    /// média (★), votos, minutos, ano, contagem ou % conforme o `kind`
    pub value: f64,
    /// rótulo extra opcional (ex.: nome do diretor ou do gênero)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Mínimo de filmes com o dado para alguém concorrer a um selo.
const AWARD_MIN_FILMS: usize = 5;
/// Diferença mínima entre a maior e a menor nota média para dar Crítico Ácido / Coração Mole.
const AWARD_MIN_MEAN_GAP: f64 = 0.3;

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    let m = v.len() / 2;
    if v.len() % 2 == 0 { (v[m - 1] + v[m]) / 2.0 } else { v[m] }
}

/// Selos do grupo. Os principais cobrem ~2 linhas num grupo comum; extras condicionais só entram
/// quando alguém realmente se destaca naquela mania. Empates ficam com quem vem primeiro no grupo.
fn awards(
    ds: &Dataset,
    watched: &[HashMap<i64, Option<f64>>],
    pending: &[HashSet<i64>],
    pairs: &[PairStat],
) -> Vec<GroupAward> {
    let n = ds.profiles.len();
    let mut out = Vec::new();
    if n < 2 {
        return out;
    }
    let award = |kind: AwardKind, i: usize, value: f64| GroupAward {
        kind,
        profile_ids: vec![ds.profiles[i].id],
        names: vec![ds.profiles[i].name.clone()],
        value,
        label: None,
    };
    let award_labeled = |kind: AwardKind, i: usize, value: f64, label: String| GroupAward {
        kind,
        profile_ids: vec![ds.profiles[i].id],
        names: vec![ds.profiles[i].name.clone()],
        value,
        label: Some(label),
    };
    // (membro, valor) de quem tem dados; `pick` escolhe o maior (ou menor) se houver 2+
    let pick = |vals: &[(usize, f64)], highest: bool| -> Option<(usize, f64)> {
        if vals.len() < 2 {
            return None;
        }
        vals.iter()
            .copied()
            .reduce(|best, x| if (highest && x.1 > best.1) || (!highest && x.1 < best.1) { x } else { best })
    };

    // Contagem de curtidas (❤️) por membro nos filmes assistidos
    let mut liked_counts = vec![0usize; n];
    for l in &ds.links {
        if l.status == Status::Watched && l.liked {
            if let Some(i) = ds.member_index(l.profile_id) {
                liked_counts[i] += 1;
            }
        }
    }

    let mut watched_counts = vec![];
    let mut mean_rating = vec![];
    let mut contrarian = vec![];
    let mut underground = vec![];
    let mut marathon = vec![];
    let mut avg_year = vec![];
    let mut watchlist_sizes = vec![];
    let mut like_rates = vec![];
    let mut five_star_rates = vec![];
    let mut top_director: Vec<(usize, usize, String)> = vec![];
    let mut top_genre: Vec<(usize, f64, String)> = vec![];

    for (i, w) in watched.iter().enumerate() {
        if !w.is_empty() {
            watched_counts.push((i, w.len() as f64));
        }
        if w.len() >= AWARD_MIN_FILMS {
            like_rates.push((i, (liked_counts[i] as f64 / w.len() as f64) * 100.0));
        }
        watchlist_sizes.push((i, pending[i].len() as f64));

        let ratings: Vec<f64> = w.values().flatten().copied().collect();
        if ratings.len() >= AWARD_MIN_FILMS {
            mean_rating.push((i, mean(&ratings)));
            let fives = ratings.iter().filter(|&&r| (r - 5.0).abs() < 0.01).count();
            five_star_rates.push((i, (fives as f64 / ratings.len() as f64) * 100.0));
        }
        let gaps: Vec<f64> = w
            .iter()
            .filter_map(|(f, r)| Some((r.as_ref()? - ds.films.get(f)?.avg_rating?).abs()))
            .collect();
        if gaps.len() >= AWARD_MIN_FILMS {
            contrarian.push((i, mean(&gaps)));
        }
        let votes: Vec<f64> = w.keys().filter_map(|f| ds.films.get(f)?.rating_count).map(|c| c as f64).collect();
        if votes.len() >= AWARD_MIN_FILMS {
            underground.push((i, median(votes)));
        }
        let runtimes: Vec<f64> = w.keys().filter_map(|f| ds.films.get(f)?.runtime).map(f64::from).collect();
        if runtimes.len() >= AWARD_MIN_FILMS {
            marathon.push((i, mean(&runtimes)));
        }
        let years: Vec<f64> = w.keys().filter_map(|f| ds.films.get(f)?.year).map(f64::from).collect();
        if years.len() >= AWARD_MIN_FILMS {
            avg_year.push((i, mean(&years)));
        }

        // Diretor mais assistido e gênero mais concentrado (excluindo Drama, presente em quase tudo)
        let mut dir_counts: HashMap<&str, usize> = HashMap::new();
        let mut genre_counts: HashMap<&str, usize> = HashMap::new();
        let mut detailed = 0usize;
        for f_id in w.keys() {
            if let Some(film) = ds.films.get(f_id) {
                for d in &film.directors {
                    *dir_counts.entry(d.as_str()).or_default() += 1;
                }
                if !film.genres.is_empty() {
                    detailed += 1;
                    for g in &film.genres {
                        if g != "Drama" {
                            *genre_counts.entry(g.as_str()).or_default() += 1;
                        }
                    }
                }
            }
        }
        if let Some((dir, count)) = dir_counts.into_iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(a.0))) {
            top_director.push((i, count, dir.to_string()));
        }
        if detailed >= 10 {
            if let Some((g, count)) = genre_counts.into_iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(a.0))) {
                let pct = (count as f64 / detailed as f64) * 100.0;
                top_genre.push((i, pct, g.to_string()));
            }
        }
    }

    // --- Principais (fecham ~2 linhas num grupo normal) ---
    if let (Some(lo), Some(hi)) = (pick(&watched_counts, false), pick(&watched_counts, true)) {
        if hi.1 >= 10.0 && hi.1 > lo.1 {
            out.push(award(AwardKind::Cinephile, hi.0, hi.1));
        }
    }
    if let Some((i, v)) = pick(&contrarian, true) {
        out.push(award(AwardKind::Contrarian, i, v));
    }
    if let (Some(lo), Some(hi)) = (pick(&mean_rating, false), pick(&mean_rating, true)) {
        if hi.1 - lo.1 >= AWARD_MIN_MEAN_GAP {
            out.push(award(AwardKind::HarshCritic, lo.0, lo.1));
            out.push(award(AwardKind::Generous, hi.0, hi.1));
        }
    }
    if let Some((i, v)) = pick(&underground, false) {
        out.push(award(AwardKind::Underground, i, v));
    }
    if let Some((i, v)) = pick(&marathon, true) {
        out.push(award(AwardKind::Marathoner, i, v));
    }
    if let (Some(oldest), Some(newest)) = (pick(&avg_year, false), pick(&avg_year, true)) {
        if newest.1 - oldest.1 >= 2.0 {
            out.push(award(AwardKind::TimeTraveler, oldest.0, oldest.1));
        }
    }

    let pair_award = |kind: AwardKind, p: &PairStat| {
        let idx = |id: i64| ds.member_index(id).unwrap_or(0);
        GroupAward {
            kind,
            profile_ids: vec![p.a, p.b],
            names: vec![ds.profiles[idx(p.a)].name.clone(), ds.profiles[idx(p.b)].name.clone()],
            value: p.match_pct,
            label: None,
        }
    };
    let best = pairs.iter().reduce(|b, p| if p.match_pct > b.match_pct { p } else { b });
    let worst = pairs.iter().reduce(|b, p| if p.match_pct < b.match_pct { p } else { b });
    if let Some(b) = best {
        out.push(pair_award(AwardKind::Soulmates, b));
        if let Some(w) = worst.filter(|w| n >= 3 && !std::ptr::eq(*w, b)) {
            out.push(pair_award(AwardKind::OilAndWater, w));
        }
    }

    // --- Extras condicionais (só entram quando o grupo realmente ativa o perfil) ---
    if let (Some(lo), Some(hi)) = (pick(&contrarian, false), pick(&contrarian, true)) {
        if lo.0 != hi.0 && lo.1 <= 0.65 && hi.1 - lo.1 >= 0.25 {
            out.push(award(AwardKind::CrowdPleaser, lo.0, lo.1));
        }
    }
    if let (Some(lo), Some(hi)) = (pick(&underground, false), pick(&underground, true)) {
        if hi.0 != lo.0 && hi.1 >= 100_000.0 && hi.1 >= lo.1 * 1.8 {
            out.push(award(AwardKind::Mainstream, hi.0, hi.1));
        }
    }
    if let (Some(lo), Some(hi)) = (pick(&marathon, false), pick(&marathon, true)) {
        if lo.0 != hi.0 && lo.1 <= 108.0 && hi.1 - lo.1 >= 10.0 {
            out.push(award(AwardKind::SpeedRunner, lo.0, lo.1));
        }
    }
    if let (Some(oldest), Some(newest)) = (pick(&avg_year, false), pick(&avg_year, true)) {
        if newest.0 != oldest.0 && newest.1 >= 2010.0 && newest.1 - oldest.1 >= 4.0 {
            out.push(award(AwardKind::FreshReleases, newest.0, newest.1));
        }
    }
    if let (Some(lo), Some(hi)) = (pick(&watchlist_sizes, false), pick(&watchlist_sizes, true)) {
        if hi.1 >= 25.0 && hi.1 > lo.1 {
            out.push(award(AwardKind::Procrastinator, hi.0, hi.1));
        }
    }
    if let (Some(lo), Some(hi)) = (pick(&like_rates, false), pick(&like_rates, true)) {
        if hi.1 >= 20.0 && liked_counts[hi.0] >= 5 && hi.1 - lo.1 >= 8.0 {
            out.push(award(AwardKind::HeartMachine, hi.0, hi.1));
        }
    }
    if let (Some(lo), Some(hi)) = (pick(&five_star_rates, false), pick(&five_star_rates, true)) {
        if hi.1 >= 15.0 && hi.1 - lo.1 >= 5.0 {
            out.push(award(AwardKind::FiveStarFan, hi.0, hi.1));
        }
    }
    if let Some((i, count, dir)) = top_director
        .into_iter()
        .reduce(|best, x| if x.1 > best.1 { x } else { best })
    {
        if count >= 4 {
            out.push(award_labeled(AwardKind::DirectorFan, i, count as f64, dir));
        }
    }
    if let Some((i, pct, genre)) = top_genre
        .into_iter()
        .reduce(|best, x| if x.1 > best.1 { x } else { best })
    {
        if pct >= 35.0 {
            out.push(award_labeled(AwardKind::GenreLoyalist, i, pct, genre));
        }
    }

    out
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairStat {
    pub a: i64,
    pub b: i64,
    pub shared_watched: usize,
    /// shared / união, 0..1
    pub jaccard: f64,
    pub shared_watchlist: usize,
    /// similaridade de cosseno dos gêneros, 0..1 (None se faltam detalhes)
    pub genre_similarity: Option<f64>,
    /// diferença média de nota nos filmes em comum
    pub avg_rating_diff: Option<f64>,
    /// MÉTRICA PRINCIPAL: quanto as duas pessoas combinam, 0..100 (ver `match_percent`)
    pub match_pct: f64,
    pub match_parts: MatchParts,
}

/// Componentes do match, cada um em 0..100 (None = sem dados suficientes para calcular).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchParts {
    /// concordância de notas nos filmes que as duas avaliaram
    pub ratings: Option<f64>,
    /// semelhança dos gêneros preferidos
    pub genres: Option<f64>,
    /// semelhança dos diretores preferidos
    pub directors: Option<f64>,
    /// parcela do menor histórico que a outra pessoa também assistiu
    pub overlap: f64,
}

// Pesos do match. Componentes sem dados saem da conta e os demais são reponderados.
const W_RATINGS: f64 = 0.35;
const W_GENRES: f64 = 0.30;
const W_OVERLAP: f64 = 0.20;
const W_DIRECTORS: f64 = 0.15;

fn pct(x: f64) -> f64 {
    (x.clamp(0.0, 1.0) * 100.0).round()
}

/// Calcula os componentes do match entre duas pessoas.
///  - notas: 1 − (diferença média / 2,5★), puxada para 50% quando há poucos filmes avaliados em comum;
///  - gêneros: similaridade de cosseno de 0,6 (=0%) a 1,0 (=100%), pois quase todo mundo vê um pouco de tudo;
///  - diretores: similaridade de cosseno, 0,5 já vale 100% (diretores se repetem pouco);
///  - sobreposição: filmes em comum ÷ menor histórico, 50% já vale 100%.
fn match_parts(
    diffs: &[f64],
    genre_cos: Option<f64>,
    director_cos: Option<f64>,
    shared: usize,
    smaller_library: usize,
) -> MatchParts {
    const PRIOR: f64 = 5.0; // "filmes imaginários" a 50% para não confiar em poucas notas
    let ratings = (!diffs.is_empty()).then(|| {
        let n = diffs.len() as f64;
        let mean = diffs.iter().sum::<f64>() / n;
        let agreement = (1.0 - mean / 2.5).clamp(0.0, 1.0);
        pct((n * agreement + PRIOR * 0.5) / (n + PRIOR))
    });
    let overlap = if smaller_library == 0 { 0.0 } else { pct(shared as f64 / smaller_library as f64 / 0.5) };
    MatchParts {
        ratings,
        genres: genre_cos.map(|c| pct((c - 0.6) / 0.4)),
        directors: director_cos.map(|c| pct(c / 0.5)),
        overlap,
    }
}

/// Média ponderada dos componentes disponíveis, 0..100.
pub fn match_percent(p: &MatchParts) -> f64 {
    let items = [
        (p.ratings, W_RATINGS),
        (p.genres, W_GENRES),
        (Some(p.overlap), W_OVERLAP),
        (p.directors, W_DIRECTORS),
    ];
    let (sum, w) = items.iter().filter_map(|(v, w)| v.map(|v| (v * w, *w))).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
    if w > 0.0 { (sum / w).round() } else { 0.0 }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overlap {
    pub film: FilmBrief,
    pub count: usize,
    pub members: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupGenre {
    pub name: String,
    /// fatia do gosto de cada membro (mesma ordem de `profiles`)
    pub shares: Vec<f64>,
    pub mean: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Disagreement {
    pub film: FilmBrief,
    pub ratings: Vec<MemberRating>,
    pub spread: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberRating {
    pub name: String,
    pub rating: f64,
}

/// Tamanho das listas devolvidas.
const OVERLAP_LIMIT: usize = 100;
const GROUP_GENRES_LIMIT: usize = 12;
const DISAGREEMENTS_LIMIT: usize = 15;
/// diferença máxima de nota (estrelas) para contar como concordância
const MAX_AGREE_SPREAD: f64 = 0.5;
/// Diferença mínima de nota (em estrelas) para contar como divergência.
const MIN_SPREAD: f64 = 1.0;

fn sort_overlaps(list: &mut Vec<Overlap>) {
    list.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| b.film.avg_rating.unwrap_or(f64::MIN).total_cmp(&a.film.avg_rating.unwrap_or(f64::MIN)))
            .then_with(|| a.film.title.cmp(&b.film.title))
    });
    list.truncate(OVERLAP_LIMIT);
}

fn overlaps(ds: &Dataset, sets: &[HashSet<i64>], min_members: usize) -> Vec<Overlap> {
    let mut count: HashMap<i64, Vec<usize>> = HashMap::new();
    for (i, set) in sets.iter().enumerate() {
        for fid in set {
            count.entry(*fid).or_default().push(i);
        }
    }
    let mut out: Vec<Overlap> = count
        .into_iter()
        .filter(|(_, m)| m.len() >= min_members)
        .filter_map(|(fid, m)| {
            let film = ds.films.get(&fid)?;
            Some(Overlap {
                film: film.into(),
                count: m.len(),
                members: m.iter().map(|i| ds.profiles[*i].name.clone()).collect(),
            })
        })
        .collect();
    sort_overlaps(&mut out);
    out
}

pub fn compare(conn: &Connection, ids: &[i64]) -> rusqlite::Result<Comparison> {
    Ok(compare_dataset(&load(conn, ids)?))
}

/// Mesma coisa, a partir de dados já carregados (para reaproveitar a carga com o recomendador).
pub fn compare_dataset(ds: &Dataset) -> Comparison {
    let n = ds.profiles.len();

    // por membro: filme → nota (assistidos) e conjunto da watchlist
    let mut watched: Vec<HashMap<i64, Option<f64>>> = vec![HashMap::new(); n];
    let mut wishlist: Vec<HashSet<i64>> = vec![HashSet::new(); n];
    for l in &ds.links {
        let Some(i) = ds.member_index(l.profile_id) else { continue };
        match l.status {
            Status::Watched => {
                watched[i].insert(l.film_id, l.rating);
            }
            Status::Watchlist => {
                wishlist[i].insert(l.film_id);
            }
        }
    }
    // quem já assistiu não "quer ver" mais
    let pending: Vec<HashSet<i64>> = (0..n)
        .map(|i| wishlist[i].iter().filter(|f| !watched[i].contains_key(f)).cloned().collect())
        .collect();

    let shares: Vec<HashMap<String, f64>> =
        ds.profiles.iter().map(|p| genre_shares(ds, p.id, true)).collect();
    let dir_aff: Vec<HashMap<String, f64>> =
        ds.profiles.iter().map(|p| director_affinity(ds, p.id, true)).collect();

    let mut pairs = Vec::new();
    for i in 0..n {
        for j in (i + 1)..n {
            let shared: Vec<i64> = watched[i].keys().filter(|f| watched[j].contains_key(f)).cloned().collect();
            let union = watched[i].len() + watched[j].len() - shared.len();
            let diffs: Vec<f64> = shared
                .iter()
                .filter_map(|f| match (watched[i][f], watched[j][f]) {
                    (Some(x), Some(y)) => Some((x - y).abs()),
                    _ => None,
                })
                .collect();
            let genre_cos = cosine(&shares[i], &shares[j]);
            let smaller_library = watched[i].len().min(watched[j].len());
            let parts = match_parts(&diffs, genre_cos, cosine(&dir_aff[i], &dir_aff[j]), shared.len(), smaller_library);
            pairs.push(PairStat {
                match_pct: match_percent(&parts),
                match_parts: parts,
                a: ds.profiles[i].id,
                b: ds.profiles[j].id,
                shared_watched: shared.len(),
                jaccard: if union > 0 { shared.len() as f64 / union as f64 } else { 0.0 },
                shared_watchlist: pending[i].intersection(&pending[j]).count(),
                genre_similarity: genre_cos,
                avg_rating_diff: (!diffs.is_empty()).then(|| diffs.iter().sum::<f64>() / diffs.len() as f64),
            });
        }
    }

    let watched_sets: Vec<HashSet<i64>> = watched.iter().map(|m| m.keys().cloned().collect()).collect();
    let watched_by_all = if n >= 2 {
        watched_sets[0].iter().filter(|f| watched_sets.iter().all(|s| s.contains(f))).count()
    } else {
        0
    };

    // gêneros do grupo
    let mut names: HashSet<&String> = HashSet::new();
    for s in &shares {
        names.extend(s.keys());
    }
    let mut group_genres: Vec<GroupGenre> = names
        .into_iter()
        .map(|g| {
            let v: Vec<f64> = shares.iter().map(|s| s.get(g).copied().unwrap_or(0.0)).collect();
            let mean = if n > 0 { v.iter().sum::<f64>() / n as f64 } else { 0.0 };
            GroupGenre { name: g.clone(), shares: v, mean }
        })
        .collect();
    group_genres.sort_by(|a, b| b.mean.total_cmp(&a.mean).then_with(|| a.name.cmp(&b.name)));
    group_genres.truncate(GROUP_GENRES_LIMIT);

    // maiores divergências (e concordâncias) de nota
    let mut disagreements: Vec<Disagreement> = Vec::new();
    let mut agreements: Vec<Disagreement> = Vec::new();
    for (fid, film) in &ds.films {
        let ratings: Vec<MemberRating> = (0..n)
            .filter_map(|i| {
                watched[i].get(fid).copied().flatten().map(|r| MemberRating { name: ds.profiles[i].name.clone(), rating: r })
            })
            .collect();
        if ratings.len() < 2 {
            continue;
        }
        let max = ratings.iter().map(|r| r.rating).fold(f64::MIN, f64::max);
        let min = ratings.iter().map(|r| r.rating).fold(f64::MAX, f64::min);
        if max - min >= MIN_SPREAD {
            disagreements.push(Disagreement { film: film.into(), ratings, spread: max - min });
        } else if max - min <= MAX_AGREE_SPREAD {
            agreements.push(Disagreement { film: film.into(), ratings, spread: max - min });
        }
    }
    disagreements.sort_by(|a, b| b.spread.total_cmp(&a.spread).then_with(|| a.film.title.cmp(&b.film.title)));
    disagreements.truncate(DISAGREEMENTS_LIMIT);
    // mais gente concordando primeiro; depois a menor diferença e a nota mais alta
    let mean = |d: &Disagreement| d.ratings.iter().map(|r| r.rating).sum::<f64>() / d.ratings.len() as f64;
    agreements.sort_by(|a, b| {
        b.ratings
            .len()
            .cmp(&a.ratings.len())
            .then_with(|| a.spread.total_cmp(&b.spread))
            .then_with(|| mean(b).total_cmp(&mean(a)))
            .then_with(|| a.film.title.cmp(&b.film.title))
    });
    agreements.truncate(DISAGREEMENTS_LIMIT);

    let awards = awards(ds, &watched, &pending, &pairs);
    let group_match = (!pairs.is_empty()).then(|| (pairs.iter().map(|p| p.match_pct).sum::<f64>() / pairs.len() as f64).round());

    Comparison {
        group_match,
        watched_overlap: overlaps(ds, &watched_sets, 2),
        watchlist_overlap: overlaps(ds, &pending, 2),
        profiles: ds.profiles.clone(),
        pairs,
        watched_by_all,
        group_genres,
        disagreements,
        agreements,
        awards,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::testutil::*;
    use crate::db;

    #[test]
    fn compare_three_profiles() {
        let conn = db::open_in_memory().unwrap();
        let (ana, bia, caio) = (profile(&conn, "ana"), profile(&conn, "bia"), profile(&conn, "caio"));
        let f1 = film(&conn, "f1", 2000, &["Drama"], &[], 4.0);
        let f2 = film(&conn, "f2", 2001, &["Horror"], &[], 3.5);
        let f3 = film(&conn, "f3", 2002, &["Drama"], &[], 3.0);
        let f4 = film(&conn, "f4", 2003, &["Comedy"], &[], 3.0);

        watched(&conn, ana, f1, Some(5.0));
        watched(&conn, bia, f1, Some(2.0)); // divergência de 3 estrelas
        watched(&conn, caio, f1, Some(4.0));
        watched(&conn, ana, f2, Some(3.0));
        watched(&conn, bia, f2, Some(3.0));
        watchlist(&conn, ana, f3);
        watchlist(&conn, bia, f3);
        watchlist(&conn, caio, f3);
        watchlist(&conn, caio, f4);
        watchlist(&conn, ana, f4);
        watched(&conn, ana, f4, None); // ana já viu f4 → não conta como "quer ver"

        let c = compare(&conn, &[ana, bia, caio]).unwrap();
        assert_eq!(c.profiles.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), vec!["ana", "bia", "caio"]);
        assert_eq!(c.pairs.len(), 3);

        let ab = c.pairs.iter().find(|p| p.a == ana && p.b == bia).unwrap();
        assert_eq!(ab.shared_watched, 2);
        assert_eq!(ab.shared_watchlist, 1); // f3
        assert!((ab.avg_rating_diff.unwrap() - 1.5).abs() < 1e-9); // (|5-2| + |3-3|) / 2
        assert!(ab.genre_similarity.unwrap() > 0.0);

        assert_eq!(c.watched_by_all, 1);
        assert_eq!(c.watched_overlap[0].film.slug, "f1");
        assert_eq!(c.watched_overlap[0].count, 3);
        assert_eq!(c.watchlist_overlap[0].film.slug, "f3");
        assert_eq!(c.watchlist_overlap[0].count, 3);
        assert!(c.watchlist_overlap.iter().all(|o| o.film.slug != "f4")); // só caio quer f4

        assert_eq!(c.disagreements.len(), 1);
        assert_eq!(c.disagreements[0].film.slug, "f1");
        assert_eq!(c.disagreements[0].spread, 3.0);
        assert!(c.agreements.iter().all(|a| a.spread <= MAX_AGREE_SPREAD && a.ratings.len() >= 2));
        assert!(!c.agreements.iter().any(|a| a.film.slug == "f1"));
        assert!(!c.group_genres.is_empty());
    }

    #[test]
    fn match_is_high_for_twins_and_low_for_strangers() {
        let conn = db::open_in_memory().unwrap();
        let (ana, bia, caio) = (profile(&conn, "ana"), profile(&conn, "bia"), profile(&conn, "caio"));
        let drama: Vec<i64> = (0..12).map(|i| film(&conn, &format!("d{i}"), 2000 + i, &["Drama"], &["Kore-eda"], 4.0)).collect();
        let horror: Vec<i64> = (0..12).map(|i| film(&conn, &format!("h{i}"), 1980 + i, &["Horror"], &["Carpenter"], 3.5)).collect();
        for f in &drama {
            watched(&conn, ana, *f, Some(4.0));
            watched(&conn, bia, *f, Some(4.0)); // gêmea: mesmos filmes, mesmas notas
        }
        for f in &horror {
            watched(&conn, caio, *f, Some(2.0)); // outro universo
        }
        let c = compare(&conn, &[ana, bia, caio]).unwrap();
        let get = |x, y| c.pairs.iter().find(|p| p.a == x && p.b == y).unwrap();
        let twins = get(ana, bia);
        let strangers = get(ana, caio);
        assert!(twins.match_pct >= 90.0, "{}", twins.match_pct);
        assert!(strangers.match_pct <= 10.0, "{}", strangers.match_pct);
        assert_eq!(strangers.match_parts.overlap, 0.0);
        assert!(strangers.match_parts.ratings.is_none()); // nenhum filme avaliado em comum
        let avg = ((twins.match_pct + strangers.match_pct + get(bia, caio).match_pct) / 3.0).round();
        assert_eq!(c.group_match, Some(avg));
    }

    #[test]
    fn few_shared_ratings_are_not_overtrusted() {
        // uma única nota igual não pode valer 100%
        let one = match_parts(&[0.0], None, None, 1, 100);
        assert!(one.ratings.unwrap() < 70.0);
        let many = match_parts(&[0.0; 40], None, None, 40, 100);
        assert!(many.ratings.unwrap() > 90.0);
        // sem nenhum dado além da sobreposição, o match é só a sobreposição
        assert_eq!(match_percent(&MatchParts { ratings: None, genres: None, directors: None, overlap: 40.0 }), 40.0);
    }

    #[test]
    fn single_profile_has_no_overlap() {
        let conn = db::open_in_memory().unwrap();
        let ana = profile(&conn, "ana");
        let f = film(&conn, "f", 2000, &["Drama"], &[], 4.0);
        watched(&conn, ana, f, None);
        let c = compare(&conn, &[ana]).unwrap();
        assert!(c.pairs.is_empty() && c.watched_overlap.is_empty());
        assert_eq!(c.watched_by_all, 0);
    }

    #[test]
    fn awards_need_enough_data_and_pick_extremes() {
        let conn = db::open_in_memory().unwrap();
        let (ana, bia, caio) = (profile(&conn, "ana"), profile(&conn, "bia"), profile(&conn, "caio"));
        for k in 0..6 {
            let f = film(&conn, &format!("f{k}"), 2000 + k, &["Drama"], &[], 3.5);
            conn.execute("UPDATE film SET runtime = ?1, rating_count = ?2 WHERE id = ?3", rusqlite::params![90 + k * 10, 1000 * (k + 1), f])
                .unwrap();
            watched(&conn, ana, f, Some(1.5)); // ácida e do contra
            watched(&conn, bia, f, Some(4.0));
            if k < 3 {
                watched(&conn, caio, f, Some(5.0)); // poucos filmes: não concorre aos selos individuais
            }
        }
        let c = compare(&conn, &[ana, bia, caio]).unwrap();
        let get = |k: AwardKind| c.awards.iter().find(|a| a.kind == k).cloned();
        assert_eq!(get(AwardKind::HarshCritic).unwrap().profile_ids, vec![ana]);
        assert_eq!(get(AwardKind::Generous).unwrap().profile_ids, vec![bia]);
        assert_eq!(get(AwardKind::Contrarian).unwrap().profile_ids, vec![ana]);
        assert!((get(AwardKind::Contrarian).unwrap().value - 2.0).abs() < 1e-9);
        assert!(get(AwardKind::Marathoner).is_some());
        assert_eq!(get(AwardKind::Soulmates).unwrap().profile_ids.len(), 2);
        assert!(get(AwardKind::OilAndWater).is_some());

        // só 2 pessoas: sem "Água e Óleo"; 1 pessoa: nenhum selo
        let two = compare(&conn, &[ana, bia]).unwrap();
        assert!(two.awards.iter().all(|a| a.kind != AwardKind::OilAndWater));
        assert!(compare(&conn, &[ana]).unwrap().awards.is_empty());
    }

    #[test]
    fn conditional_extra_awards_fire_only_when_thresholds_met() {
        let conn = db::open_in_memory().unwrap();
        let (ana, bia) = (profile(&conn, "ana"), profile(&conn, "bia"));
        for k in 0..10 {
            let f = film(&conn, &format!("old{k}"), 1970 + k, &["Horror", "Drama"], &["Carpenter"], 3.5);
            conn.execute("UPDATE film SET runtime = 95, rating_count = 15000 WHERE id = ?1", rusqlite::params![f]).unwrap();
            watched(&conn, ana, f, Some(5.0));
        }
        for k in 0..12 {
            let f = film(&conn, &format!("new{k}"), 2018 + (k % 5), &["Action"], &["Nolan"], 3.5);
            conn.execute("UPDATE film SET runtime = 140, rating_count = 400000 WHERE id = ?1", rusqlite::params![f]).unwrap();
            watched(&conn, bia, f, Some(3.5));
        }
        for k in 0..30 {
            let f = film(&conn, &format!("wl{k}"), 2020, &["Drama"], &[], 3.5);
            watchlist(&conn, ana, f);
        }
        let c = compare(&conn, &[ana, bia]).unwrap();
        let get = |k: AwardKind| c.awards.iter().find(|a| a.kind == k).cloned();
        assert_eq!(get(AwardKind::Cinephile).unwrap().profile_ids, vec![bia]);
        assert_eq!(get(AwardKind::CrowdPleaser).unwrap().profile_ids, vec![bia]);
        assert_eq!(get(AwardKind::Mainstream).unwrap().profile_ids, vec![bia]);
        assert_eq!(get(AwardKind::SpeedRunner).unwrap().profile_ids, vec![ana]);
        assert_eq!(get(AwardKind::TimeTraveler).unwrap().profile_ids, vec![ana]);
        assert_eq!(get(AwardKind::FreshReleases).unwrap().profile_ids, vec![bia]);
        assert_eq!(get(AwardKind::Procrastinator).unwrap().profile_ids, vec![ana]);
        assert_eq!(get(AwardKind::FiveStarFan).unwrap().profile_ids, vec![ana]);
        let df = get(AwardKind::DirectorFan).unwrap();
        assert_eq!(df.profile_ids, vec![bia]);
        assert_eq!(df.label.as_deref(), Some("Nolan"));
        let gl = get(AwardKind::GenreLoyalist).unwrap();
        assert_eq!(gl.label.as_deref(), Some("Horror"));
    }
}
