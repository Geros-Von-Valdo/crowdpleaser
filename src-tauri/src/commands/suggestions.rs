//! Sugestão de perfis para adicionar: quem o perfil principal segue, com "mútuo" primeiro.

use super::{events, Db, Letterboxd};
use crate::error::{AppError, AppResult};
use crate::scraper::sync::{fetch_people, PeopleKind};
use crate::store::{self, keys};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use tauri::{AppHandle, Emitter, State};

/// Limite de páginas por lista (50 pessoas cada).
const MAX_PEOPLE_PAGES: u32 = 20;

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Suggested {
    username: String,
    display_name: Option<String>,
    avatar_url: Option<String>,
    /// você segue e a pessoa segue você de volta
    mutual: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct SuggestedList {
    owner: String,
    items: Vec<Suggested>,
}

#[derive(Serialize, Clone)]
struct SuggestProgress {
    kind: PeopleKind,
    page: u32,
    count: usize,
}

/// Usa o resultado guardado, a menos que `refresh`.
#[tauri::command]
pub async fn suggest_profiles(
    app: AppHandle,
    db: State<'_, Db>,
    lb: State<'_, Letterboxd>,
    refresh: bool,
) -> AppResult<SuggestedList> {
    let main_id: i64 = db
        .with(|c| store::get_setting(c, keys::MAIN_PROFILE_ID))?
        .and_then(|v| v.parse().ok())
        .ok_or(AppError::NoMainProfile)?;
    let (owner, cached) = db.with(|c| {
        let owner = store::username_of(c, main_id)?;
        let cached = store::get_setting(c, &keys::suggestions(&owner))?;
        Ok((owner, cached))
    })?;
    if let Some(list) = cached.filter(|_| !refresh).and_then(|j| serde_json::from_str::<SuggestedList>(&j).ok()) {
        return Ok(list);
    }
    let key = keys::suggestions(&owner);

    let client = &lb.0;
    let progress = |kind: PeopleKind| {
        let app = app.clone();
        move |page: u32, count: usize| {
            let _ = app.emit(events::SUGGEST_PROGRESS, SuggestProgress { kind, page, count });
        }
    };
    let following =
        fetch_people(client, &owner, PeopleKind::Following, MAX_PEOPLE_PAGES, &progress(PeopleKind::Following)).await?;
    // Seguidores só servem para marcar "mútuo": se falhar, segue sem isso.
    let followers: HashSet<String> =
        fetch_people(client, &owner, PeopleKind::Followers, MAX_PEOPLE_PAGES, &progress(PeopleKind::Followers))
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|p| p.username)
            .collect();

    let mut items: Vec<Suggested> = following
        .into_iter()
        .map(|p| Suggested {
            mutual: followers.contains(&p.username),
            username: p.username,
            display_name: p.display_name,
            avatar_url: p.avatar_url,
        })
        .collect();
    items.sort_by_key(|s| !s.mutual); // sort estável: mantém a ordem original dentro de cada grupo

    let list = SuggestedList { owner, items };
    if let Ok(json) = serde_json::to_string(&list) {
        let _ = db.with(|c| store::set_setting(c, &key, &json));
    }
    Ok(list)
}
