//! Leitura completa de um perfil (dados + assistidos + watchlist) e das listas de pessoas.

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

/// Lê o perfil inteiro. Com `known` (o último download), os assistidos são lidos do mais
/// recente para o mais antigo e a leitura para assim que a conta fecha: filmes lidos + filmes
/// antigos ainda não vistos = total do perfil. Se não fechar (filme removido, contador diferente),
/// segue até o fim e vira uma leitura completa. A watchlist é sempre lida inteira (filmes saem
/// dela o tempo todo, então a conta não serve).
pub async fn scrape_profile<F>(
    client: &Client,
    username: &str,
    known: Option<&[ListItem]>,
    on_progress: &F,
) -> AppResult<Scraped>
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

    let quick = match (known, expected) {
        (Some(k), Some(total)) if !k.is_empty() => fetch_watched_since(client, username, k, total, on_progress).await?,
        _ => None,
    };
    let incremental = quick.is_some();
    let watched = match quick {
        Some(w) => w,
        None => fetch_films(client, &format!("/{username}/films/"), SyncStage::Watched, false, expected, on_progress).await?,
    };
    // Watchlist privada/inexistente não deve falhar a sincronização inteira.
    let watchlist =
        fetch_films(client, &format!("/{username}/watchlist/"), SyncStage::Watchlist, true, None, on_progress).await?;

    let activity = latest_activity(client, username).await;

    Ok(Scraped { info, watched, watchlist, activity, incremental })
}

/// Leitura incremental dos assistidos (ver [`scrape_profile`]). `None` = não deu (lista por data
/// de inclusão indisponível): o chamador faz a leitura completa.
async fn fetch_watched_since<F>(
    client: &Client,
    username: &str,
    known: &[ListItem],
    total: usize,
    on_progress: &F,
) -> AppResult<Option<Vec<ListItem>>>
where
    F: Fn(Progress) + Sync,
{
    let mut path = format!("/{username}/films/by/added/");
    let mut merge = Merge::new(known);
    for page in 1..=MAX_PAGES {
        let html = match client.get(&path).await {
            Ok(h) => h,
            Err(AppError::PageNotFound) if page == 1 => return Ok(None),
            Err(e) => return Err(e),
        };
        let list = parse_film_list(&html);
        merge.add(list.items);
        on_progress(Progress { stage: SyncStage::Watched, page, count: merge.len().min(total), expected: Some(total) });
        match list.next_href {
            Some(next) if next != path => {
                if merge.len() == total {
                    return Ok(Some(merge.finish(true)));
                }
                path = next;
            }
            // fim da lista: o que foi lido é a lista completa
            _ => return Ok(Some(merge.finish(false))),
        }
    }
    Ok(Some(merge.finish(false)))
}

/// Junta o que foi lido agora (mais novo, vale mais) com o último download.
struct Merge<'a> {
    known: HashMap<&'a str, &'a ListItem>,
    known_order: &'a [ListItem],
    read: Vec<ListItem>,
    seen: HashSet<String>,
    /// filmes do último download ainda não vistos nesta leitura
    unseen_known: usize,
}

impl<'a> Merge<'a> {
    fn new(known: &'a [ListItem]) -> Self {
        let map: HashMap<&str, &ListItem> = known.iter().map(|k| (k.slug.as_str(), k)).collect();
        let unseen_known = map.len();
        Self { known: map, known_order: known, read: Vec::new(), seen: HashSet::new(), unseen_known }
    }

    fn add(&mut self, items: Vec<ListItem>) {
        for it in items {
            if self.seen.insert(it.slug.clone()) {
                if self.known.contains_key(it.slug.as_str()) {
                    self.unseen_known -= 1;
                }
                self.read.push(it);
            }
        }
    }

    /// Tamanho da lista se o resto for igual ao último download.
    fn len(&self) -> usize {
        self.read.len() + self.unseen_known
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
    fn merge_ignores_repeated_items_across_pages() {
        let known = vec![item("a", None)];
        let mut m = Merge::new(&known);
        m.add(vec![item("x", None), item("a", None)]);
        m.add(vec![item("a", None), item("x", None)]);
        assert_eq!(m.len(), 2);
    }
}
