//! Dados oficiais do IMDb (arquivos TSV gratuitos, https://datasets.imdbws.com — uso pessoal/não comercial).
//! Trazem gêneros, duração, ano, nota, votos, diretores e elenco. NÃO trazem pôster, país nem idioma.
//!
//! Os arquivos são enormes (milhões de linhas), então tudo é lido em *streaming*, linha a linha,
//! guardando só o que bate com os filmes dos seus perfis.

use crate::error::{AppError, AppResult};
use crate::net;
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{self, BufRead, BufReader, Write},
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};
use unicode_normalization::UnicodeNormalization;

const BASE: &str = "https://datasets.imdbws.com";
const BASICS: &str = "title.basics.tsv.gz";
const RATINGS: &str = "title.ratings.tsv.gz";
const CREW: &str = "title.crew.tsv.gz";
const NAMES: &str = "name.basics.tsv.gz";
/// Elenco e equipe principais de cada título (o maior dos arquivos).
const PRINCIPALS: &str = "title.principals.tsv.gz";
/// Ordem de download e de compactação: os nomes vêm por último porque só ficam os das pessoas
/// citadas em `crew` e `principals`.
pub const FILES: [&str; 5] = [BASICS, RATINGS, CREW, PRINCIPALS, NAMES];
/// Quantos atores guardar por filme (os primeiros dos créditos).
pub const MAX_ACTORS: usize = 8;
/// Os arquivos ficam guardados para sempre na pasta de dados do app. Só são baixados de novo
/// se faltarem, ou quando sobram filmes sem correspondência e os arquivos têm mais de 7 dias
/// (filmes lançados depois do último download).
pub const STALE_AFTER: Duration = Duration::from_secs(7 * 24 * 3600);

/// Etapas da importação, na ordem em que acontecem (o front mostra uma barra por etapa).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Download,
    /// enxuga os arquivos recém-baixados (só o que o app usa)
    Compact,
    Basics,
    Ratings,
    Crew,
    Names,
    /// filmes não localizados pelo título: busca o ID do IMDb na página do filme no Letterboxd
    Lookup,
    Saving,
    /// elenco: `title.principals` + nomes dos atores
    Cast,
}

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

