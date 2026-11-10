use super::http::{Client, FetchError};
use super::parse::{parse_film_list, parse_people_list, parse_profile, ListItem, Person, ProfileInfo};
use std::collections::HashSet;

/// Segurança contra loop infinito de paginação (500 páginas × 72 filmes = 36 mil).
const MAX_PAGES: u32 = 500;

#[derive(Debug, Clone)]
pub struct Progress {
    pub stage: &'static str, // "profile" | "watched" | "watchlist"
    pub page: u32,
    pub count: usize,
    /// total esperado (só conhecido para os assistidos, pelo contador do perfil)
    pub expected: Option<usize>,
}

pub struct Scraped {
    pub info: ProfileInfo,
    pub watched: Vec<ListItem>,
    pub watchlist: Vec<ListItem>,
}

pub async fn scrape_profile<F>(client: &Client, username: &str, on_progress: &F) -> Result<Scraped, String>
where
    F: Fn(Progress) + Sync,
{
    on_progress(Progress { stage: "profile", page: 0, count: 0, expected: None });
    let html = client.get(&format!("/{username}/")).await.map_err(|e| match e {
        FetchError::NotFound => format!("Perfil \"{username}\" não encontrado."),
        other => other.to_string(),
    })?;
    let info = parse_profile(&html)?;

    let watched = fetch_all(client, &format!("/{username}/films/"), "watched", false, info.films_count.map(|n| n as usize), on_progress).await?;
    // Watchlist privada/inexistente não deve falhar a sincronização inteira.
    let watchlist = fetch_all(client, &format!("/{username}/watchlist/"), "watchlist", true, None, on_progress).await?;

    Ok(Scraped { info, watched, watchlist })
}

async fn fetch_all<F>(
    client: &Client,
    first_path: &str,
    stage: &'static str,
    optional: bool,
    expected: Option<usize>,
    on_progress: &F,
) -> Result<Vec<ListItem>, String>
where
    F: Fn(Progress) + Sync,
{
    let mut path = first_path.to_string();
    let mut expected = expected;
    let mut items: Vec<ListItem> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for page in 1..=MAX_PAGES {
        let html = match client.get(&path).await {
            Ok(h) => h,
            Err(FetchError::NotFound) if optional => break,
            Err(e) => return Err(e.to_string()),
        };
        let parsed = parse_film_list(&html);
        // a watchlist informa o total na primeira página: permite barra de progresso exata
        expected = expected.or(parsed.total);
        for it in parsed.items {
            if seen.insert(it.slug.clone()) {
                items.push(it);
            }
        }
        on_progress(Progress { stage, page, count: items.len(), expected });

        match parsed.next_href {
            Some(next) if next != path => path = next,
            _ => break,
        }
    }
    Ok(items)
}

/// Pessoas que `username` segue (`kind = "following"`) ou que o seguem (`"followers"`).
/// Poucas páginas (50 pessoas cada) e no mesmo ritmo calmo das listas de filmes.
pub async fn fetch_people<F>(client: &Client, username: &str, kind: &str, max_pages: u32, on_page: &F) -> Result<Vec<Person>, String>
where
    F: Fn(u32, usize) + Sync,
{
    let mut path = format!("/{username}/{kind}/");
    let mut out: Vec<Person> = Vec::new();
    for page in 1..=max_pages {
        let html = client.get(&path).await.map_err(|e| e.to_string())?;
        let parsed = parse_people_list(&html, username);
        for p in parsed.people {
            if !out.iter().any(|o| o.username == p.username) {
                out.push(p);
            }
        }
        on_page(page, out.len());
        match parsed.next_href {
            Some(next) if next != path => path = next,
            _ => break,
        }
    }
    Ok(out)
}
