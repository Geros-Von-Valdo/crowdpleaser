//! Leitura de um perfil (dados + assistidos + watchlist, incremental quando dá) e das listas de pessoas.

use super::http::Client;
use crate::error::{AppError, AppResult};
use super::parse::{parse_film_list, parse_people_list, parse_profile, parse_rss_latest, ListItem, Person, ProfileInfo};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

/// Segurança contra loop infinito de paginação (500 páginas × 72 filmes = 36 mil).
const MAX_PAGES: u32 = 500;

/// Etapas da sincronização de um perfil (o front mostra uma barra por etapa).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SyncStage {
    Profile,
    Watched,
    Watchlist,
    Saving,
    Done,
}

#[derive(Debug, Clone)]
pub struct Progress {
    pub stage: SyncStage,
    pub page: u32,
    pub count: usize,
    /// total esperado (assistidos: contador do perfil; watchlist: contador da 1ª página)
    pub expected: Option<usize>,
}

pub struct Scraped {
    pub info: ProfileInfo,
    pub watched: Vec<ListItem>,
    pub watchlist: Vec<ListItem>,
    /// marca da atividade mais recente no diário (RSS); `None` se não deu para ler
    pub activity: Option<String>,
    /// os assistidos vieram de uma leitura incremental (só as páginas com novidades)
    pub incremental: bool,
}

/// Marca da atividade mais recente (RSS do diário). Falha aqui nunca derruba nada: vira `None`.
pub async fn latest_activity(client: &Client, username: &str) -> Option<String> {
    client.get(&format!("/{username}/rss/")).await.ok().and_then(|xml| parse_rss_latest(&xml))
}

/// O que o último download deixou: base da leitura incremental e da conferência.
pub struct Known<'a> {
    pub watched: &'a [ListItem],
    pub watchlist: &'a [ListItem],
    /// contador de filmes do perfil no último download
    pub films_count: Option<i64>,
    /// itens de watchlist gravados no último download
    pub watchlist_count: i64,
    /// última atividade do diário no último download
    pub activity: Option<&'a str>,
}

/// Resultado de [`scrape_profile`].
pub enum Outcome {
    /// `check_first` e nada mudou: só as 3 leituras pequenas foram feitas
    UpToDate { info: ProfileInfo, watchlist_total: Option<usize>, activity: Option<String> },
    Scraped(Scraped),
}

