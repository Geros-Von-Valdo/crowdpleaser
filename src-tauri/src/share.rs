//! Apoio à exportação de imagens: baixa pôsteres como data URL (o canvas do front não pode ler
//! imagens de outro domínio sem CORS) e grava o PNG final na pasta de Downloads.

use crate::error::{AppError, AppResult};
use crate::net;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

const MAX_IMAGE_BYTES: usize = 6 * 1024 * 1024;

/// Só imagens do IMDb/Amazon (pôsteres) e do Letterboxd (fotos de perfil); o comando não serve de proxy genérico.
pub fn allowed_image_host(url: &str) -> bool {
    let Ok(u) = reqwest::Url::parse(url) else { return false };
    if u.scheme() != "https" {
        return false;
    }
    let host = u.host_str().unwrap_or("");
    const OK: [&str; 3] = ["media-amazon.com", "imdb.com", "ltrbxd.com"];
    OK.iter().any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

/// Nome seguro para arquivo: letras, números, `-` e `_`; sempre termina em .png.
pub fn safe_file_name(name: &str) -> String {
    let stem: String = name
        .trim_end_matches(".png")
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect();
    let stem = stem.trim_matches('-');
    format!("{}.png", if stem.is_empty() { "imagem" } else { stem })
}

fn unique_path(dir: &Path, file: &str) -> PathBuf {
    let first = dir.join(file);
    if !first.exists() {
        return first;
    }
    let stem = file.trim_end_matches(".png");
    (2..)
        .map(|n| dir.join(format!("{stem}-{n}.png")))
        .find(|p| !p.exists())
        .expect("sequência infinita")
}

/// Baixa uma imagem permitida e devolve como data URL. Redirecionamentos só são seguidos
/// se continuarem dentro dos hosts permitidos.
pub async fn fetch_as_data_url(url: &str) -> AppResult<String> {
    if !allowed_image_host(url) {
        return Err(AppError::ImageNotAllowed);
    }
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 5 || !allowed_image_host(attempt.url().as_str()) {
            attempt.stop()
        } else {
            attempt.follow()
        }
    });
    let client = net::build(net::builder(net::BROWSER_USER_AGENT, Duration::from_secs(20)).redirect(policy))?;
    let resp = client.get(url).send().await?;
    if !resp.status().is_success() {
        return Err(AppError::Network { detail: format!("HTTP {}", resp.status().as_u16()) });
    }
    let mime = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("image/jpeg")
        .to_string();
    if !mime.starts_with("image/") {
        return Err(AppError::NotAnImage);
    }
    if resp.content_length().is_some_and(|n| n as usize > MAX_IMAGE_BYTES) {
        return Err(AppError::ImageTooLarge);
    }
    let bytes = resp.bytes().await?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(AppError::ImageTooLarge);
    }
    Ok(format!("data:{mime};base64,{}", STANDARD.encode(&bytes)))
}

/// Grava o PNG (base64, com ou sem prefixo `data:`) em `dir` sem sobrescrever nada e devolve o caminho final.
pub fn save_png(dir: &Path, name: &str, data: &str) -> AppResult<PathBuf> {
    let b64 = data.split_once("base64,").map(|(_, b)| b).unwrap_or(data);
    let bytes = STANDARD.decode(b64.trim()).map_err(|e| AppError::InvalidImage { detail: e.to_string() })?;
    if !bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Err(AppError::InvalidImage { detail: "not a PNG".into() });
    }
    std::fs::create_dir_all(dir)?;
    let path = unique_path(dir, &safe_file_name(name));
    std::fs::write(&path, bytes)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_imdb_image_hosts_over_https() {
        assert!(allowed_image_host("https://m.media-amazon.com/images/M/MV5B._V1_UX200_.jpg"));
        assert!(allowed_image_host("https://www.imdb.com/x.jpg"));
        assert!(allowed_image_host("https://a.ltrbxd.com/resized/avatar/twitter/1/2/3/shard/avtr-0-80-0-80-crop.jpg"));
        assert!(!allowed_image_host("https://ltrbxd.com.evil.com/x.jpg"));
        assert!(!allowed_image_host("https://notltrbxd.com/x.jpg"));
        assert!(!allowed_image_host("http://m.media-amazon.com/x.jpg"));
        assert!(!allowed_image_host("https://evil.com/m.media-amazon.com/x.jpg"));
        assert!(!allowed_image_host("https://media-amazon.com.evil.com/x.jpg"));
        assert!(!allowed_image_host("file:///etc/passwd"));
        assert!(!allowed_image_host("lixo"));
    }

    #[test]
    fn png_is_saved_without_overwriting() {
        let dir = std::env::temp_dir().join(format!("lb-share-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let png = format!("data:image/png;base64,{}", STANDARD.encode([0x89, b'P', b'N', b'G', 1, 2, 3]));
        let a = save_png(&dir, "Match", &png).unwrap();
        let b = save_png(&dir, "Match", &png).unwrap();
        assert_eq!(a.file_name().unwrap(), "Match.png");
        assert_eq!(b.file_name().unwrap(), "Match-2.png");
        assert!(save_png(&dir, "x", "data:image/png;base64,AAAA").is_err()); // não é PNG
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn file_names_are_sanitised() {
        assert_eq!(safe_file_name("Match Gabriel & Caio!.png"), "Match-Gabriel---Caio.png");
        assert_eq!(safe_file_name("../../x"), "x.png");
        assert_eq!(safe_file_name("???"), "imagem.png");
    }
}
