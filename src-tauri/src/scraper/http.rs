//! Cliente HTTP do Letterboxd: uma requisição por vez, em ritmo calmo, sem insistir em bloqueios.

use crate::error::{AppError, AppResult, BlockReason, Site};
use crate::net::{self, Throttle};
use std::time::Duration;

pub const BASE: &str = "https://letterboxd.com";

/// (pausa mínima, variação máxima) em ms entre requisições ao Letterboxd: 2–4 s por página.
/// Cada página já traz 72 filmes (assistidos) ou 100 (watchlist), então um perfil inteiro
/// são poucas requisições. Só as listas vêm do Letterboxd; os detalhes vêm do IMDb.
pub const LIST_DELAY: (u64, u64) = (2000, 2000);

const MAX_ATTEMPTS: u32 = 3;

pub struct Client {
    inner: reqwest::Client,
    throttle: Throttle,
}

impl Client {
    pub fn new((min_delay_ms, jitter_ms): (u64, u64)) -> AppResult<Self> {
        Ok(Self {
            inner: net::client(net::USER_AGENT, Duration::from_secs(30))?,
            throttle: Throttle::new(min_delay_ms, jitter_ms),
        })
    }

    /// `path` deve começar com `/` (ex.: `/usuario/films/`). Uma requisição por vez.
    /// 404 vira [`AppError::PageNotFound`]; 403/429/anti-bot viram [`AppError::Blocked`], sem nova tentativa.
    pub async fn get(&self, path: &str) -> AppResult<String> {
        if !path.starts_with('/') || path.starts_with("//") {
            return Err(AppError::Internal { detail: format!("invalid path: {path}") });
        }
        let blocked = |reason| AppError::Blocked { site: Site::Letterboxd, reason };
        let url = format!("{BASE}{path}");

        let mut attempt = 0;
        loop {
            attempt += 1;
            self.throttle.wait().await;

            let resp = match self.inner.get(&url).send().await {
                Ok(r) => r,
                Err(_) if attempt < MAX_ATTEMPTS => {
                    tokio::time::sleep(Duration::from_secs(5 * attempt as u64)).await;
                    continue;
                }
                Err(e) => return Err(e.into()),
            };

            match resp.status().as_u16() {
                200 => {
                    let body = resp.text().await?;
                    if body.contains("Just a moment...") && body.contains("challenge") {
                        return Err(blocked(BlockReason::Challenge));
                    }
                    return Ok(body);
                }
                404 => return Err(AppError::PageNotFound),
                // Nunca insistir quando o site pede para parar.
                403 => return Err(blocked(BlockReason::Forbidden)),
                429 => return Err(blocked(BlockReason::TooManyRequests)),
                500..=599 if attempt < MAX_ATTEMPTS => {
                    tokio::time::sleep(Duration::from_secs(15 * attempt as u64)).await;
                }
                status => return Err(AppError::Http { site: Site::Letterboxd, status }),
            }
        }
    }
}
