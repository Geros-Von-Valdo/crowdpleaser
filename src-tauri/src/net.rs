//! Peças de rede compartilhadas: identificação do app (User-Agent), construção de clientes HTTP
//! e o ritmo educado entre requisições (pausa mínima + variação aleatória).

use crate::error::{AppError, AppResult};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::{sync::Mutex, time::Instant};

/// Identificação do app nas requisições ao Letterboxd e aos arquivos do IMDb.
pub const USER_AGENT: &str = "Crowdpleaser/0.1 (projeto pessoal; leitura de dados publicos)";
/// Os servidores de imagem/autocompletar do IMDb respondem melhor a um UA "de navegador".
pub const BROWSER_USER_AGENT: &str = "Mozilla/5.0 (compatible; Crowdpleaser/0.1; projeto pessoal)";

/// Cliente HTTP com User-Agent e tempo limite total.
pub fn client(user_agent: &str, timeout: Duration) -> AppResult<reqwest::Client> {
    build(builder(user_agent, timeout))
}

/// Finaliza um `builder` (falha só se a pilha TLS não puder ser iniciada).
pub fn build(builder: reqwest::ClientBuilder) -> AppResult<reqwest::Client> {
    builder.build().map_err(|e| AppError::Internal { detail: e.to_string() })
}

/// Ponto de partida para quem precisa ajustar algo além do padrão (ex.: redirecionamentos).
pub fn builder(user_agent: &str, timeout: Duration) -> reqwest::ClientBuilder {
    reqwest::Client::builder().user_agent(user_agent).timeout(timeout)
}

/// Variação de 0 a `max_ms` ms, para as requisições não saírem num ritmo mecânico.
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

/// Garante uma pausa mínima (+ variação) entre requisições sucessivas do mesmo cliente.
pub struct Throttle {
    last: Mutex<Option<Instant>>,
    /// pausa extra pedida por [`Throttle::rest`]: nenhuma requisição antes deste instante
    not_before: std::sync::Mutex<Option<Instant>>,
    min_delay: Duration,
    jitter_ms: u64,
}

impl Throttle {
    pub fn new(min_delay_ms: u64, jitter_ms: u64) -> Self {
        Self { last: Mutex::new(None), not_before: std::sync::Mutex::new(None), min_delay: Duration::from_millis(min_delay_ms), jitter_ms }
    }

    /// A próxima requisição só sai depois de `pause` a partir de agora (além da pausa normal).
    pub fn rest(&self, pause: Duration) {
        let mut nb = self.not_before.lock().unwrap_or_else(|e| e.into_inner());
        let at = Instant::now() + pause;
        if nb.is_none_or(|t| t < at) {
            *nb = Some(at);
        }
    }

    /// Espera o necessário desde a última chamada e marca o instante atual.
    pub async fn wait(&self) {
        let mut last = self.last.lock().await;
        if let Some(t) = *last {
            let wait = self.min_delay + jitter(self.jitter_ms);
            let elapsed = t.elapsed();
            if elapsed < wait {
                tokio::time::sleep(wait - elapsed).await;
            }
        }
        let hold = *self.not_before.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(t) = hold {
            tokio::time::sleep_until(t).await;
        }
        *last = Some(Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jitter_stays_in_range() {
        assert_eq!(jitter(0), Duration::ZERO);
        for _ in 0..50 {
            assert!(jitter(500) <= Duration::from_millis(500));
        }
    }
}