/// Atualiza um perfil com o mínimo de requisições, num fluxo só (conferência + download):
///
/// 1. página do perfil (contador de filmes), RSS do diário (última atividade) e a 1ª página da
///    watchlist por data de inclusão (total + os itens mais novos) — as mesmas 3 leituras da
///    verificação, feitas uma vez só;
/// 2. com `check_first` e `known`, se contador, watchlist e atividade batem com o último download,
///    devolve [`Outcome::UpToDate`] sem ler mais nada;
/// 3. assistidos: contador e atividade iguais → reaproveita o último download (0 páginas); senão
///    leitura incremental por data de inclusão (para quando a conta fecha, ver [`Merge`]);
/// 4. watchlist: incremental a partir da 1ª página já lida, com a base do último download sem os
///    filmes que agora constam como assistidos (o Letterboxd tira da watchlist quem foi visto).
///
/// Sem `known` (perfil novo, leitura completa periódica ou forçada) tudo é lido do começo ao fim.
pub async fn scrape_profile<F>(
    client: &Client,
    username: &str,
    known: Option<&Known<'_>>,
    check_first: bool,
    on_progress: &F,
) -> AppResult<Outcome>
where
    F: Fn(Progress) + Sync,
{
    on_progress(Progress { stage: SyncStage::Profile, page: 0, count: 0, expected: None });
    let html = client.get(&format!("/{username}/")).await.map_err(|e| match e {
        AppError::PageNotFound => AppError::ProfileNotFound { username: username.to_string() },
        other => other,
    })?;
    let info = parse_profile(&html)?;
    let expected = info.films_count.map(|n| n as usize);
    let activity = latest_activity(client, username).await;
    let wl_first = watchlist_first_page(client, username).await?;
    let wl_total = wl_first.as_ref().and_then(|(_, html, _)| parse_film_list(html).total);

    let (films_same, activity_same, watchlist_same) = match known {
        Some(k) => (
            info.films_count.is_some() && info.films_count.map(i64::from) == k.films_count,
            // sem RSS de um dos lados não dá para comparar: não conta como mudança
            match (activity.as_deref(), k.activity) {
                (Some(a), Some(b)) => a == b,
                _ => true,
            },
            wl_total.is_none_or(|t| t as i64 == k.watchlist_count),
        ),
        None => (false, false, false),
    };
    if check_first && known.is_some() && films_same && activity_same && watchlist_same {
        return Ok(Outcome::UpToDate { info, watchlist_total: wl_total, activity });
    }

    // ---- assistidos ----
    let mut incremental = false;
    let watched = match known {
        Some(k) if films_same && activity_same && !k.watched.is_empty() => {
            incremental = true;
            k.watched.to_vec()
        }
        Some(k) if !k.watched.is_empty() && expected.is_some() => {
            match fetch_watched_since(client, username, k.watched, expected.unwrap_or(0), on_progress).await? {
                Some((w, early)) => {
                    incremental = early;
                    w
                }
                None => fetch_films(client, &format!("/{username}/films/"), SyncStage::Watched, false, expected, on_progress).await?,
            }
        }
        _ => fetch_films(client, &format!("/{username}/films/"), SyncStage::Watched, false, expected, on_progress).await?,
    };

    // ---- watchlist ----
    let watchlist = match wl_first {
        None => Vec::new(), // privada ou inexistente: não derruba a sincronização
        Some((path, html, by_added)) => {
            // só dá para parar cedo com a lista em ordem de inclusão
            let base = known.filter(|_| by_added).map(|k| watchlist_base(k.watchlist, &watched));
            let (list, early) =
                read_merged(client, &path, Some(html), base.as_deref(), wl_total, SyncStage::Watchlist, on_progress).await?;
            incremental |= early;
            list
        }
    };

    Ok(Outcome::Scraped(Scraped { info, watched, watchlist, activity, incremental }))
}

/// Base da watchlist incremental: a do último download sem os filmes que agora estão nos
/// assistidos (ver um filme tira ele da watchlist; sem isso a conta nunca fecharia).
fn watchlist_base(known: &[ListItem], watched: &[ListItem]) -> Vec<ListItem> {
    let seen: HashSet<&str> = watched.iter().map(|w| w.slug.as_str()).collect();
    known.iter().filter(|it| !seen.contains(it.slug.as_str())).cloned().collect()
}

