//! Análises: estatísticas de um perfil, comparação e recomendações do grupo.
//! Rodam fora da thread principal e na conexão só de leitura.

use super::blocking;
use crate::analysis::{
    group::{self, Comparison},
    load::load,
    recommend::{self, RecommendConfig, Recommendation},
    roulette::{self, FilmLookup},
    stats::{self, Stats},
};
use crate::error::AppResult;
use serde::Serialize;
use tauri::AppHandle;

#[tauri::command]
pub async fn profile_stats(app: AppHandle, id: i64) -> AppResult<Stats> {
    blocking(&app, move |db| db.read(|c| stats::compute(c, id))).await
}

/// Só a comparação (ex.: match de cada perfil com o principal, na tela de Perfis).
#[tauri::command]
pub async fn compare_profiles(app: AppHandle, ids: Vec<i64>) -> AppResult<Comparison> {
    blocking(&app, move |db| db.read(|c| group::compare(c, &ids))).await
}

#[derive(Serialize)]
pub struct GroupAnalysis {
    comparison: Comparison,
    recommendation: Recommendation,
}

/// Comparação + recomendações do grupo com uma única leitura do banco (tela de Grupo).
#[tauri::command]
pub async fn analyze_group(app: AppHandle, ids: Vec<i64>, config: RecommendConfig) -> AppResult<GroupAnalysis> {
    blocking(&app, move |db| {
        let ds = db.read(|c| load(c, &ids))?;
        Ok(GroupAnalysis {
            comparison: group::compare_dataset(&ds),
            recommendation: recommend::recommend_dataset(&ds, &config),
        })
    })
    .await
}

/// Roleta: sugestões do grupo priorizando quem saiu (`config.focus`).
#[tauri::command]
pub async fn roulette_suggestions(app: AppHandle, ids: Vec<i64>, config: RecommendConfig) -> AppResult<Recommendation> {
    blocking(&app, move |db| {
        let ds = db.read(|c| load(c, &ids))?;
        Ok(recommend::recommend_dataset(&ds, &config))
    })
    .await
}

/// Consulta rápida: busca um filme pelo título e diz, para cada id, se viu ou quer ver.
#[tauri::command]
pub async fn lookup_film(app: AppHandle, query: String, ids: Vec<i64>) -> AppResult<Vec<FilmLookup>> {
    blocking(&app, move |db| db.read(|c| roulette::lookup(c, &query, &ids, 12))).await
}
