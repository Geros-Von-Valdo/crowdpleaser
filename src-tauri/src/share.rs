//! Apoio à exportação de imagens: baixa pôsteres como data URL (o canvas do front não pode ler
//! imagens de outro domínio sem CORS) e grava o PNG final na pasta de Downloads.

use base64::{engine::general_purpose::STANDARD, Engine};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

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

fn unique_path(dir: &PathBuf, file: &str) -> PathBuf {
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

#[tauri::command]
pub async fn fetch_image(url: String) -> Result<String, String> {
    if !allowed_image_host(&url) {
        return Err("endereço de imagem não permitido".into());
    }
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (compatible; LetterboxAnalyzer/0.1; projeto pessoal)")
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status().as_u16()));
    }
    let mime = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("image/jpeg")
        .to_string();
    if !mime.starts_with("image/") {
        return Err("a resposta não é uma imagem".into());
    }
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err("imagem grande demais".into());
    }
    Ok(format!("data:{mime};base64,{}", STANDARD.encode(&bytes)))
}

/// Grava o PNG (base64, com ou sem prefixo `data:`) em Downloads e devolve o caminho final.
#[tauri::command]
pub fn save_image(app: AppHandle, name: String, data: String) -> Result<String, String> {
    let b64 = data.split_once("base64,").map(|(_, b)| b).unwrap_or(&data);
    let bytes = STANDARD.decode(b64.trim()).map_err(|e| format!("imagem inválida: {e}"))?;
    if !bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Err("os dados não são um PNG".into());
    }
    let dir = app.path().download_dir().or_else(|_| app.path().picture_dir()).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = unique_path(&dir, &safe_file_name(&name));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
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
    fn file_names_are_sanitised() {
        assert_eq!(safe_file_name("Match Gabriel & Caio!.png"), "Match-Gabriel---Caio.png");
        assert_eq!(safe_file_name("../../x"), "x.png");
        assert_eq!(safe_file_name("???"), "imagem.png");
    }
}
