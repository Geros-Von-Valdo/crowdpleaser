//! Erros do app com código estável. O backend não monta texto para a tela: o front traduz cada
//! código pelo i18n (`errors.<code>`), no idioma escolhido. Os campos viram parâmetros da mensagem.
//!
//! No JSON: `{ "code": "profileNotFound", "username": "fulano" }`.

use serde::Serialize;
use std::fmt;

/// De qual site veio a resposta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Site {
    Letterboxd,
    #[serde(rename = "IMDb")]
    Imdb,
}

/// Por que o site recusou (em todos os casos o app para de insistir).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BlockReason {
    /// HTTP 403
    Forbidden,
    /// HTTP 429
    TooManyRequests,
    /// página de verificação anti-bot
    Challenge,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "code", rename_all = "camelCase")]
pub enum AppError {
    // ---- perfis ----
    /// o texto digitado não é um perfil
    InvalidProfile { input: String },
    ProfileNotFound { username: String },
    /// a página veio, mas não deu para ler o perfil (o site mudou?)
    ProfileUnreadable,
    /// página inexistente ou privada
    PageNotFound,
    NoMainProfile,

    // ---- rede ----
    Blocked { site: Site, reason: BlockReason },
    /// o site bloqueou há pouco: o app fica `seconds` sem fazer requisições (nada foi enviado)
    CoolingDown { site: Site, seconds: u64 },
    Http { site: Site, status: u16 },
    UnexpectedResponse { site: Site },
    Network { detail: String },

    // ---- tarefas em segundo plano ----
    ImportRunning,
    PostersRunning,
    /// alguma tarefa de download impede apagar dados agora
    DownloadRunning,
    Cancelled,

    // ---- arquivos do IMDb ----
    ImdbDownload { file: String, detail: String },
    /// falhou a atualização forçada (os filmes sem correspondência continuam na fila)
    ImdbRefresh { cause: Box<AppError> },
    /// arquivo corrompido ou incompleto (será baixado de novo)
    ImdbRead { detail: String },

    // ---- exportação de imagem ----
    ImageNotAllowed,
    NotAnImage,
    ImageTooLarge,
    InvalidImage { detail: String },

    // ---- genéricos ----
    Database { detail: String },
    Io { detail: String },
    Internal { detail: String },
}

pub type AppResult<T> = Result<T, AppError>;

impl fmt::Display for AppError {
    /// Só para logs e testes: o texto para a pessoa é montado no front.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match serde_json::to_string(self) {
            Ok(json) => f.write_str(&json),
            Err(_) => write!(f, "{self:?}"),
        }
    }
}

impl std::error::Error for AppError {}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        AppError::Database { detail: e.to_string() }
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::Io { detail: e.to_string() }
    }
}

impl From<reqwest::Error> for AppError {
    fn from(e: reqwest::Error) -> Self {
        AppError::Network { detail: e.without_url().to_string() }
    }
}

impl From<tauri::Error> for AppError {
    fn from(e: tauri::Error) -> Self {
        AppError::Internal { detail: e.to_string() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_has_code_and_params() {
        let v = serde_json::to_value(AppError::ProfileNotFound { username: "ana".into() }).unwrap();
        assert_eq!(v, serde_json::json!({ "code": "profileNotFound", "username": "ana" }));

        let v = serde_json::to_value(AppError::Blocked { site: Site::Imdb, reason: BlockReason::TooManyRequests }).unwrap();
        assert_eq!(v, serde_json::json!({ "code": "blocked", "site": "IMDb", "reason": "tooManyRequests" }));

        let v = serde_json::to_value(AppError::ImdbRefresh { cause: Box::new(AppError::Cancelled) }).unwrap();
        assert_eq!(v, serde_json::json!({ "code": "imdbRefresh", "cause": { "code": "cancelled" } }));
    }
}
