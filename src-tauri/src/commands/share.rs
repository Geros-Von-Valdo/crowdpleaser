//! Exportação de imagem: pôsteres/avatares como data URL para o canvas e gravação do PNG final.

use crate::error::AppResult;
use crate::share;
use tauri::{AppHandle, Manager};

#[tauri::command]
pub async fn fetch_image(url: String) -> AppResult<String> {
    share::fetch_as_data_url(&url).await
}

/// Grava o PNG em Downloads (ou Imagens) e devolve o caminho final.
#[tauri::command]
pub fn save_image(app: AppHandle, name: String, data: String) -> AppResult<String> {
    let dir = app.path().download_dir().or_else(|_| app.path().picture_dir())?;
    let path = share::save_png(&dir, &name, &data)?;
    Ok(path.to_string_lossy().into_owned())
}
