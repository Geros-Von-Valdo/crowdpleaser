mod analysis;
mod commands;
mod db;
mod error;
mod imdb;
mod net;
mod posters;
mod scraper;
mod share;
mod store;

use commands::{Db, Jobs, Letterboxd, SyncCancel};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let path = dir.join("letterbox.db");
            let writer = db::open(&path)?;
            let reader = db::open_reader(&path)?; // depois de `open`: o arquivo e o schema já existem
            app.manage(Jobs::default());
            app.manage(Letterboxd::new()?);
            app.manage(SyncCancel::default());
            app.manage(Db::new(writer, reader, path));
            // Ícone da janela/barra de tarefas definido em tempo de execução: não depende do ícone
            // embutido no .exe (que o Windows guarda em cache e só muda ao recompilar).
            if let Some(win) = app.get_webview_window("main") {
                let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/icon.png"))?;
                let _ = win.set_icon(icon);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // perfis
            commands::profiles::add_profile,
            commands::profiles::import_profile_csv,
            commands::profiles::sync_profile,
            commands::profiles::cancel_sync,
            commands::profiles::list_profiles,
            commands::profiles::remove_profile,
            commands::profiles::check_profile,
            commands::suggestions::suggest_profiles,
            // detalhes dos filmes: IMDb (etapa 1) e pôsteres (etapa 2)
            commands::imdb_import::import_status,
            commands::imdb_import::start_import,
            commands::imdb_import::stop_import,
            commands::imdb_import::imdb_cache_info,
            commands::imdb_import::retry_unmatched,
            commands::imdb_import::clear_imdb_cache,
            commands::imdb_import::missing_films,
            commands::imdb_import::set_film_ignored,
            commands::posters::posters_status,
            commands::posters::start_posters,
            commands::posters::stop_posters,
            commands::posters::fetch_posters,
            // análises
            commands::analysis::profile_stats,
            commands::analysis::compare_profiles,
            commands::analysis::analyze_group,
            commands::analysis::roulette_suggestions,
            commands::analysis::lookup_film,
            // configurações e dados
            commands::settings::get_setting,
            commands::settings::set_setting,
            commands::data::db_status,
            commands::data::wipe_all_data,
            // exportação de imagem
            commands::share::fetch_image,
            commands::share::save_image,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
