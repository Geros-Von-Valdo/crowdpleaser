//! Dados oficiais do IMDb (arquivos TSV gratuitos, https://datasets.imdbws.com — uso pessoal/não comercial).
//! Trazem gêneros, duração, ano, nota, votos e diretores. NÃO trazem pôster, país nem idioma.
//!
//! Os arquivos são enormes (milhões de linhas), então tudo é lido em *streaming*, linha a linha,
//! guardando só o que bate com os filmes dos seus perfis.

use flate2::read::GzDecoder;
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{self, BufRead, BufReader, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use unicode_normalization::UnicodeNormalization;

const BASE: &str = "https://datasets.imdbws.com";
pub const FILES: [&str; 4] = [
    "title.basics.tsv.gz",
    "title.ratings.tsv.gz",
    "title.crew.tsv.gz",
    "name.basics.tsv.gz",
];
/// Os arquivos ficam guardados para sempre na pasta de dados do app. Só são baixados de novo
/// se faltarem, ou quando sobram filmes sem correspondência e os arquivos têm mais de 7 dias
/// (filmes lançados depois do último download).
pub const STALE_AFTER: Duration = Duration::from_secs(7 * 24 * 3600);

/// Tipos que o Letterboxd trata como "filme".
const TYPES: [&str; 7] = ["movie", "tvMovie", "short", "video", "tvSpecial", "tvMiniSeries", "tvShort"];

/// Dados de um filme vindos dos TSV.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FilmDetails {
    pub imdb_id: Option<String>,
    pub year: Option<i32>,
    /// minutos
    pub runtime: Option<i32>,
    /// nota do IMDb convertida para 0–5 (nota ÷ 2), mesma escala das notas do Letterboxd
    pub avg_rating: Option<f64>,
    pub rating_count: Option<i64>,
    pub genres: Vec<String>,
    pub directors: Vec<String>,
}

// ---------------------------------------------------------------------------
// Download
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Download {
    pub file: &'static str,
    /// 1-based
    pub index: usize,
    pub count: usize,
    pub done: u64,
    pub total: Option<u64>,
}

