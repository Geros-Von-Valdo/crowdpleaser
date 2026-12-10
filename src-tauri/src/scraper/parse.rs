//! Parsers puros (HTML → structs). Todos os seletores do Letterboxd ficam aqui,
//! para que mudanças no site sejam corrigidas em um lugar só.
//! Testados contra HTMLs reais salvos em `tests/fixtures/`.

use crate::error::{AppError, AppResult};
use scraper::{Html, Selector};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProfileInfo {
    pub username: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub films_count: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ListItem {
    pub slug: String,
    pub title: String,
    pub year: Option<i32>,
    /// 0.5 a 5.0 (só na lista de assistidos, e só se o usuário avaliou)
    pub rating: Option<f32>,
    pub liked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ListPage {
    pub items: Vec<ListItem>,
    /// Caminho da próxima página (ex.: `/user/films/page/2/`), se existir.
    pub next_href: Option<String>,
    /// Total de filmes da lista, quando a página informa (contador da watchlist).
    pub total: Option<usize>,
}

fn sel(s: &str) -> Selector {
    Selector::parse(s).expect("seletor CSS inválido")
}

/// Primeiro segmento de URL que NÃO é um perfil (rotas fixas do Letterboxd).
const RESERVED: &[&str] = &[
    "film", "films", "lists", "list", "members", "journal", "settings", "pro", "about", "news", "apps", "search",
    "activity", "sign-in", "create-account", "tag", "tags", "reviews", "review", "contact", "faq", "legal", "api",
    "crew", "actor", "director", "studio", "genre", "country", "language", "year", "decade", "store", "patrons",
    "welcome", "rewind", "contributor", "podcast", "video", "feeds", "ajax", "static", "tmdb", "terms", "privacy",
];

/// Regra única do que pode ser um nome de usuário (busca manual e listas de pessoas).
fn is_username(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 40
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        && !RESERVED.contains(&name.to_ascii_lowercase().as_str())
}

/// Aceita `usuario`, `@usuario`, `letterboxd.com/usuario/films/`, URL completa etc.
/// Retorna o username em minúsculas (o Letterboxd ignora maiúsculas/minúsculas nas URLs).
pub fn parse_username(input: &str) -> AppResult<String> {
    let mut s = input.trim();
    for prefix in ["https://", "http://"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest;
        }
    }
    if let Some(rest) = s.strip_prefix("www.") {
        s = rest;
    }
    if let Some(rest) = s.strip_prefix("letterboxd.com") {
        s = rest;
    }
    let s = s.trim_start_matches(['/', '@']);
    let name = s.split(['/', '?', '#']).next().unwrap_or("");
    if !is_username(name) {
        return Err(AppError::InvalidProfile { input: input.trim().to_string() });
    }
    Ok(name.to_ascii_lowercase())
}

/// Caminho da próxima página de uma lista paginada, se houver.
fn next_page_href(doc: &Html) -> Option<String> {
    doc.select(&sel(".pagination .paginate-nextprev a.next"))
        .next()
        .and_then(|e| e.value().attr("href"))
        .map(str::to_string)
}

/// "Parasite (2019)" → ("Parasite", Some(2019))
fn split_title_year(name: &str) -> (String, Option<i32>) {
    let split = name.strip_suffix(')').and_then(|inner| {
        let pos = inner.rfind(" (")?;
        let y = &inner[pos + 2..];
        (y.len() == 4 && y.chars().all(|c| c.is_ascii_digit())).then(|| (inner[..pos].to_string(), y.parse().ok()))
    });
    split.unwrap_or_else(|| (name.to_string(), None))
}

pub fn parse_profile(html: &str) -> AppResult<ProfileInfo> {
    let doc = Html::parse_document(html);

    let username = doc
        .select(&sel("[data-username]"))
        .next()
        .and_then(|e| e.value().attr("data-username"))
        .map(str::to_string)
        .or_else(|| {
            // plano B: og:url = https://letterboxd.com/Usuario/
            doc.select(&sel(r#"meta[property="og:url"]"#))
                .next()
                .and_then(|e| e.value().attr("content"))
                .and_then(|u| u.trim_end_matches('/').rsplit('/').next())
                .map(str::to_string)
        })
        .ok_or(AppError::ProfileUnreadable)?;

    let display_name = doc
        .select(&sel("h1.person-display-name .label"))
        .next()
        .map(|e| e.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty());

    let avatar_url = doc
        .select(&sel(r#"meta[property="og:image"]"#))
        .next()
        .and_then(|e| e.value().attr("content"))
        .map(str::to_string);

    let films_count = doc
        .select(&sel(r#"h4.profile-statistic a[href$="/films/"] .value"#))
        .next()
        .and_then(|e| e.text().collect::<String>().replace([',', '.'], "").trim().parse().ok());

    Ok(ProfileInfo { username, display_name, avatar_url, films_count })
}

/// Serve tanto para `/films/` quanto para `/watchlist/` (mesmo markup de grade).
pub fn parse_film_list(html: &str) -> ListPage {
    let doc = Html::parse_document(html);
    let item_sel = sel("li.griditem");
    let poster_sel = sel("[data-item-slug]");
    let rating_sel = sel(".poster-viewingdata .rating");
    let liked_sel = sel(".poster-viewingdata .icon-liked");

    let mut items = Vec::new();
    for li in doc.select(&item_sel) {
        let Some(poster) = li.select(&poster_sel).next() else { continue };
        let attrs = poster.value();
        let Some(slug) = attrs.attr("data-item-slug") else { continue };
        let name = attrs
            .attr("data-item-full-display-name")
            .or_else(|| attrs.attr("data-item-name"))
            .unwrap_or(slug);
        let (title, year) = split_title_year(name);

        // classe `rated-7` = 3.5 estrelas (meias estrelas: N / 2)
        let rating = li.select(&rating_sel).next().and_then(|r| {
            r.value()
                .classes()
                .find_map(|c| c.strip_prefix("rated-"))
                .and_then(|n| n.parse::<u8>().ok())
                .map(|n| n as f32 / 2.0)
        });
        let liked = li.select(&liked_sel).next().is_some();

        items.push(ListItem { slug: slug.to_string(), title, year, rating, liked });
    }

    let next_href = next_page_href(&doc);

    let total = doc
        .select(&sel(".js-watchlist-count"))
        .next()
        .and_then(|e| {
            let digits: String = e.text().collect::<String>().chars().filter(|c| c.is_ascii_digit()).collect();
            digits.parse().ok()
        });

    ListPage { items, next_href, total }
}

/// ID do IMDb (`tt…`) linkado na página de um filme (`/film/<slug>/`), se houver.
pub fn parse_film_imdb_id(html: &str) -> Option<String> {
    let mut rest = html;
    while let Some(pos) = rest.find("imdb.com/title/tt") {
        let digits: String = rest[pos + 17..].chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.len() >= 7 {
            return Some(format!("tt{digits}"));
        }
        rest = &rest[pos + 17..];
    }
    None
}

/// Marca da atividade mais recente no RSS do perfil (`/<usuario>/rss/`): o `guid` do primeiro item.
/// Muda quando a pessoa registra, avalia ou resenha um filme no diário.
pub fn parse_rss_latest(xml: &str) -> Option<String> {
    let item = &xml[xml.find("<item")?..];
    let start = item.find("<guid")?;
    let open_end = item[start..].find('>')? + start + 1;
    let close = item[open_end..].find("</guid>")? + open_end;
    let guid = item[open_end..close].trim();
    (!guid.is_empty()).then(|| guid.to_string())
}

/// Uma pessoa numa lista de "seguindo"/"seguidores".
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Person {
    pub username: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeoplePage {
    pub people: Vec<Person>,
    pub next_href: Option<String>,
}

/// Lê uma página de `/<usuario>/following/` ou `/followers/`. Deliberadamente tolerante:
/// pega qualquer link `/<usuario>/` dentro do conteúdo (fora de cabeçalho, rodapé e menus),
/// em vez de depender de um nome de classe específico.
pub fn parse_people_list(html: &str, owner: &str) -> PeoplePage {
    let doc = Html::parse_document(html);
    let a_sel = sel("a[href]");
    let img_sel = sel("img");
    let mut people: Vec<Person> = Vec::new();

    for a in doc.select(&a_sel) {
        let in_chrome = a
            .ancestors()
            .filter_map(scraper::ElementRef::wrap)
            .any(|e| matches!(e.value().name(), "header" | "footer" | "nav"));
        if in_chrome {
            continue;
        }
        let href = a.value().attr("href").unwrap_or("");
        let href = href.strip_prefix("https://letterboxd.com").unwrap_or(href);
        let Some(name) = href.strip_prefix('/').and_then(|r| r.strip_suffix('/')) else { continue };
        if !is_username(name) || name.eq_ignore_ascii_case(owner) {
            continue;
        }
        let username = name.to_ascii_lowercase();
        let text: String = a.text().collect::<Vec<_>>().join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
        let img = a.select(&img_sel).next();
        let text_name = Some(text).filter(|t| !t.is_empty());
        let display_name = text_name.clone().or_else(|| {
            img.and_then(|i| i.value().attr("alt")).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
        });
        let avatar_url = img.and_then(|i| i.value().attr("src")).map(str::to_string);

        match people.iter_mut().find(|p| p.username == username) {
            Some(p) => {
                // o texto do link (nome visível) vale mais que o `alt` da imagem
                p.display_name = text_name.or_else(|| p.display_name.take()).or(display_name);
                p.avatar_url = p.avatar_url.take().or(avatar_url);
            }
            None => people.push(Person { username, display_name, avatar_url }),
        }
    }

    let next_href = next_page_href(&doc);
    PeoplePage { people, next_href }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILMS_P1: &str = include_str!("../../../tests/fixtures/films_p1.html");
    const FILMS_P2: &str = include_str!("../../../tests/fixtures/films_p2.html");
    const WATCHLIST: &str = include_str!("../../../tests/fixtures/watchlist.html");
    const PROFILE: &str = include_str!("../../../tests/fixtures/profile.html");

    // HTML sintético (não é uma captura real do site) só para exercitar o parser tolerante.
    const PEOPLE: &str = r#"<html><body>
      <header><a href="/films/">Films</a><a href="/zed/">menu</a></header>
      <section><table><tr><td><a href="/ana_01/"><img src="https://a.ltrbxd.com/ana.jpg" alt="Ana"></a>
        <a href="/ana_01/">Ana Souza</a></td></tr>
        <tr><td><a href="/Bob/">Bob</a></td></tr>
        <tr><td><a href="/owner/">Dono</a></td></tr>
        <tr><td><a href="/lists/">x</a></td></tr></table>
        <div class="pagination"><div class="paginate-nextprev"><a class="next" href="/owner/following/page/2/">Older</a></div></div>
      </section><footer><a href="/zed2/">rodapé</a></footer></body></html>"#;

    #[test]
    fn people_list_tolerant() {
        let p = parse_people_list(PEOPLE, "Owner");
        let names: Vec<_> = p.people.iter().map(|x| x.username.as_str()).collect();
        assert_eq!(names, vec!["ana_01", "bob"]);
        assert_eq!(p.people[0].display_name.as_deref(), Some("Ana Souza"));
        assert_eq!(p.people[0].avatar_url.as_deref(), Some("https://a.ltrbxd.com/ana.jpg"));
        assert_eq!(p.next_href.as_deref(), Some("/owner/following/page/2/"));
    }

    #[test]
    fn film_page_imdb_link() {
        let html = r#"<p class="text-link"><a href="https://www.imdb.com/title/tt0241527/maindetails" data-track-action="IMDb">IMDb</a>
            <a href="https://www.themoviedb.org/movie/671/">TMDB</a></p>"#;
        assert_eq!(parse_film_imdb_id(html).as_deref(), Some("tt0241527"));
        assert_eq!(parse_film_imdb_id("<a href='https://imdb.com/title/tt/'>x</a>"), None);
        assert_eq!(parse_film_imdb_id("<html></html>"), None);
    }

    #[test]
    fn rss_latest_guid() {
        let xml = r#"<?xml version="1.0"?><rss><channel><title>x</title><guid>canal</guid>
            <item><title>Her, 2013 - ★★★★</title><guid isPermaLink="false">letterboxd-review-123</guid></item>
            <item><guid isPermaLink="false">letterboxd-watch-99</guid></item></channel></rss>"#;
        assert_eq!(parse_rss_latest(xml).as_deref(), Some("letterboxd-review-123"));
        assert_eq!(parse_rss_latest("<rss><channel></channel></rss>"), None);
    }

    #[test]
    fn username_variants() {
        for input in [
            "Test_User",
            "@test_user",
            "letterboxd.com/Test_User/",
            "https://letterboxd.com/test_user/films/page/2/",
            "  https://www.letterboxd.com/TEST_USER/?x=1 ",
        ] {
            assert_eq!(parse_username(input).unwrap(), "test_user", "{input}");
        }
        for bad in ["", "   ", "https://letterboxd.com/film/parasite-2019/", "a b", "https://google.com/x"] {
            assert!(parse_username(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn title_year_split() {
        assert_eq!(split_title_year("Parasite (2019)"), ("Parasite".into(), Some(2019)));
        assert_eq!(
            split_title_year("ERSATZ Short | \"Trench Dogs\" (2026)"),
            ("ERSATZ Short | \"Trench Dogs\"".into(), Some(2026))
        );
        assert_eq!(split_title_year("Sem Ano"), ("Sem Ano".into(), None));
        assert_eq!(split_title_year("Algo (Parte 2)"), ("Algo (Parte 2)".into(), None));
    }

    #[test]
    fn profile() {
        let p = parse_profile(PROFILE).unwrap();
        assert_eq!(p.username, "Test_User");
        assert_eq!(p.display_name.as_deref(), Some("Test_User"));
        assert_eq!(p.films_count, Some(201));
        assert!(p.avatar_url.unwrap().starts_with("https://a.ltrbxd.com/"));
    }

    #[test]
    fn films_page_1() {
        let page = parse_film_list(FILMS_P1);
        assert_eq!(page.items.len(), 72);
        assert_eq!(page.next_href.as_deref(), Some("/test_user/films/page/2/"));

        let first = &page.items[0];
        assert_eq!(first.slug, "ersatz-short-trench-dogs");
        assert_eq!(first.title, "ERSATZ Short | \"Trench Dogs\"");
        assert_eq!(first.year, Some(2026));
        assert_eq!(first.rating, Some(3.5));
        assert!(!first.liked);

        assert!(page.items.iter().any(|i| i.liked));
        assert!(page.items.iter().all(|i| i.rating.is_some()));
    }

    #[test]
    fn films_page_2_and_total() {
        let p2 = parse_film_list(FILMS_P2);
        assert_eq!(p2.items.len(), 72);
        assert_eq!(p2.next_href.as_deref(), Some("/test_user/films/page/3/"));
        assert!(p2.items.iter().any(|i| i.rating == Some(0.5) || i.rating == Some(1.0)));
    }

    #[test]
    fn watchlist() {
        let page = parse_film_list(WATCHLIST);
        assert_eq!(page.items.len(), 100);
        assert_eq!(page.items[0].slug, "naked");
        assert_eq!(page.items[0].year, Some(1993));
        assert!(page.items.iter().all(|i| i.rating.is_none() && !i.liked));
        assert_eq!(page.next_href.as_deref(), Some("/test_user/watchlist/page/2/"));
        assert_eq!(page.total, Some(413)); // contador "413 films" do cabeçalho
    }

    #[test]
    fn empty_html_gives_empty_page() {
        let page = parse_film_list("<html><body></body></html>");
        assert!(page.items.is_empty() && page.next_href.is_none());
    }
}
