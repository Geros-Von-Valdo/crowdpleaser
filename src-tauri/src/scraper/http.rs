//! Cliente HTTP do Letterboxd: uma requisição por vez, em ritmo calmo, sem insistir em bloqueios.

use crate::error::{AppError, AppResult, BlockReason, Site};
use crate::net::{self, Throttle};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const BASE: &str = "https://letterboxd.com";

/// (pausa mínima, variação máxima) em ms entre requisições ao Letterboxd: 3–5 s por página.
/// Cada página já traz 72 filmes (assistidos) ou 100 (watchlist), então um perfil inteiro
/// são poucas requisições. Só as listas vêm do Letterboxd; os detalhes vêm do IMDb.
pub const LIST_DELAY: (u64, u64) = (3000, 2000);

/// Pausa extra depois de cada perfil (baixado, cancelado ou com erro): clicar em baixar/cancelar
/// várias vezes seguidas não vira uma rajada de requisições.
pub const PROFILE_REST: Duration = Duration::from_secs(6);

/// Depois de um bloqueio (403/429/anti-bot) o app fica um tempo sem tocar no site: 2 min, e o
/// dobro a cada bloqueio seguido (até 30 min). Insistir durante o bloqueio só o prolonga.
const COOLDOWN_BASE_SECS: u64 = 120;
const COOLDOWN_MAX_SECS: u64 = 30 * 60;

/// Duração da pausa após o `strikes`-ésimo bloqueio seguido (1, 2, 3...).
pub fn cooldown_secs(strikes: u32) -> u64 {
    let shift = strikes.saturating_sub(1).min(10);
    (COOLDOWN_BASE_SECS << shift).min(COOLDOWN_MAX_SECS)
}

#[derive(Default)]
struct Cooldown {
    until: Option<Instant>,
    strikes: u32,
}

const MAX_ATTEMPTS: u32 = 3;

pub struct Client {
    inner: reqwest::Client,
    throttle: Throttle,
    cooldown: Mutex<Cooldown>,
}

impl Client {
    pub fn new((min_delay_ms, jitter_ms): (u64, u64)) -> AppResult<Self> {
        Ok(Self {
            inner: net::client(net::USER_AGENT, Duration::from_secs(30))?,
            throttle: Throttle::new(min_delay_ms, jitter_ms),
            cooldown: Mutex::new(Cooldown::default()),
        })
    }

    /// Pausa extra antes da próxima requisição (ver [`PROFILE_REST`]).
    pub fn rest(&self, pause: Duration) {
        self.throttle.rest(pause);
    }

    /// Segundos que faltam da pausa pós-bloqueio, se houver.
    fn cooling(&self) -> Option<u64> {
        let c = self.cooldown.lock().unwrap_or_else(|e| e.into_inner());
        c.until.and_then(|u| u.checked_duration_since(Instant::now())).map(|d| d.as_secs().max(1))
    }

    fn strike(&self) {
        let mut c = self.cooldown.lock().unwrap_or_else(|e| e.into_inner());
        c.strikes += 1;
        c.until = Some(Instant::now() + Duration::from_secs(cooldown_secs(c.strikes)));
    }

    fn clear_strikes(&self) {
        let mut c = self.cooldown.lock().unwrap_or_else(|e| e.into_inner());
        c.strikes = 0;
        c.until = None;
    }

    /// `path` deve começar com `/` (ex.: `/usuario/films/`). Uma requisição por vez.
    /// 404 vira [`AppError::PageNotFound`]; 403/429/anti-bot viram [`AppError::Blocked`], sem nova
    /// tentativa, e abrem uma pausa em que tudo falha na hora com [`AppError::CoolingDown`].
    pub async fn get(&self, path: &str) -> AppResult<String> {
        if !path.starts_with('/') || path.starts_with("//") {
            return Err(AppError::Internal { detail: format!("invalid path: {path}") });
        }
        let blocked = |reason| AppError::Blocked { site: Site::Letterboxd, reason };
        let url = format!("{BASE}{path}");

        let cooling = |seconds| AppError::CoolingDown { site: Site::Letterboxd, seconds };
        if let Some(s) = self.cooling() {
            return Err(cooling(s));
        }

        let mut attempt = 0;
        loop {
            attempt += 1;
            self.throttle.wait().await;
            // alguém pode ter sido bloqueado enquanto esta esperava a vez
            if let Some(s) = self.cooling() {
                return Err(cooling(s));
            }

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
                        self.strike();
                        return Err(blocked(BlockReason::Challenge));
                    }
                    self.clear_strikes();
                    return Ok(body);
                }
                404 => return Err(AppError::PageNotFound),
                // Nunca insistir quando o site pede para parar.
                403 => {
                    self.strike();
                    return Err(blocked(BlockReason::Forbidden));
                }
                429 => {
                    self.strike();
                    return Err(blocked(BlockReason::TooManyRequests));
                }
                500..=599 if attempt < MAX_ATTEMPTS => {
                    tokio::time::sleep(Duration::from_secs(15 * attempt as u64)).await;
                }
                status => return Err(AppError::Http { site: Site::Letterboxd, status }),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cooldown_doubles_and_caps() {
        assert_eq!(cooldown_secs(1), 120);
        assert_eq!(cooldown_secs(2), 240);
        assert_eq!(cooldown_secs(3), 480);
        assert_eq!(cooldown_secs(5), COOLDOWN_MAX_SECS);
        assert_eq!(cooldown_secs(40), COOLDOWN_MAX_SECS);
    }

    #[test]
    fn cooling_down_fails_fast_without_network() {
        let c = Client::new((0, 0)).unwrap();
        c.strike();
        let r = tauri::async_runtime::block_on(c.get("/someone/"));
        assert!(matches!(r, Err(AppError::CoolingDown { site: Site::Letterboxd, seconds }) if seconds > 100 && seconds <= 120));
        c.clear_strikes();
        assert!(c.cooling().is_none());
    }
}