/// 1ª página da watchlist: `(caminho, html, em ordem de inclusão?)`. Tenta `/watchlist/by/added/`
/// e cai para `/watchlist/`; `None` se não existir (privada ou sem watchlist).
async fn watchlist_first_page(client: &Client, username: &str) -> AppResult<Option<(String, String, bool)>> {
    for (path, by_added) in [(format!("/{username}/watchlist/by/added/"), true), (format!("/{username}/watchlist/"), false)] {
        match client.get(&path).await {
            Ok(html) => return Ok(Some((path, html, by_added))),
            Err(AppError::PageNotFound) => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}

/// Leitura incremental dos assistidos (ver [`scrape_profile`]). `None` = não deu (lista por data
/// de inclusão indisponível): o chamador faz a leitura completa. `bool` = parou antes do fim.
async fn fetch_watched_since<F>(
    client: &Client,
    username: &str,
    known: &[ListItem],
    total: usize,
    on_progress: &F,
) -> AppResult<Option<(Vec<ListItem>, bool)>>
where
    F: Fn(Progress) + Sync,
{
    let path = format!("/{username}/films/by/added/");
    let first = match client.get(&path).await {
        Ok(h) => h,
        Err(AppError::PageNotFound) => return Ok(None),
        Err(e) => return Err(e),
    };
    read_merged(client, &path, Some(first), Some(known), Some(total), SyncStage::Watched, on_progress).await.map(Some)
}

/// Lê uma lista de filmes ordenada do mais novo para o mais antigo, juntando com `base` (o último
/// download). Para assim que a conta fecha ([`Merge::closes`]); senão lê até o fim. Sem `base`
/// (ou sem `total`) é uma leitura completa. `first_html`: a 1ª página, se já foi lida.
/// Devolve `(lista, parou antes do fim)`.
async fn read_merged<F>(
    client: &Client,
    first_path: &str,
    first_html: Option<String>,
    base: Option<&[ListItem]>,
    total: Option<usize>,
    stage: SyncStage,
    on_progress: &F,
) -> AppResult<(Vec<ListItem>, bool)>
where
    F: Fn(Progress) + Sync,
{
    let mut merge = Merge::new(base.unwrap_or(&[]));
    let mut path = first_path.to_string();
    let mut pending = first_html;
    let mut expected = total;
    for page in 1..=MAX_PAGES {
        let html = match pending.take() {
            Some(h) => h,
            None => client.get(&path).await?,
        };
        let list = parse_film_list(&html);
        expected = expected.or(list.total);
        merge.add(list.items);
        let count = expected.map_or(merge.len(), |t| merge.len().min(t));
        on_progress(Progress { stage, page, count, expected });
        match list.next_href {
            Some(next) if next != path => {
                if base.is_some() && total.is_some_and(|t| merge.closes(t)) {
                    return Ok((merge.finish(true), true));
                }
                path = next;
            }
            // fim da lista: o que foi lido é a lista completa
            _ => return Ok((merge.finish(false), false)),
        }
    }
    Ok((merge.finish(false), false))
}

/// Junta o que foi lido agora (mais novo, vale mais) com o último download.
struct Merge<'a> {
    known: HashMap<&'a str, &'a ListItem>,
    known_order: &'a [ListItem],
    read: Vec<ListItem>,
    seen: HashSet<String>,
    /// filmes do último download ainda não vistos nesta leitura
    unseen_known: usize,
    /// filmes do último download já reencontrados nesta leitura
    seen_known: usize,
}

impl<'a> Merge<'a> {
    fn new(known: &'a [ListItem]) -> Self {
        let map: HashMap<&str, &ListItem> = known.iter().map(|k| (k.slug.as_str(), k)).collect();
        let unseen_known = map.len();
        Self { known: map, known_order: known, read: Vec::new(), seen: HashSet::new(), unseen_known, seen_known: 0 }
    }

    fn add(&mut self, items: Vec<ListItem>) {
        for it in items {
            if self.seen.insert(it.slug.clone()) {
                if self.known.contains_key(it.slug.as_str()) {
                    self.unseen_known -= 1;
                    self.seen_known += 1;
                }
                self.read.push(it);
            }
        }
    }

    /// Tamanho da lista se o resto for igual ao último download.
    fn len(&self) -> usize {
        self.read.len() + self.unseen_known
    }

    /// Já reencontrou algum filme do último download? Na ordem por inclusão (mais novo primeiro)
    /// todos os novos vêm antes do primeiro conhecido, então a partir daí os novos já foram lidos.
    fn hit_known(&self) -> bool {
        self.seen_known > 0
    }

    /// A conta fecha: todos os novos lidos e (lidos + antigos não relidos) = `total`. Como
    /// `len = antigos + novos` e `total = antigos + novos − removidos`, isso só acontece sem
    /// remoções no meio; com remoção a leitura segue até o fim (lista exata, sem fantasmas).
    fn closes(&self, total: usize) -> bool {
        self.hit_known() && self.len() == total
    }

    /// `keep_rest`: completa com os filmes antigos que não precisaram ser relidos.
    fn finish(mut self, keep_rest: bool) -> Vec<ListItem> {
        if keep_rest {
            let rest = self.known_order.iter().filter(|k| !self.seen.contains(&k.slug)).cloned();
            self.read.extend(rest);
        }
        self.read
    }
}

async fn fetch_films<F>(
    client: &Client,
    first_path: &str,
    stage: SyncStage,
    optional: bool,
    expected: Option<usize>,
    on_progress: &F,
) -> AppResult<Vec<ListItem>>
where
    F: Fn(Progress) + Sync,
{
    let mut expected = expected;
    paginate(
        client,
        first_path,
        MAX_PAGES,
        optional,
        |html| {
            let page = parse_film_list(html);
            (page.items, page.next_href, page.total)
        },
        |it: &ListItem| it.slug.clone(),
        |page, count, total| {
            // a watchlist informa o total na primeira página: permite barra de progresso exata
            expected = expected.or(total);
            on_progress(Progress { stage, page, count, expected });
        },
    )
    .await
}

/// Qual lista de pessoas ler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PeopleKind {
    /// quem o perfil segue
    Following,
    /// quem segue o perfil
    Followers,
}