/// Garante os arquivos em `dir`: baixa os que faltam; com `force`, baixa todos de novo.
/// Parar no meio devolve [`AppError::Cancelled`] e apaga o arquivo parcial.
pub async fn ensure_files<F>(dir: &Path, cancel: &AtomicBool, force: bool, on_progress: &F) -> AppResult<()>
where
    F: Fn(Download) + Sync,
{
    let client = net::build(net::builder(net::USER_AGENT, Duration::from_secs(2 * 3600)).connect_timeout(Duration::from_secs(30)))?;
    let failed = |name: &str, detail: String| AppError::ImdbDownload { file: name.to_string(), detail };

    for (i, name) in FILES.iter().enumerate() {
        let (index, count) = (i + 1, FILES.len());
        let path = dir.join(name);

        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        if size > 0 && !force {
            on_progress(Download { file: name, index, count, done: size, total: Some(size) });
            continue;
        }

        let url = format!("{BASE}/{name}");
        let mut resp = client.get(&url).send().await.map_err(|e| failed(name, e.without_url().to_string()))?;
        if !resp.status().is_success() {
            return Err(failed(name, format!("HTTP {}", resp.status().as_u16())));
        }
        let total = resp.content_length();

        let part = dir.join(format!("{name}.part"));
        let mut file = File::create(&part)?;
        let (mut done, mut last_emit) = (0u64, 0u64);
        while let Some(chunk) = resp.chunk().await.map_err(|e| failed(name, e.without_url().to_string()))? {
            if cancel.load(Ordering::SeqCst) {
                drop(file);
                let _ = std::fs::remove_file(&part);
                return Err(AppError::Cancelled);
            }
            file.write_all(&chunk)?;
            done += chunk.len() as u64;
            if done - last_emit >= 1_000_000 {
                last_emit = done;
                on_progress(Download { file: name, index, count, done, total });
            }
        }
        file.flush()?;
        drop(file);
        std::fs::rename(&part, &path)?;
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
    /// todos os arquivos existem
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
        for file in [dir.join(name), dir.join(format!("{name}.part")), dir.join(format!("{name}.slim.part"))] {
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
// Compactação: guarda só o que o app usa
// ---------------------------------------------------------------------------

/// Primeira linha de um arquivo já compactado (no lugar do cabeçalho, que a leitura ignora).
const SLIM_TAG: &str = "#crowdpleaser-slim v1";
/// Títulos que nunca são filmes do Letterboxd: episódios são ~75% do `title.basics`.
const DROP_TYPES: [&str; 2] = ["tvEpisode", "videoGame"];

/// O arquivo já foi compactado?
pub fn is_slim(path: &Path) -> bool {
    let Ok(file) = File::open(path) else { return false };
    let mut first = String::new();
    BufReader::new(GzDecoder::new(file)).read_line(&mut first).is_ok() && first.trim_end() == SLIM_TAG
}

/// Progresso da compactação: (arquivo, nº do arquivo 1..=n, n, bytes lidos, bytes totais).
pub type CompactProgress<'a> = &'a (dyn Fn(&str, usize, usize, u64, u64) + Sync);

/// Reescreve os arquivos baixados mantendo só o que o app lê: títulos que não são episódios
/// (com as 9 colunas), notas e diretores desses títulos, até [`MAX_ACTORS`] atores por título e
/// os nomes das pessoas citadas. De ~1,4 GB para ~200 MB (medido em dez/2026), e as leituras seguintes
/// ficam mais rápidas. Arquivos já compactados são pulados; devolve quantos foram compactados.
pub fn compact(dir: &Path, cancel: &AtomicBool, on_progress: CompactProgress) -> AppResult<usize> {
    let todo: Vec<&str> = FILES.iter().copied().filter(|n| dir.join(n).exists() && !is_slim(&dir.join(n))).collect();
    if todo.is_empty() {
        return Ok(0);
    }
    let need_keep = todo.iter().any(|n| [RATINGS, CREW, PRINCIPALS].contains(n));
    let need_people = todo.contains(&NAMES);
    let mut keep: HashSet<String> = HashSet::new();
    let mut people: HashSet<String> = HashSet::new();
    let count = FILES.len();

    for (i, name) in FILES.iter().copied().enumerate() {
        let path = dir.join(name);
        let progress = |done: u64, total: u64| on_progress(name, i + 1, count, done, total);
        if !todo.contains(&name) {
            // já compactado: só recolhe o que os próximos arquivos precisam
            match name {
                BASICS if need_keep => for_each_row(&path, &progress, |f| {
                    keep.insert(f[0].to_string());
                    true
                })?,
                CREW | PRINCIPALS if need_people => for_each_row(&path, &progress, |f| {
                    collect_people(name, f, &mut people);
                    true
                })?,
                _ => {}
            }
            continue;
        }
        let mut last: (String, usize) = (String::new(), 0);
        rewrite(&path, cancel, &progress, |f: &[&str], out: &mut String| match name {
            BASICS => {
                if f.len() >= 9 && !DROP_TYPES.contains(&f[1]) {
                    keep.insert(f[0].to_string());
                    out.push_str(&f[..9].join("\t"));
                }
            }
            RATINGS => {
                if f.len() >= 3 && keep.contains(f[0]) {
                    out.push_str(&f[..3].join("\t"));
                }
            }
            CREW => {
                if f.len() >= 2 && f[1] != "\\N" && keep.contains(f[0]) {
                    collect_people(CREW, f, &mut people);
                    out.push_str(&f[..2].join("\t"));
                }
            }
            PRINCIPALS => {
                if f.len() >= 4 && (f[3] == "actor" || f[3] == "actress") && keep.contains(f[0]) {
                    // o arquivo vem ordenado por título e ordem nos créditos
                    if last.0 != f[0] {
                        last = (f[0].to_string(), 0);
                    }
                    last.1 += 1;
                    if last.1 <= MAX_ACTORS {
                        people.insert(f[2].to_string());
                        out.push_str(&f[..4].join("\t"));
                    }
                }
            }
            _ => {
                if f.len() >= 2 && people.contains(f[0]) {
                    out.push_str(&f[..2].join("\t"));
                }
            }
        })?;
    }
    Ok(todo.len())
}

fn collect_people(name: &str, f: &[&str], people: &mut HashSet<String>) {
    match name {
        CREW if f.len() >= 2 => people.extend(f[1].split(',').filter(|d| *d != "\\N").map(str::to_string)),
        PRINCIPALS if f.len() >= 3 => {
            people.insert(f[2].to_string());
        }
        _ => {}
    }
}

/// Reescreve `path` linha a linha: `keep(campos, saída)` escreve em `saída` a linha a manter
/// (ou nada, para descartar). Grava num `.part` e só troca no fim, mantendo a data do original
/// (é ela que diz se os dados estão velhos). Cancelar apaga o `.part`.
fn rewrite(
    path: &Path,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64, u64),
    mut keep: impl FnMut(&[&str], &mut String),
) -> AppResult<()> {
    let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let part = path.with_extension("gz.slim.part");
    let result = (|| -> AppResult<()> {
        let mut out = GzEncoder::new(io::BufWriter::new(File::create(&part)?), Compression::new(6));
        out.write_all(SLIM_TAG.as_bytes())?;
        out.write_all(b"\n")?;
        let mut line = String::new();
        let mut n = 0usize;
        let mut stopped = false;
        for_each_row(path, progress, |f| {
            n += 1;
            if n % PROGRESS_EVERY == 0 && cancel.load(Ordering::SeqCst) {
                stopped = true;
                return false;
            }
            line.clear();
            keep(f, &mut line);
            if !line.is_empty() {
                line.push('\n');
                if out.write_all(line.as_bytes()).is_err() {
                    stopped = true;
                    return false;
                }
            }
            true
        })?;
        if stopped {
            return Err(if cancel.load(Ordering::SeqCst) { AppError::Cancelled } else { io::Error::other("write").into() });
        }
        out.finish()?.flush()?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    std::fs::rename(&part, path)?;
    if let (Some(t), Ok(f)) = (modified, File::options().write(true).open(path)) {
        let _ = f.set_modified(t);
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
    /// `tconst` já conhecido (ex.: lido da página do filme no Letterboxd): casa direto por ele,
    /// sem depender do título e aceitando qualquer tipo de título (séries inclusive).
    pub imdb_id: Option<String>,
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
    n: Arc<AtomicU64>,
}

impl<R: io::Read> io::Read for Counting<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let k = self.inner.read(buf)?;
        self.n.fetch_add(k as u64, Ordering::Relaxed);
        Ok(k)
    }
}

type TsvReader = BufReader<GzDecoder<Counting<File>>>;

/// Abre um .tsv.gz e devolve (leitor, bytes lidos até agora, tamanho do arquivo).
fn open_tsv(path: &Path) -> io::Result<(TsvReader, Arc<AtomicU64>, u64)> {
    let file = File::open(path)?;
    let total = file.metadata().map(|m| m.len()).unwrap_or(0);
    let n = Arc::new(AtomicU64::new(0));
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
/// `on_progress(fase, bytes_lidos, bytes_totais)`, nas fases `Basics`, `Ratings`, `Crew` e `Names`.
pub fn match_films(dir: &Path, wants: &[Want], on_progress: &dyn Fn(Phase, u64, u64)) -> io::Result<Vec<Matched>> {
    // 1) basics: candidatos por título (primário ou original) + ano ±1
    let phase = |p: Phase| move |done: u64, total: u64| on_progress(p, done, total);
    let mut index: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_id: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, w) in wants.iter().enumerate() {
        match &w.imdb_id {
            Some(id) => by_id.entry(id.as_str()).or_default().push(i),
            None => index.entry(normalize(&w.title)).or_default().push(i),
        }
    }
    let mut cands: Vec<Vec<Cand>> = vec![Vec::new(); wants.len()];
    for_each_row(&dir.join(BASICS), &phase(Phase::Basics), |f| {
        if f.len() < 9 {
            return true;
        }
        if let Some(ix) = by_id.get(f[0]) {
            for i in ix {
                cands[*i].push(Cand {
                    tconst: f[0].to_string(),
                    start_year: null(f[5]).and_then(|y| y.parse::<i32>().ok()),
                    runtime: null(f[7]).and_then(|r| r.parse().ok()),
                    genres: null(f[8]).map(|g| g.split(',').map(str::to_string).collect()).unwrap_or_default(),
                    exact_year: true,
                });
            }
            return true;
        }
        if !TYPES.contains(&f[1]) {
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
    for_each_row(&dir.join(RATINGS), &phase(Phase::Ratings), |f| {
        if f.len() < 3 || !wanted.contains(f[0]) {
            return true;
        }
        if let (Ok(r), Ok(v)) = (f[1].parse::<f64>(), f[2].parse::<i64>()) {
            ratings.insert(f[0].to_string(), (r, v));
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
    for_each_row(&dir.join(CREW), &phase(Phase::Crew), |f| {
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
        for_each_row(&dir.join(NAMES), &phase(Phase::Names), |f| {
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
            },
        });
    }
    Ok(out)
}

/// Elenco principal (até [`MAX_ACTORS`] atores, na ordem dos créditos) de cada `(film_id, tconst)`.
/// Devolve uma entrada para cada filme pedido, mesmo sem atores (para não procurar de novo).
/// `on_progress(bytes_lidos, bytes_totais)` soma as duas leituras: `title.principals` e `name.basics`.
pub fn match_cast(dir: &Path, wants: &[(i64, String)], on_progress: &dyn Fn(u64, u64)) -> io::Result<Vec<(i64, Vec<String>)>> {
    let size = |name: &str| std::fs::metadata(dir.join(name)).map(|m| m.len()).unwrap_or(0);
    let (p_total, n_total) = (size(PRINCIPALS), size(NAMES));
    let total = p_total + n_total;

    // 1) principals: (ordem nos créditos, nconst) dos atores de cada título pedido
    let wanted: HashSet<&str> = wants.iter().map(|(_, t)| t.as_str()).collect();
    let mut cast: HashMap<String, Vec<(u32, String)>> = HashMap::new();
    for_each_row(&dir.join(PRINCIPALS), &|done, _| on_progress(done, total), |f| {
        if f.len() >= 4 && (f[3] == "actor" || f[3] == "actress") && wanted.contains(f[0]) {
            let ord = f[1].parse().unwrap_or(u32::MAX);
            cast.entry(f[0].to_string()).or_default().push((ord, f[2].to_string()));
        }
        true
    })?;
    for list in cast.values_mut() {
        list.sort();
        list.truncate(MAX_ACTORS);
    }

    // 2) names: nconst → nome
    let needed: HashSet<&str> = cast.values().flatten().map(|(_, n)| n.as_str()).collect();
    let mut names: HashMap<String, String> = HashMap::new();
    if !needed.is_empty() {
        for_each_row(&dir.join(NAMES), &|done, _| on_progress(p_total + done, total), |f| {
            if f.len() >= 2 && needed.contains(f[0]) {
                names.insert(f[0].to_string(), f[1].to_string());
            }
            names.len() < needed.len()
        })?;
    }
    on_progress(total, total);

    Ok(wants
        .iter()
        .map(|(film_id, tconst)| {
            let actors = cast
                .get(tconst)
                .map(|l| l.iter().filter_map(|(_, n)| names.get(n).cloned()).collect())
                .unwrap_or_default();
            (*film_id, actors)
        })
        .collect())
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

        write_gz(&dir, BASICS, &[
            "tconst\ttitleType\tprimaryTitle\toriginalTitle\tisAdult\tstartYear\tendYear\truntimeMinutes\tgenres",
            "tt0137523\tmovie\tFight Club\tFight Club\t0\t1999\t\\N\t139\tDrama",
            "tt9999991\tshort\tFight Club\tFight Club\t0\t1999\t\\N\t10\tComedy",
            "tt9999992\ttvEpisode\tFight Club\tFight Club\t0\t1999\t\\N\t45\tDrama",
            "tt0211915\tmovie\tAmelie\tLe fabuleux destin d'Amélie Poulain\t0\t2001\t\\N\t122\tComedy,Romance",
            "tt0110912\tmovie\tPulp Fiction\tPulp Fiction\t0\t1994\t\\N\t154\tCrime,Drama",
            "tt0000001\tmovie\tTom & Jerry\tTom & Jerry\t0\t2021\t\\N\t\\N\t\\N",
        ]);
        write_gz(&dir, RATINGS, &[
            "tconst\taverageRating\tnumVotes",
            "tt0137523\t8.8\t2300000",
            "tt9999991\t5.0\t12",
            "tt0211915\t8.3\t800000",
            "tt0110912\t8.9\t2200000",
        ]);
        write_gz(&dir, CREW, &[
            "tconst\tdirectors\twriters",
            "tt0137523\tnm0000399\tnm0657333",
            "tt0211915\tnm0000466\t\\N",
            "tt0110912\tnm0000233,nm0000999\t\\N",
        ]);
        write_gz(&dir, NAMES, &[
            "nconst\tprimaryName\tbirthYear\tdeathYear\tprimaryProfession\tknownForTitles",
            "nm0000399\tDavid Fincher\t1962\t\\N\tdirector\ttt0137523",
            "nm0000466\tJean-Pierre Jeunet\t1953\t\\N\tdirector\ttt0211915",
            "nm0000233\tQuentin Tarantino\t1963\t\\N\tdirector\ttt0110912",
            "nm0000999\tSegundo Diretor\t1960\t\\N\tdirector\t\\N",
            "nm0657333\tChuck Palahniuk\t1962\t\\N\twriter\t\\N",
            "nm0000093\tBrad Pitt\t1963\t\\N\tactor\ttt0137523",
            "nm0001570\tEdward Norton\t1969\t\\N\tactor\ttt0137523",
            "nm0001425\tHelena Bonham Carter\t1966\t\\N\tactress\ttt0137523",
        ]);
        write_gz(&dir, PRINCIPALS, &[
            "tconst\tordering\tnconst\tcategory\tjob\tcharacters",
            "tt0110912\t1\tnm0000233\tdirector\t\\N\t\\N",
            "tt0137523\t1\tnm0001570\tactor\t\\N\t[\"Narrator\"]",
            "tt0137523\t3\tnm0001425\tactress\t\\N\t[\"Marla\"]",
            "tt0137523\t2\tnm0000093\tactor\t\\N\t[\"Tyler\"]",
            "tt0137523\t5\tnm0000399\tdirector\t\\N\t\\N",
            "tt0137523\t6\tnm0657333\twriter\tnovel\t\\N",
        ]);
        dir
    }

    fn want(id: i64, title: &str, year: Option<i32>) -> Want {
        Want { film_id: id, title: title.into(), year, imdb_id: None }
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

    fn rows_of(dir: &Path, name: &str) -> Vec<String> {
        let mut out = Vec::new();
        for_each_row(&dir.join(name), &|_, _| {}, |f| {
            out.push(f.join("\t"));
            true
        })
        .unwrap();
        out
    }

    #[test]
    fn compact_keeps_what_the_app_reads() {
        let dir = fixture_dir("slim");
        let wants = [want(1, "Fight Club", Some(1999)), want(2, "Amélie", Some(2002)), want(3, "Pulp Fiction", Some(1994))];
        let cast = [(1, "tt0137523".to_string()), (2, "tt0110912".to_string())];
        let films_before: Vec<_> = match_films(&dir, &wants, &|_, _, _| {}).unwrap().into_iter().map(|m| m.details).collect();
        let cast_before = match_cast(&dir, &cast, &|_, _| {}).unwrap();

        let cancel = AtomicBool::new(false);
        assert_eq!(compact(&dir, &cancel, &|_, _, _, _, _| {}).unwrap(), FILES.len());
        assert!(FILES.iter().all(|n| is_slim(&dir.join(n))));

        // episódio fora; só as colunas usadas; roteirista (sem ser diretor nem ator) fora
        assert!(!rows_of(&dir, BASICS).iter().any(|r| r.contains("tvEpisode")));
        assert_eq!(rows_of(&dir, CREW)[0], "tt0137523\tnm0000399");
        let names = rows_of(&dir, NAMES);
        assert!(names.contains(&"nm0000093\tBrad Pitt".to_string()));
        assert!(!names.iter().any(|r| r.contains("Palahniuk")));
        assert!(rows_of(&dir, PRINCIPALS).iter().all(|r| r.ends_with("actor") || r.ends_with("actress")));

        // mesmos resultados depois de compactar
        let films_after: Vec<_> = match_films(&dir, &wants, &|_, _, _| {}).unwrap().into_iter().map(|m| m.details).collect();
        assert_eq!(films_before, films_after);
        assert_eq!(cast_before, match_cast(&dir, &cast, &|_, _| {}).unwrap());

        // idempotente
        assert_eq!(compact(&dir, &cancel, &|_, _, _, _, _| {}).unwrap(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn compact_only_redone_files_uses_the_slim_ones() {
        let dir = fixture_dir("slim2");
        let cancel = AtomicBool::new(false);
        compact(&dir, &cancel, &|_, _, _, _, _| {}).unwrap();
        // só os nomes voltam crus (ex.: download interrompido): recompacta com as pessoas dos outros
        let raw = fixture_dir("slim2raw");
        std::fs::copy(raw.join(NAMES), dir.join(NAMES)).unwrap();
        assert_eq!(compact(&dir, &cancel, &|_, _, _, _, _| {}).unwrap(), 1);
        let names = rows_of(&dir, NAMES);
        assert!(names.contains(&"nm0000399\tDavid Fincher".to_string()));
        assert!(!names.iter().any(|r| r.contains("Palahniuk")));

        cancel.store(true, Ordering::SeqCst);
        std::fs::copy(raw.join(BASICS), dir.join(BASICS)).unwrap();
        let _ = compact(&dir, &cancel, &|_, _, _, _, _| {});
        assert!(!dir.join(format!("{BASICS}.slim.part")).exists());
        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(raw);
    }

    #[test]
    fn cache_info_and_clear() {
        let dir = fixture_dir("c");
        let info = cache_info(&dir);
        assert!(info.complete && info.files.len() == FILES.len() && info.total_bytes > 0);
        assert_eq!(info.age_days, Some(0));
        assert!(!is_stale(&dir));

        clear_cache(&dir).unwrap();
        let info = cache_info(&dir);
        assert!(!info.complete && info.files.is_empty() && info.age_days.is_none());
        clear_cache(&dir).unwrap(); // idempotente
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn cast_in_credit_order_only_actors() {
        let dir = fixture_dir("d");
        let wants = [(1, "tt0137523".to_string()), (2, "tt0110912".to_string()), (3, "tt0000000".to_string())];
        let got: HashMap<i64, Vec<String>> = match_cast(&dir, &wants, &|_, _| {}).unwrap().into_iter().collect();
        assert_eq!(got[&1], vec!["Edward Norton", "Brad Pitt", "Helena Bonham Carter"]);
        assert!(got[&2].is_empty()); // só diretor nos créditos
        assert!(got[&3].is_empty()); // título desconhecido ainda recebe uma entrada
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn known_id_matches_any_title_and_type() {
        let dir = fixture_dir("e");
        let mut w = want(1, "Título no Letterboxd", Some(2010));
        w.imdb_id = Some("tt9999992".into()); // um episódio de TV: só entra pelo ID
        let got = match_films(&dir, &[w, want(2, "Fight Club", Some(1999))], &|_, _, _| {}).unwrap();
        let by_id: HashMap<i64, &Matched> = got.iter().map(|m| (m.film_id, m)).collect();
        assert_eq!(by_id[&1].details.imdb_id.as_deref(), Some("tt9999992"));
        assert_eq!(by_id[&1].details.year, Some(1999));
        assert_eq!(by_id[&2].details.imdb_id.as_deref(), Some("tt0137523"));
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