/// Garante os 4 arquivos em `dir`: baixa os que faltam; com `force`, baixa todos de novo.
pub async fn ensure_files<F>(dir: &Path, cancel: &AtomicBool, force: bool, on_progress: &F) -> Result<(), String>
where
    F: Fn(Download) + Sync,
{
    let client = reqwest::Client::builder()
        .user_agent("LetterboxAnalyzer/0.1 (projeto pessoal)")
        .connect_timeout(Duration::from_secs(30))
        .timeout(Duration::from_secs(2 * 3600))
        .build()
        .map_err(|e| e.to_string())?;

    for (i, name) in FILES.iter().enumerate() {
        let (index, count) = (i + 1, FILES.len());
        let path = dir.join(name);

        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        if size > 0 && !force {
            on_progress(Download { file: name, index, count, done: size, total: Some(size) });
            continue;
        }

        let url = format!("{BASE}/{name}");
        let mut resp = client.get(&url).send().await.map_err(|e| format!("Erro ao baixar {name}: {}", e.without_url()))?;
        if !resp.status().is_success() {
            return Err(format!("Erro ao baixar {name}: HTTP {}", resp.status().as_u16()));
        }
        let total = resp.content_length();

        let part = dir.join(format!("{name}.part"));
        let mut file = File::create(&part).map_err(|e| e.to_string())?;
        let (mut done, mut last_emit) = (0u64, 0u64);
        while let Some(chunk) = resp.chunk().await.map_err(|e| format!("Erro ao baixar {name}: {}", e.without_url()))? {
            if cancel.load(Ordering::SeqCst) {
                drop(file);
                let _ = std::fs::remove_file(&part);
                return Err("cancelado".into());
            }
            file.write_all(&chunk).map_err(|e| e.to_string())?;
            done += chunk.len() as u64;
            if done - last_emit >= 1_000_000 {
                last_emit = done;
                on_progress(Download { file: name, index, count, done, total });
            }
        }
        file.flush().map_err(|e| e.to_string())?;
        drop(file);
        std::fs::rename(&part, &path).map_err(|e| e.to_string())?;
        on_progress(Download { file: name, index, count, done, total });
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Cache em disco
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheFile {
    pub name: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheInfo {
    pub files: Vec<CacheFile>,
    /// os 4 arquivos existem
    pub complete: bool,
    pub total_bytes: u64,
    /// idade do arquivo mais antigo, em dias
    pub age_days: Option<u64>,
}

pub fn cache_info(dir: &Path) -> CacheInfo {
    let mut files = Vec::new();
    let mut oldest: Option<Duration> = None;
    for name in FILES {
        let Ok(meta) = std::fs::metadata(dir.join(name)) else { continue };
        if meta.len() == 0 {
            continue;
        }
        if let Some(age) = meta.modified().ok().and_then(|t| t.elapsed().ok()) {
            oldest = Some(oldest.map_or(age, |o| o.max(age)));
        }
        files.push(CacheFile { name: name.to_string(), bytes: meta.len() });
    }
    CacheInfo {
        complete: files.len() == FILES.len(),
        total_bytes: files.iter().map(|f| f.bytes).sum(),
        age_days: oldest.map(|a| a.as_secs() / 86_400),
        files,
    }
}

/// Os arquivos têm mais de `STALE_AFTER`?
pub fn is_stale(dir: &Path) -> bool {
    cache_info(dir).age_days.is_some_and(|d| d * 86_400 >= STALE_AFTER.as_secs())
}

pub fn clear_cache(dir: &Path) -> io::Result<()> {
    for name in FILES {
        for file in [dir.join(name), dir.join(format!("{name}.part"))] {
            match std::fs::remove_file(&file) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Casamento dos filmes (título + ano)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Want {
    pub film_id: i64,
    pub title: String,
    pub year: Option<i32>,
}

#[derive(Debug)]
pub struct Matched {
    pub film_id: i64,
    pub details: FilmDetails,
}

/// "Amélie" e "Amelie", "Tom & Jerry" e "Tom and Jerry" → mesma chave.
pub fn normalize(s: &str) -> String {
    let t = s.replace('&', " and ");
    t.nfd().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

fn null(s: &str) -> Option<&str> {
    (s != "\\N").then_some(s)
}

#[derive(Debug, Clone)]
struct Cand {
    tconst: String,
    start_year: Option<i32>,
    runtime: Option<i32>,
    genres: Vec<String>,
    exact_year: bool,
}

/// Conta os bytes (comprimidos) lidos do arquivo, para informar o progresso.
struct Counting<R> {
    inner: R,
    n: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

impl<R: io::Read> io::Read for Counting<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let k = self.inner.read(buf)?;
        self.n.fetch_add(k as u64, Ordering::Relaxed);
        Ok(k)
    }
}

fn open_tsv(path: &Path) -> io::Result<(BufReader<GzDecoder<Counting<File>>>, std::sync::Arc<std::sync::atomic::AtomicU64>, u64)> {
    let file = File::open(path)?;
    let total = file.metadata().map(|m| m.len()).unwrap_or(0);
    let n = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let reader = BufReader::new(GzDecoder::new(Counting { inner: file, n: n.clone() }));
    Ok((reader, n, total))
}

/// Linhas entre duas notificações de progresso.
const PROGRESS_EVERY: usize = 100_000;

/// Lê um .tsv.gz linha a linha (pula o cabeçalho) e chama `f` com os campos.
/// `f` devolve `false` para parar mais cedo.
/// `progress(bytes_lidos, bytes_totais)` é chamado a cada `PROGRESS_EVERY` linhas.
fn for_each_row(path: &Path, progress: &dyn Fn(u64, u64), mut f: impl FnMut(&[&str]) -> bool) -> io::Result<()> {
    let (reader, counter, total) = open_tsv(path)?;
    progress(0, total);
    for (n, line) in reader.lines().enumerate() {
        let line = line?;
        if n % PROGRESS_EVERY == 0 {
            progress(counter.load(Ordering::Relaxed), total);
        }
        if n == 0 {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if !f(&fields) {
            break;
        }
    }
    progress(total, total);
    Ok(())
}

/// Casa cada filme com um `tconst` do IMDb e monta os detalhes.
/// `on_progress(fase, bytes_lidos, bytes_totais)`; fases: "basics", "ratings", "crew", "names".
pub fn match_films(dir: &Path, wants: &[Want], on_progress: &dyn Fn(&str, u64, u64)) -> io::Result<Vec<Matched>> {
    // 1) basics: candidatos por título (primário ou original) + ano ±1
    let phase = |name: &'static str| move |done: u64, total: u64| on_progress(name, done, total);
    let mut index: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, w) in wants.iter().enumerate() {
        index.entry(normalize(&w.title)).or_default().push(i);
    }
    let mut cands: Vec<Vec<Cand>> = vec![Vec::new(); wants.len()];
    for_each_row(&dir.join(FILES[0]), &phase("basics"), |f| {
        if f.len() < 9 || !TYPES.contains(&f[1]) {
            return true;
        }
        let mut hit: Vec<usize> = Vec::new();
        for title in [f[2], f[3]] {
            if let Some(ix) = index.get(&normalize(title)) {
                for i in ix {
                    if !hit.contains(i) {
                        hit.push(*i);
                    }
                }
            }
        }
        if hit.is_empty() {
            return true;
        }
        let start_year = null(f[5]).and_then(|y| y.parse::<i32>().ok());
        for i in hit {
            let (ok, exact_year) = match (wants[i].year, start_year) {
                (Some(a), Some(b)) => ((a - b).abs() <= 1, a == b),
                (None, _) => (true, false),
                (Some(_), None) => (false, false),
            };
            if ok {
                cands[i].push(Cand {
                    tconst: f[0].to_string(),
                    start_year,
                    runtime: null(f[7]).and_then(|r| r.parse().ok()),
                    genres: null(f[8]).map(|g| g.split(',').map(str::to_string).collect()).unwrap_or_default(),
                    exact_year,
                });
            }
        }
        true
    })?;

    // 2) ratings: nota e votos (os votos desempatam homônimos)
    let wanted: HashSet<&str> = cands.iter().flatten().map(|c| c.tconst.as_str()).collect();
    let mut ratings: HashMap<String, (f64, i64)> = HashMap::new();
    for_each_row(&dir.join(FILES[1]), &phase("ratings"), |f| {
        if f.len() >= 3 && wanted.contains(f[0]) {
            if let (Ok(r), Ok(v)) = (f[1].parse::<f64>(), f[2].parse::<i64>()) {
                ratings.insert(f[0].to_string(), (r, v));
            }
        }
        true
    })?;

    // melhor candidato por filme: ano exato primeiro, depois mais votos
    let votes = |c: &Cand| ratings.get(&c.tconst).map(|r| r.1).unwrap_or(0);
    let chosen: Vec<Option<&Cand>> = cands
        .iter()
        .map(|list| list.iter().max_by_key(|c| (c.exact_year, votes(c))))
        .collect();

    // 3) crew: diretores (nconst)
    let chosen_ids: HashSet<&str> = chosen.iter().flatten().map(|c| c.tconst.as_str()).collect();
    let mut crew: HashMap<String, Vec<String>> = HashMap::new();
    for_each_row(&dir.join(FILES[2]), &phase("crew"), |f| {
        if f.len() >= 2 && chosen_ids.contains(f[0]) {
            let dirs = null(f[1]).map(|d| d.split(',').map(str::to_string).collect()).unwrap_or_default();
            crew.insert(f[0].to_string(), dirs);
        }
        true
    })?;

    // 4) names: nconst → nome
    let needed: HashSet<&str> = crew.values().flatten().map(String::as_str).collect();
    let mut names: HashMap<String, String> = HashMap::new();
    if !needed.is_empty() {
        for_each_row(&dir.join(FILES[3]), &phase("names"), |f| {
            if f.len() >= 2 && needed.contains(f[0]) {
                names.insert(f[0].to_string(), f[1].to_string());
            }
            names.len() < needed.len() // achou todos: não precisa ler o resto
        })?;
    }

    let mut out = Vec::new();
    for (want, cand) in wants.iter().zip(chosen) {
        let Some(c) = cand else { continue };
        let rating = ratings.get(&c.tconst);
        let directors = crew
            .get(&c.tconst)
            .map(|ids| ids.iter().filter_map(|id| names.get(id).cloned()).collect())
            .unwrap_or_default();
        out.push(Matched {
            film_id: want.film_id,
            details: FilmDetails {
                imdb_id: Some(c.tconst.clone()),
                year: c.start_year,
                runtime: c.runtime,
                avg_rating: rating.map(|r| r.0 / 2.0), // IMDb 0–10 → 0–5
                rating_count: rating.map(|r| r.1),
                genres: c.genres.clone(),
                directors,
                ..Default::default()
            },
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{write::GzEncoder, Compression};

    fn write_gz(dir: &Path, name: &str, rows: &[&str]) {
        let mut enc = GzEncoder::new(File::create(dir.join(name)).unwrap(), Compression::fast());
        for r in rows {
            writeln!(enc, "{r}").unwrap();
        }
        enc.finish().unwrap();
    }

    fn fixture_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("lb-imdb-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        write_gz(&dir, FILES[0], &[
            "tconst\ttitleType\tprimaryTitle\toriginalTitle\tisAdult\tstartYear\tendYear\truntimeMinutes\tgenres",
            "tt0137523\tmovie\tFight Club\tFight Club\t0\t1999\t\\N\t139\tDrama",
            "tt9999991\tshort\tFight Club\tFight Club\t0\t1999\t\\N\t10\tComedy",
            "tt9999992\ttvEpisode\tFight Club\tFight Club\t0\t1999\t\\N\t45\tDrama",
            "tt0211915\tmovie\tAmelie\tLe fabuleux destin d'Amélie Poulain\t0\t2001\t\\N\t122\tComedy,Romance",
            "tt0110912\tmovie\tPulp Fiction\tPulp Fiction\t0\t1994\t\\N\t154\tCrime,Drama",
            "tt0000001\tmovie\tTom & Jerry\tTom & Jerry\t0\t2021\t\\N\t\\N\t\\N",
        ]);
        write_gz(&dir, FILES[1], &[
            "tconst\taverageRating\tnumVotes",
            "tt0137523\t8.8\t2300000",
            "tt9999991\t5.0\t12",
            "tt0211915\t8.3\t800000",
            "tt0110912\t8.9\t2200000",
        ]);
        write_gz(&dir, FILES[2], &[
            "tconst\tdirectors\twriters",
            "tt0137523\tnm0000399\tnm0657333",
            "tt0211915\tnm0000466\t\\N",
            "tt0110912\tnm0000233,nm0000999\t\\N",
        ]);
        write_gz(&dir, FILES[3], &[
            "nconst\tprimaryName\tbirthYear\tdeathYear\tprimaryProfession\tknownForTitles",
            "nm0000399\tDavid Fincher\t1962\t\\N\tdirector\ttt0137523",
            "nm0000466\tJean-Pierre Jeunet\t1953\t\\N\tdirector\ttt0211915",
            "nm0000233\tQuentin Tarantino\t1963\t\\N\tdirector\ttt0110912",
            "nm0000999\tSegundo Diretor\t1960\t\\N\tdirector\t\\N",
            "nm0657333\tChuck Palahniuk\t1962\t\\N\twriter\t\\N",
        ]);
        dir
    }

    fn want(id: i64, title: &str, year: Option<i32>) -> Want {
        Want { film_id: id, title: title.into(), year }
    }

    #[test]
    fn normalize_folds_accents_case_and_ampersand() {
        assert_eq!(normalize("Amélie"), normalize("AMELIE"));
        assert_eq!(normalize("Tom & Jerry"), normalize("Tom and Jerry"));
        assert_eq!(normalize("Mr. Nobody!"), "mrnobody");
        assert_ne!(normalize("Alien"), normalize("Aliens"));
    }

    #[test]
    fn matches_titles_years_and_picks_most_voted() {
        let dir = fixture_dir("a");
        let wants = [
            want(1, "Fight Club", Some(1999)),
            want(2, "Amélie", Some(2002)), // ano ±1 e título só bate no primaryTitle sem acento
            want(3, "Pulp Fiction", Some(1994)),
            want(4, "Tom & Jerry", Some(2021)),
            want(5, "Nao Existe", Some(2000)),
            want(6, "Pulp Fiction", Some(1980)), // ano longe demais
        ];
        let got = match_films(&dir, &wants, &|_, _, _| {}).unwrap();
        let by_id: HashMap<i64, &Matched> = got.iter().map(|m| (m.film_id, m)).collect();

        // o curta homônimo (12 votos) e o episódio perdem para o filme
        let fc = &by_id[&1].details;
        assert_eq!(fc.imdb_id.as_deref(), Some("tt0137523"));
        assert_eq!((fc.year, fc.runtime), (Some(1999), Some(139)));
        assert_eq!(fc.avg_rating, Some(4.4));
        assert_eq!(fc.rating_count, Some(2_300_000));
        assert_eq!(fc.genres, vec!["Drama"]);
        assert_eq!(fc.directors, vec!["David Fincher"]); // o roteirista não entra

        let am = &by_id[&2].details;
        assert_eq!(am.imdb_id.as_deref(), Some("tt0211915"));
        assert_eq!(am.genres, vec!["Comedy", "Romance"]);
        assert_eq!(am.directors, vec!["Jean-Pierre Jeunet"]);

        assert_eq!(by_id[&3].details.directors, vec!["Quentin Tarantino", "Segundo Diretor"]);

        // "\N" vira None/vazio
        let tj = &by_id[&4].details;
        assert_eq!((tj.runtime, tj.genres.len(), tj.avg_rating), (None, 0, None));

        assert!(!by_id.contains_key(&5) && !by_id.contains_key(&6));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn cache_info_and_clear() {
        let dir = fixture_dir("c");
        let info = cache_info(&dir);
        assert!(info.complete && info.files.len() == 4 && info.total_bytes > 0);
        assert_eq!(info.age_days, Some(0));
        assert!(!is_stale(&dir));

        clear_cache(&dir).unwrap();
        let info = cache_info(&dir);
        assert!(!info.complete && info.files.is_empty() && info.age_days.is_none());
        clear_cache(&dir).unwrap(); // idempotente
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn year_less_want_still_matches() {
        let dir = fixture_dir("b");
        let got = match_films(&dir, &[want(1, "Fight Club", None)], &|_, _, _| {}).unwrap();
        assert_eq!(got[0].details.imdb_id.as_deref(), Some("tt0137523")); // mais votos
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_file_is_an_error() {
        let dir = std::env::temp_dir().join("lb-imdb-test-empty-dir-xyz");
        let _ = std::fs::create_dir_all(&dir);
        assert!(match_films(&dir, &[want(1, "X", None)], &|_, _, _| {}).is_err());
    }
}
