mod analysis;
mod commands;
mod db;
mod imdb;
mod posters;
mod scraper;
mod share;
mod store;

use std::sync::Mutex;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let path = dir.join("letterbox.db");
            let conn = db::open(&path)?;
            app.manage(commands::Enricher::default());
            app.manage(commands::Db {
                conn: Mutex::new(conn),
                path,
            });
            // Ícone da janela/barra de tarefas definido em tempo de execução: não depende do ícone
            // embutido no .exe (que o Windows guarda em cache e só muda ao recompilar).
            if let Some(win) = app.get_webview_window("main") {
                let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/icon.png"))?;
                let _ = win.set_icon(icon);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::db_status,
            commands::add_profile,
            commands::sync_profile,
            commands::list_profiles,
            commands::remove_profile,
            commands::enrichment_status,
            commands::start_enrichment,
            commands::stop_enrichment,
            commands::fetch_posters,
            commands::profile_stats,
            commands::compare_profiles,
            commands::recommend_group,
            commands::get_setting,
            commands::set_setting,
            commands::import_status,
            commands::start_import,
            commands::stop_import,
            commands::imdb_cache_info,
            commands::retry_unmatched,
            commands::clear_imdb_cache,
            commands::wipe_all_data,
            commands::suggest_profiles,
            share::fetch_image,
            share::save_image
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
