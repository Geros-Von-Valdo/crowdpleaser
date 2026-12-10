//! Pôsteres do IMDb SEM chave de API.
//!
//! Usa o JSON de autocompletar do próprio site do IMDb (`.../suggestion/t/tt0137523.json`),
//! que devolve o título com a URL da imagem do pôster. É um endpoint NÃO documentado:
//! pode mudar sem aviso. Por isso: pausas educadas, dois hosts como reserva e parada
//! imediata em caso de bloqueio (403/429).

use crate::error::{AppError, AppResult, BlockReason, Site};
use crate::net::{self, Throttle};
use serde_json::Value;
use std::time::Duration;

const HOSTS: [&str; 2] = ["https://v3.sg.media-imdb.com", "https://v2.sg.media-imdb.com"];
/// ~0,7–1,2 s entre consultas.
const MIN_DELAY_MS: u64 = 700;
const JITTER_MS: u64 = 500;

/// Extrai a URL do pôster do resultado cujo `id` é o `tconst` pedido.
pub fn parse_suggestion(body: &str, tconst: &str) -> AppResult<Option<String>> {
    let v: Value = serde_json::from_str(body).map_err(|_| AppError::UnexpectedResponse { site: Site::Imdb })?;
    let hit = v
        .get("d")
        .and_then(|d| d.as_array())
        .and_then(|list| list.iter().find(|h| h.get("id").and_then(|i| i.as_str()) == Some(tconst)));
    Ok(hit
        .and_then(|h| h.get("i"))
        .and_then(|i| i.get("imageUrl"))
        .and_then(|u| u.as_str())
        .filter(|u| u.starts_with("https://"))
        .map(str::to_string))
}

pub struct Posters {
    http: reqwest::Client,
    throttle: Throttle,
}

impl Posters {
    pub fn new() -> AppResult<Self> {
        Ok(Self {
            http: net::client(net::BROWSER_USER_AGENT, Duration::from_secs(20))?,
            throttle: Throttle::new(MIN_DELAY_MS, JITTER_MS),
        })
    }

    /// `Ok(None)` = o IMDb não tem pôster para este título. 403/429 viram [`AppError::Blocked`]:
    /// quem chama deve parar tudo.
    pub async fn poster_for(&self, tconst: &str) -> AppResult<Option<String>> {
        let blocked = |reason| AppError::Blocked { site: Site::Imdb, reason };
        let mut last_err = AppError::Network { detail: "no host answered".into() };
        for host in HOSTS {
            self.throttle.wait().await;
            let url = format!("{host}/suggestion/t/{tconst}.json");
            let resp = match self.http.get(&url).send().await {
                Ok(r) => r,
                Err(e) => {
                    last_err = e.into();
                    continue; // tenta o host reserva
                }
            };
            match resp.status().as_u16() {
                200 => {
                    let body = resp.text().await?;
                    return parse_suggestion(&body, tconst);
                }
                404 => return Ok(None),
                403 => return Err(blocked(BlockReason::Forbidden)),
                429 => return Err(blocked(BlockReason::TooManyRequests)),
                status => last_err = AppError::Http { site: Site::Imdb, status },
            }
        }
        Err(last_err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Formato conhecido do autocompletar do IMDb (escrito a mão; não capturado ao vivo).
    const SAMPLE: &str = r#"{"d":[
        {"i":{"height":3000,"imageUrl":"https://m.media-amazon.com/images/M/MV5BX._V1_.jpg","width":2000},
         "id":"tt0137523","l":"Fight Club","q":"feature","qid":"movie","rank":150,"s":"Brad Pitt","y":1999},
        {"id":"nm0000093","l":"Brad Pitt","s":"Actor"}],"q":"tt0137523","v":1}"#;

    #[test]
    fn picks_poster_of_the_right_id() {
        assert_eq!(
            parse_suggestion(SAMPLE, "tt0137523").unwrap().as_deref(),
            Some("https://m.media-amazon.com/images/M/MV5BX._V1_.jpg")
        );
    }

    #[test]
    fn missing_pieces_are_none_not_errors() {
        assert_eq!(parse_suggestion(SAMPLE, "tt0000000").unwrap(), None); // outro id
        assert_eq!(parse_suggestion(SAMPLE, "nm0000093").unwrap(), None); // sem imagem
        assert_eq!(parse_suggestion(r#"{"d":[],"q":"x","v":1}"#, "tt1").unwrap(), None);
        assert_eq!(parse_suggestion(r#"{"d":[{"id":"tt1","i":{"imageUrl":"http://x"}}]}"#, "tt1").unwrap(), None); // só https
    }

    #[test]
    fn garbage_is_an_error() {
        assert!(parse_suggestion("<html>", "tt1").is_err());
    }
}
