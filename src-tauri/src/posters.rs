//! Pôsteres do IMDb SEM chave de API.
//!
//! Usa o JSON de autocompletar do próprio site do IMDb (`.../suggestion/t/tt0137523.json`),
//! que devolve o título com a URL da imagem do pôster. É um endpoint NÃO documentado:
//! pode mudar sem aviso. Por isso: pausas educadas, dois hosts como reserva e parada
//! imediata em caso de bloqueio (403/429).

use serde_json::Value;
use std::{
    fmt,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{sync::Mutex, time::Instant};

const HOSTS: [&str; 2] = ["https://v3.sg.media-imdb.com", "https://v2.sg.media-imdb.com"];
/// ~0,7–1,2 s entre consultas.
const MIN_DELAY_MS: u64 = 700;
const JITTER_MS: u64 = 500;

#[derive(Debug)]
pub enum PosterError {
    /// 403/429: parar tudo
    Blocked(String),
    Network(String),
    Http(u16),
}

impl fmt::Display for PosterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PosterError::Blocked(why) => write!(f, "O IMDb recusou a requisição ({why}). Pare um pouco e tente mais tarde."),
            PosterError::Network(e) => write!(f, "Erro de rede ao buscar pôsteres: {e}"),
            PosterError::Http(c) => write!(f, "O IMDb respondeu com erro HTTP {c}."),
        }
    }
}

/// Extrai a URL do pôster do resultado cujo `id` é o `tconst` pedido.
pub fn parse_suggestion(body: &str, tconst: &str) -> Result<Option<String>, String> {
    let v: Value = serde_json::from_str(body).map_err(|e| format!("resposta inválida do IMDb: {e}"))?;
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

fn jitter() -> u64 {
    let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.subsec_nanos() as u64).unwrap_or(0);
    n % (JITTER_MS + 1)
}

pub struct Posters {
    http: reqwest::Client,
    last: Mutex<Option<Instant>>,
}

impl Posters {
    pub fn new() -> Result<Self, String> {
        let http = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (compatible; LetterboxAnalyzer/0.1; projeto pessoal)")
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self { http, last: Mutex::new(None) })
    }

    async fn throttle(&self) {
        let mut last = self.last.lock().await;
        if let Some(t) = *last {
            let wait = Duration::from_millis(MIN_DELAY_MS + jitter());
            let elapsed = t.elapsed();
            if elapsed < wait {
                tokio::time::sleep(wait - elapsed).await;
            }
        }
        *last = Some(Instant::now());
    }

    /// `Ok(None)` = o IMDb não tem pôster para este título.
    pub async fn poster_for(&self, tconst: &str) -> Result<Option<String>, PosterError> {
        let mut last_err = PosterError::Network("nenhum host respondeu".into());
        for host in HOSTS {
            self.throttle().await;
            let url = format!("{host}/suggestion/t/{tconst}.json");
            let resp = match self.http.get(&url).send().await {
                Ok(r) => r,
                Err(e) => {
                    last_err = PosterError::Network(e.without_url().to_string());
                    continue; // tenta o host reserva
                }
            };
            match resp.status().as_u16() {
                200 => {
                    let body = resp.text().await.map_err(|e| PosterError::Network(e.without_url().to_string()))?;
                    return parse_suggestion(&body, tconst).map_err(PosterError::Network);
                }
                404 => return Ok(None),
                403 => return Err(PosterError::Blocked("HTTP 403".into())),
                429 => return Err(PosterError::Blocked("muitas requisições, HTTP 429".into())),
                code => last_err = PosterError::Http(code),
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
