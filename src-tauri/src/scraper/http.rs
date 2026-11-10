use std::{
    fmt,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{sync::Mutex, time::Instant};

pub const BASE: &str = "https://letterboxd.com";

/// (pausa mínima, jitter máximo) em ms entre requisições ao Letterboxd: 2–4 s por página.
/// Cada página já traz 72 filmes (assistidos) ou 100 (watchlist), então um perfil inteiro
/// são poucas requisições. Só as listas vêm do Letterboxd; os detalhes vêm do IMDb.
pub const LIST_DELAY: (u64, u64) = (2000, 2000);

const MAX_ATTEMPTS: u32 = 3;
const USER_AGENT: &str = "LetterboxAnalyzer/0.1 (projeto pessoal; leitura de perfis publicos)";

#[derive(Debug)]
pub enum FetchError {
    NotFound,
    /// 403 / 429 / desafio anti-bot: NÃO insistir.
    Blocked(String),
    Http(u16),
    Network(String),
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FetchError::NotFound => write!(f, "Página não encontrada (perfil inexistente ou privado)."),
            FetchError::Blocked(why) => write!(
                f,
                "O Letterboxd bloqueou a requisição ({why}). Pare por um tempo e tente mais tarde."
            ),
            FetchError::Http(code) => write!(f, "O Letterboxd respondeu com erro HTTP {code}."),
            FetchError::Network(e) => write!(f, "Erro de rede: {e}"),
        }
    }
}

fn jitter(max_ms: u64) -> Duration {
    if max_ms == 0 {
        return Duration::ZERO;
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64)
        .unwrap_or(0);
    Duration::from_millis(nanos % (max_ms + 1))
}

pub struct Client {
    inner: reqwest::Client,
    last_request: Mutex<Option<Instant>>,
    min_delay: Duration,
    jitter_ms: u64,
}

impl Client {
    pub fn new((min_delay_ms, jitter_ms): (u64, u64)) -> Result<Self, String> {
        let inner = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            inner,
            last_request: Mutex::new(None),
            min_delay: Duration::from_millis(min_delay_ms),
            jitter_ms,
        })
    }

    /// `path` deve começar com `/` (ex.: `/usuario/films/`). Uma requisição por vez.
    pub async fn get(&self, path: &str) -> Result<String, FetchError> {
        if !path.starts_with('/') || path.starts_with("//") {
            return Err(FetchError::Network(format!("caminho inválido: {path}")));
        }
        let url = format!("{BASE}{path}");

        let mut attempt = 0;
        loop {
            attempt += 1;
            self.throttle().await;

            let resp = match self.inner.get(&url).send().await {
                Ok(r) => r,
                Err(e) if attempt < MAX_ATTEMPTS => {
                    let _ = e;
                    tokio::time::sleep(Duration::from_secs(5 * attempt as u64)).await;
                    continue;
                }
                Err(e) => return Err(FetchError::Network(e.to_string())),
            };

            match resp.status().as_u16() {
                200 => {
                    let body = resp.text().await.map_err(|e| FetchError::Network(e.to_string()))?;
                    if body.contains("Just a moment...") && body.contains("challenge") {
                        return Err(FetchError::Blocked("verificação anti-bot".into()));
                    }
                    return Ok(body);
                }
                404 => return Err(FetchError::NotFound),
                // Nunca insistir quando o site pede para parar.
                403 => return Err(FetchError::Blocked("HTTP 403".into())),
                429 => return Err(FetchError::Blocked("muitas requisições, HTTP 429".into())),
                500..=599 if attempt < MAX_ATTEMPTS => {
                    tokio::time::sleep(Duration::from_secs(15 * attempt as u64)).await;
                }
                code => return Err(FetchError::Http(code)),
            }
        }
    }

    async fn throttle(&self) {
        let mut last = self.last_request.lock().await;
        if let Some(t) = *last {
            let wait = self.min_delay + jitter(self.jitter_ms);
            let elapsed = t.elapsed();
            if elapsed < wait {
                tokio::time::sleep(wait - elapsed).await;
            }
        }
        *last = Some(Instant::now());
    }
}