impl PeopleKind {
    fn path_segment(self) -> &'static str {
        match self {
            PeopleKind::Following => "following",
            PeopleKind::Followers => "followers",
        }
    }
}

/// Pessoas que `username` segue ou que o seguem.
/// Poucas páginas (50 pessoas cada) e no mesmo ritmo calmo das listas de filmes.
pub async fn fetch_people<F>(
    client: &Client,
    username: &str,
    kind: PeopleKind,
    max_pages: u32,
    on_page: &F,
) -> AppResult<Vec<Person>>
where
    F: Fn(u32, usize) + Sync,
{
    paginate(
        client,
        &format!("/{username}/{}/", kind.path_segment()),
        max_pages,
        false,
        |html| {
            let page = parse_people_list(html, username);
            (page.people, page.next_href, None)
        },
        |p: &Person| p.username.clone(),
        |page, count, _| on_page(page, count),
    )
    .await
}

/// Percorre uma lista paginada juntando os itens sem repetição (pela chave `key`).
/// `parse(html) -> (itens, próxima página, total informado)`; `on_page(página, itens até agora, total)`.
/// Com `optional`, uma lista inexistente (404) devolve o que houver em vez de erro.
async fn paginate<T, K, P, KF, OP>(
    client: &Client,
    first_path: &str,
    max_pages: u32,
    optional: bool,
    parse: P,
    key: KF,
    mut on_page: OP,
) -> AppResult<Vec<T>>
where
    K: Eq + Hash,
    P: Fn(&str) -> (Vec<T>, Option<String>, Option<usize>),
    KF: Fn(&T) -> K,
    OP: FnMut(u32, usize, Option<usize>),
{
    let mut path = first_path.to_string();
    let mut items: Vec<T> = Vec::new();
    let mut seen: HashSet<K> = HashSet::new();

    for page in 1..=max_pages {
        let html = match client.get(&path).await {
            Ok(h) => h,
            Err(AppError::PageNotFound) if optional => break,
            Err(e) => return Err(e),
        };
        let (found, next, total) = parse(&html);
        for it in found {
            if seen.insert(key(&it)) {
                items.push(it);
            }
        }
        on_page(page, items.len(), total);

        match next {
            Some(next) if next != path => path = next,
            _ => break,
        }
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(slug: &str, rating: Option<f32>) -> ListItem {
        ListItem { slug: slug.into(), title: slug.into(), year: None, rating, liked: false }
    }

    #[test]
    fn merge_stops_when_the_count_closes() {
        let known: Vec<ListItem> = ["a", "b", "c", "d"].iter().map(|s| item(s, Some(3.0))).collect();
        let mut m = Merge::new(&known);
        assert_eq!(m.len(), 4);
        // 2 novos + "a" com nota nova: 4 antigos + 2 novos = 6 = total do perfil
        m.add(vec![item("new1", None), item("new2", Some(5.0)), item("a", Some(4.5))]);
        assert_eq!(m.len(), 6);
        let all = m.finish(true);
        let slugs: Vec<&str> = all.iter().map(|i| i.slug.as_str()).collect();
        assert_eq!(slugs, ["new1", "new2", "a", "b", "c", "d"]);
        assert_eq!(all[2].rating, Some(4.5)); // o lido agora vale
    }

    #[test]
    fn merge_with_a_removed_film_does_not_close() {
        // perfil tinha a,b,c; tirou "c" e viu "n": total continua 3, mas a,b,c + n = 4
        let known: Vec<ListItem> = ["a", "b", "c"].iter().map(|s| item(s, None)).collect();
        let mut m = Merge::new(&known);
        m.add(vec![item("n", None)]);
        assert_ne!(m.len(), 3);
        m.add(vec![item("a", None), item("b", None)]);
        assert_eq!(m.len(), 4); // só fecha lendo tudo: a lista lida (sem "c") é a completa
        assert_eq!(m.finish(false).len(), 3);
    }

    #[test]
    fn watchlist_closes_on_page_one_after_watching_and_adding() {
        // watchlist tinha w1..w4; viu w2 (saiu da watchlist) e adicionou n1, n2: total = 5
        let known: Vec<ListItem> = ["w1", "w2", "w3", "w4"].iter().map(|s| item(s, None)).collect();
        let watched = vec![item("w2", Some(4.0)), item("old", None)];
        let base = watchlist_base(&known, &watched);
        assert_eq!(base.len(), 3);
        let mut m = Merge::new(&base);
        m.add(vec![item("n1", None), item("n2", None), item("w1", None)]); // página 1
        assert!(m.closes(5));
        let slugs: Vec<String> = m.finish(true).into_iter().map(|i| i.slug).collect();
        assert_eq!(slugs, ["n1", "n2", "w1", "w3", "w4"]);
    }

    #[test]
    fn watchlist_with_manual_removal_reads_to_the_end() {
        // tirou w3 sem ver e adicionou n1: total = 4, mas base(4) + n1 = 5 → não fecha
        let known: Vec<ListItem> = ["w1", "w2", "w3", "w4"].iter().map(|s| item(s, None)).collect();
        let mut m = Merge::new(&known);
        m.add(vec![item("n1", None), item("w1", None)]);
        assert!(!m.closes(4));
        m.add(vec![item("w2", None), item("w4", None)]);
        let all = m.finish(false);
        assert_eq!(all.len(), 4);
        assert!(all.iter().all(|i| i.slug != "w3"));
    }

    #[test]
    fn many_new_plus_a_removal_does_not_stop_before_a_known_film() {
        // base a,b,c; tirou "c"; adicionou 4 novos: total = 2 + 4 = 6. Na página 1 vieram só
        // 3 novos: len = 3 + 3 = 6 = total por acaso, mas nenhum conhecido apareceu ainda
        let known: Vec<ListItem> = ["a", "b", "c"].iter().map(|s| item(s, None)).collect();
        let mut m = Merge::new(&known);
        m.add(vec![item("n1", None), item("n2", None), item("n3", None)]);
        assert_eq!(m.len(), 6);
        assert!(!m.closes(6)); // antes: parava aqui e perdia n4
        m.add(vec![item("n4", None), item("a", None), item("b", None)]);
        assert!(!m.closes(6)); // len 7: a remoção aparece, segue até o fim
        assert_eq!(m.finish(false).len(), 6);
    }

    #[test]
    fn merge_ignores_repeated_items_across_pages() {
        let known = vec![item("a", None)];
        let mut m = Merge::new(&known);
        m.add(vec![item("x", None), item("a", None)]);
        m.add(vec![item("a", None), item("x", None)]);
        assert_eq!(m.len(), 2);
    }
}
