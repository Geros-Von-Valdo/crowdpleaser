//! Configurações simples (chave → texto) guardadas no banco.

use crate::error::AppResult;
use crate::store;
use tauri::AppHandle;

// `async` + `blocking`: fora da thread da janela (ver `profiles::list_profiles`).
#[tauri::command]
pub async fn get_setting(app: AppHandle, key: String) -> AppResult<Option<String>> {
    super::blocking(&app, move |db| db.with(|c| store::get_setting(c, &key))).await
}

#[tauri::command]
pub async fn set_setting(app: AppHandle, key: String, value: String) -> AppResult<()> {
    super::blocking(&app, move |db| db.with(|c| store::set_setting(c, &key, &value))).await
}
