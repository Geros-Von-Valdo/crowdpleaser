# Crowdpleaser — feature map

Reference for where each feature lives. Update the feature's section when it changes (don't append a new "round" section); add one line to the changelog at the end.

## Conventions

- **Stack:** Tauri 2 (Rust, SQLite via rusqlite) + Vue 3 + Pinia + vue-i18n + Tailwind 4. App name **Crowdpleaser** (`lib/brand.ts`, productName, crate `crowdpleaser`, User-Agent). Tauri `identifier` stays `com.w11.letterbox-analyzer` on purpose: changing it moves the data folder and loses the DB.
- **Routes** (`src/router/index.ts`): `/perfis` Profiles, `/analise` Stats, `/grupo` Match, `/roleta` Roulette. `/comparar` → `/grupo`, `/config` → `/perfis` (settings is a modal).
- **New Tauri command:** fn in `src-tauri/src/commands/<area>.rs` → register in `lib.rs` `invoke_handler` → wrapper in `src/api.ts` → types in `src/types.ts`.
- **Heavy reads** (`profile_stats`, `compare_profiles`, `analyze_group`) are `async` + `spawn_blocking` on the read-only connection (`db::open_reader`, WAL).
- **No sync command touches the DB:** a sync Tauri command runs on the window thread, so waiting for the DB lock (held by a download or the IMDb import) froze the UI. Every command that uses `Db` is `async` + `commands::blocking` (`list_profiles`, `remove_profile`, `get/set_setting`, `import_status`, `imdb_cache_info`, `retry_unmatched`, `posters_status`, `db_status`).
- **Errors:** backend returns `AppError` codes (`error.rs`), never UI text; front translates in `lib/errors.ts` with `errors.*` keys.
- **i18n:** every string in `src/i18n/pt-BR.ts`, `en.ts`, `fr.ts` (all three). Remove unused keys.
- **DB schema:** append a migration to the list in `db.rs` (index+1 = `PRAGMA user_version`). Current: **v8** (`idx_person_name` index + `film.ignored` column). `temp_store = MEMORY`; IMDb details/cast saved in batch transactions (`save_film_details_batch`, `save_cast_batch`).
- **Settings (key → text):** `store/settings.rs` `keys` (`main_profile_id`, `last_import_at`, `last_posters_at`, `suggestions:{owner}`, `full_sync:{user}`). Front localStorage keys in `lib/storage.ts` (`lb.pageSize`, `lb.statsUnits`, `lb.roulette`, `lb.sound`).
- **Events** (`commands::events`): `sync-progress`, `check-progress`, `imdb-progress`, `posters-progress`, `poster-ready`, `suggest-progress`.
- **Shared state:** `Db` (`lock()`/`with()`), `Jobs` (single-instance background jobs), `Letterboxd(Client, ProfileTurn)` — one shared, rate-limited Letterboxd client.
- **i18n check:** `npm run check:i18n` (`tools/check_i18n.mjs`, no deps) fails on keys missing/extra between the three locales or different `{placeholders}`. Run it after touching locales.
- **CSP** (`tauri.conf.json` `app.security`): `csp` allows images only from self/data/blob and `*.media-amazon.com`, `*.media-imdb.com`, `*.imdb.com`, `*.ltrbxd.com`; `connect-src` only the IPC. `devCsp` adds `localhost:1420` (http + ws) for the Vite dev server. A new image host or `fetch` needs an entry there.
- **Tests:** Rust unit tests inline; scraper fixtures in `tests/fixtures/*.html` (account `Test_User`). letterboxd.com / imdb.com are unreachable from test envs → parsers tested on synthetic HTML.

## Architecture map

| Layer | Files |
|---|---|
| Commands | `commands/{profiles,suggestions,imdb_import,posters,analysis,settings,data,share}.rs`, `commands/mod.rs` (state, events) |
| Storage | `db.rs` (migrations, open/open_reader), `store/{profiles,films,posters,settings}.rs`, `store/mod.rs` (`NO_MATCH`, wipe, tests) |
| Scraper | `scraper/http.rs`, `scraper/parse.rs` (HTML/RSS parsers), `scraper/sync.rs` (`scrape_profile`, `latest_activity`, `fetch_people`) |
| IMDb | `imdb.rs` (download, `compact`, `match_films`, `match_cast`, `Phase`) |
| Analysis | `analysis/load.rs` (`Dataset`, `FilmBrief`), `stats.rs`, `group.rs` (match), `recommend.rs`, `affinity.rs`, `roulette.rs` |
| Other | `net.rs` (HTTP clients, pacing), `posters.rs`, `share.rs` (image allowlist/save), `error.rs` |
| Front shell | `App.vue` (sidebar, modals, activity), `stores/{app,profiles,imdb,posters,selection,ui}.ts` |
| Front views | `views/ProfilesView.vue`, `views/AnalysisView.vue`, `views/GroupView.vue`, `views/RouletteView.vue` |

## Features

### 1. Profiles: add, sync, remove, main profile, CSV/ZIP import
- **Back:** `commands/profiles.rs` (`add_profile`, `import_profile_csv`, `sync_profile`, `list_profiles`, `remove_profile`); `store/profiles.rs` (`save_profile`, `save_csv_profile` matching existing films by slug or normalized title+year); `scraper/sync.rs::scrape_profile`; `parse.rs` (`parse_username`, `parse_profile`, `parse_film_list`).
- **Front:** `ProfilesView.vue`, `ProfileCard.vue`, `AddProfileModal.vue` (online tab with contextual fallback to ZIP/CSV on `blocked`/`coolingDown` + Letterboxd official `.zip`/`.csv` tab via `lib/letterboxdCsv.ts` using native `DecompressionStream` and direct export link), `stores/profiles.ts` (`error` + `errorCode`), `lib/profile.ts`. Main profile card at top of sidebar (`App.vue`) and bigger card in Profiles. Pickers separate main profile from the rest.
- **i18n:** `profiles.*`, `sync.*`.

### 2. Incremental sync & "Sync all"
- One backend flow (`scraper/sync.rs::scrape_profile(client, user, known, check_first)`): reads profile page, diary RSS and watchlist page 1 (`/watchlist/by/added/`, fallback `/watchlist/`) once. With `check_first` and nothing changed (films count, watchlist total, activity vs last download) → `Outcome::UpToDate`: only the check is recorded, `last_synced_at` stays (front sees "up to date"). Same films count + activity → watched list reused (0 pages); else `/films/by/added/` incremental. Watchlist incremental from the page already read, base = last watchlist minus films now watched (`watchlist_base`).
- `Merge::closes(total)` = `hit_known()` (a known film was re-read, so every new one is read) and `len == total` (true only with no removals); otherwise reads to the end, so removals never leave ghosts. Tests in `sync.rs`.
- Full read every 30 days (`full_sync:{user}`, `store::needs_full_sync`) or `full` (Shift+click / "Download anyway"): `known = None`, everything read.
- **Back:** `commands/profiles.rs::sync_profile(id, full, check_first)`, `store/profiles.rs` (`watched_items`, `watchlist_items`, `needs_full_sync`, `record_profile_check`), `scraper/sync.rs`.
- **Front:** `stores/profiles.ts` (`resync(p, force, checkFirst)`: one call; `syncChanged` passes `checkFirst=false`; `syncAll`), button in `ProfilesView.vue`.
- **Check before download:** done inside `sync_profile` (`check_first`); if nothing changed nothing is downloaded and the username goes to `upToDate` (card shows "Already up to date" + "Download anyway"). `force` (Shift+click or that link) skips the check and rereads everything. Sync all = check each, download only the changed.
- **Pacing / anti-spam:** Letterboxd client `scraper/http.rs`: 3–5 s between requests (`LIST_DELAY`), `PROFILE_REST` 6 s after every profile (done, cancelled or failed; `Throttle::rest`). After a 403/429/challenge the client cools down (`cooldown_secs`: 2 min, doubling up to 30 min) and every request fails at once with `AppError::CoolingDown { seconds }` (not recorded on the profile, IMDb lookup stops on it). Front: cancel sends once (`cancelling`), then 4 s `resting` with Sync buttons disabled (`sync.wait`). Cancel buttons look the same in the header and on the cards (secondary + x).

### 3. Download queue (one profile at a time)
- **Back:** `commands/mod.rs` `ProfileTurn` (fair tokio mutex, `Letterboxd.1`).
- **Front:** `stores/profiles.ts` (`enqueue`, `dequeue`, `runNow`, `syncSteps`, `progressPct`); queue state shown in `SuggestionsModal.vue` (queued/position/remove, downloading %, error + retry, added) and `DataModal.vue`. A profile already in the list that is queued (Sync all, Update the out-of-sync) shows a "Queued to download · Nº" badge in `ProfileStatus.vue` (`status.queuedDownload`); `ProfilesView.vue` lists separate queue cards only for new usernames (`queuedNew`), so names are never repeated at the end of the list.
- **Cancel:** `commands/mod.rs::SyncCancel` (managed state) + command `cancel_sync(username?)`; `download()` races `scrape_profile` against `SyncCancel.notify` (`tokio::select!`, tokio `macros` feature) and returns `AppError::Cancelled` (not recorded on the profile; saving is never interrupted). Front: `stores/profiles.ts` `cancelSync(username)` (dequeue or interrupt) and `cancelAll()`; buttons on `ProfileCard` (progress), `DataModal` rows, the Profiles header ("Sync all" turns into "Cancel" while busy) and the suggestions banner. **i18n:** `sync.cancel*`. IMDb import and posters already had Cancel/Pause.
- `runNow` reloads the list without `await`, so the next queued profile starts as soon as a download ends. Suggestions show the active download in the banner (name, step, %, bar) and on its card ("Downloading · N%").

### 4. Profile status: Em dia / Discrepante (count-based check)
- "Check" reads profile page, watchlist page 1 and diary RSS (`/{user}/rss/`); all equal to last download = **Em dia**, else **Discrepante** (tooltip says what). Shows "Baixado em dd/mm/aaaa". Rating edits without a new diary entry are undetectable.
- Auto-check on app open for profiles not checked in >1 h (`stores/profiles.ts::autoCheck` from `init`).
- **Check queue:** every check (button, Check all, auto) goes through one queue in `stores/profiles.ts` (`enqueueChecks`/`drainChecks`): one profile at a time, no duplicates, profiles downloading or queued for download are skipped; the shared client still paces each request. `check_profile` emits `check-progress` (step 1 profile, 2 watchlist, 3 diary). `checkRun` holds the round (total/done/ok/changed/failed) and `checkPct` the % (done + current step/3).
- **Display:** `CheckPanel.vue` (Profiles view and `DataModal.vue`): bar with %, current profile and step, how many wait, Stop; at the end a summary (up to date / out of sync / errors) and "Update the out-of-sync" (`syncChanged`). An automatic round with nothing to report hides itself after 6 s. `ProfileStatus.vue` shows "queued"/"checking: step n/3", the diffs inline ("+3 films · new diary entry") and "checked X ago".
- **Back:** `commands/profiles.rs::check_profile`, `store/profiles.rs` (`record_profile_check`, `record_profile_error`), `parse.rs::parse_rss_latest`, `sync.rs::latest_activity`; migrations v5 (last error/attempt, remote film count) and v7 (`remote_watchlist_count`, `synced_activity`, `remote_activity`).
- **Front:** `lib/profileHealth.ts`, `ProfileStatus.vue`, `CheckPanel.vue`, `stores/profiles.ts` (`check`, `checkAll`, `stopChecks`, `syncChanged`), Check buttons in `ProfilesView.vue` and `DataModal.vue`. **i18n:** `status.*`, `check.*`.

### 5. Profile suggestions (friends/following)
- **Back:** `commands/suggestions.rs::suggest_profiles`, `sync.rs::fetch_people`, `parse.rs::parse_people_list`; cached in `suggestions:{owner}`; event `suggest-progress`.
- **Front:** `SuggestionsModal.vue`, mounted once in `App.vue` and opened through `stores/ui.ts::suggestOpen` (closing and reopening keeps the list and the queue). No search box. Progress per card computed once per event (`progress` map). Queued profiles also appear as cards in `ProfilesView.vue` (position, remove, open suggestions), the Suggestions button shows the queue size, and the sidebar activity lists "N in queue". **i18n:** `suggest.*`.

### 6. IMDb import
- Phases (`imdb::Phase`): Download → Compact → Basics → Ratings → Crew → Names → Lookup → Saving → Cast.
- Download only if a file is missing, or unmatched films remain and files are >7 days old (`ensure_files`, `is_stale`). Each import only processes films without data.
- A download that finishes while an import runs sets `RERUN` (`imdb_import::launch`): another round runs right after, so new films are never left pending. The Lookup phase calls `ProfileTurn::wait_idle` before each request, so profile downloads go first.
- **Compact:** rewrites the 5 TSVs keeping only what the app reads (non-episode/non-game titles, their ratings/directors, top 8 actors, referenced names). First line `#crowdpleaser-slim v1` (`is_slim`); old files compacted once; original file date kept. 1.4 GB → ~200 MB. Measuring tools (`measure_slim.py`, `slimtool`) live only in the project files, not in the repo.
- **Lookup:** films not matched by title (different title, or tvSeries) → open `/film/<slug>/` on Letterboxd, read IMDb link (`parse_film_imdb_id`), match directly by `tconst` (any type).
- **Cast:** `title.principals.tsv.gz`, first 8 actors per matched film incl. backfill; migration v6 (`film_actor`, `film.cast_fetched_at`); `ImportProgress.castPending` keeps Import enabled.
- **Back:** `imdb.rs`, `commands/imdb_import.rs` (`import_status`, `start_import`, `stop_import`, `imdb_cache_info`, `retry_unmatched`, `clear_imdb_cache`), `store/films.rs` (`pending_import`, `save_film_details`, `pending_cast`, `save_cast`, `reset_unmatched`, `mark_film_failed`).
- **Front:** `stores/imdb.ts` (phases, `start`, `stop`, `retryUnmatched`, `clearCache`), `DataModal.vue`, `StepList.vue`, `ProgressBar.vue`. **i18n:** `imdb.*`.

### 7. Films missing IMDb data & Ignore List
- **Back:** `commands/imdb_import.rs::missing_films(profileId?)`, `set_film_ignored(filmId, ignored)`, `store/films.rs` (`missing_films`, `set_film_ignored`; reason: pending / not found / error / ignored). Ignored films (`film.ignored = 1`) are excluded from IMDb/cast/poster queues, retry, Stats pending count, and recommendations.
- **Front:** `MissingFilmsModal.vue` (mounted in `App.vue`), opened via `stores/ui.ts::showMissing` from Stats ("See which") and `DataModal.vue`; separate "Ignored" filter pill + Ignore/Restore actions. **i18n:** `missing.*`.

### 8. Posters
- **Back:** `commands/posters.rs` (`posters_status`, `start_posters`, `stop_posters`, `fetch_posters`), `posters.rs`, `store/posters.rs`; events `posters-progress`, `poster-ready`.
- **Front:** `stores/posters.ts`, `composables/useLazyPosters.ts` (visible page only), `lib/posters.ts`. **i18n:** `posters.*`.

### 9. Downloads modal (activity center)
- `DataModal.vue`: profiles with status + queue, last IMDb import (`last_import_at`), last poster run (`last_posters_at`), Check all, missing films link. "Import" buttons in Stats and Match open this modal (`stores/ui.ts`). **i18n:** `data.*`, `activity.*`.

### 10. Stats screen (`/analise`)
- **Back:** `commands/analysis.rs::profile_stats` → `analysis/stats.rs::compute` (`Stats`: `totals`, `genres`, `directors`, `actors`, `decades`, `runtimes`, `ratings`, `taste`).
- **Front:** `views/AnalysisView.vue`; header with profile picker is **sticky**. Card pairs of similar height: genres|ratings, directors|actors, decades|duration; "You × audience" full width. Uses `StatCard`, `Panel`, `BarList`, `InfoTip`, `PersonPicker`. **i18n:** `analysis.*`, `units.*`, `taste.*`.
- **Nº / % and order:** one `UnitToggle` and one `SortToggle` in the sticky header (not per card), persisted together in `lb.statsUnits` as `{unit, sort}` (old per-chart values: genres wins). Nº/% applies to genres, ratings, decades, duration; directors/actors stay counts. Order "natural" (ratings 5★→0.5★, decades and durations in sequence) or "largest first" applies to ratings, decades, duration; genres/directors/actors are always by count. % base: genres = watched with IMDb data (`totals.detailed`), decades = watched with year, ratings = rated.
- **Switching profile** keeps the old charts on screen (dimmed, `aria-busy`) until the new ones arrive, so the page height and scroll position don't jump.
- **Top actors:** `stats.rs` (`top_people`), needs Cast phase data.
- **Chart colors:** one color per chart, all from the accent's green/teal family: tokens `--chart-1..6` in `style.css` (light and dark values, each >= 3:1 on the surface; Tailwind `bg-chart-N`). Genres 1 (lime), ratings 2 (dark green), directors 3 (ochre), actors 4 (teal), decades 5 (petrol), duration 6 (olive); `BarList` takes `color`. You × audience keeps accent/accent-2 (above/below). Text never uses chart colors.
- **Ratings card:** horizontal `BarList` like the other charts (dark green), plus a summary line (average, most given, films rated) via `analysis.ratingsSummary`.
- **Duration card:** `stats.rs::runtime_bucket` (<80, 80–99, 100–119, 120–149, 150+), with Nº/%.
- **You × audience:** `TasteChart.vue`, `stats.rs::taste` (your rating − IMDb rating on 0–5: overall mean, per genre with 3+ films, top 5 each side).

### 11. Match screen (`/grupo`)
- Participants come from sidebar checkboxes (`stores/selection.ts`). 2 people = pair view (only A / both / only B, side-by-side genre bars); 3+ = averages, who-watched-what, genre matrix, "Pairs" tab.
- **Best matches × biggest mismatches / Cliques tab:** `CliqueHighlights.vue` shows two lists side by side (highest / lowest match %, never the same group in both; with few groups half goes to each side) and, with `all`, the full list (max 100 rows) when it doesn't fit. `lib/cliques.ts::cliques(pairs, ids, k)`: every group of k people, match = mean of the pair matches inside it (same rule as the group match), plus its weakest pair; capped at `MAX_CLIQUES` combinations. Overview (3+ people) shows pairs, up to 3 each. Tab "Panelinhas" (`group.tabs.cliques`, 3+ people) has a size slider from 2 to the number of checked people (duos, trios, quartets…), up to 5 each. **i18n:** `match.topMatches`, `match.topDiscrepancies`, `match.allGroups`, `match.cliqueSize`, `match.sizes.*`, `match.tooMany`, `match.weakest`.
- **Rating disagreements × agreements:** `group.rs` returns `disagreements` (spread ≥ 1★) and `agreements` (everyone who rated within `MAX_AGREE_SPREAD` = 0.5★; more raters first, then smaller spread, higher mean), 15 each; shown side by side in `GroupOverview.vue` below the full-width genre card. **i18n:** `group.disagree*`, `group.agree*`, `group.noAgree`.
- **Match %:** `analysis/group.rs::match_parts/match_percent` — weighted ratings 35%, genres 30%, shared films 20%, directors 15%; missing components drop out and weights redistribute; few shared ratings pulled toward 50% (prior of 5 films). Group match = mean of pairs (`lib/match.ts::meanParts`).
- **Crew Trophies ("Troféus da Galera")** (2+ people, in the overview): `group.rs::awards` → `Comparison.awards` (`GroupAward { kind, profileIds, names, value, label? }`). Core awards (~2 rows): `cinephile`, `contrarian`, `harshCritic` / `generous` (gap ≥ 0.3★), `underground`, `marathoner`, `timeTraveler` (gap ≥ 2 yrs), `soulmates` / `oilAndWater` (3+ people). Conditional extras (fire only when thresholds are met): `crowdPleaser`, `mainstream`, `speedRunner`, `freshReleases`, `procrastinator`, `heartMachine`, `fiveStarFan`, `directorFan` (`label` = director), `genreLoyalist` (`label` = non-Drama genre ≥ 35%). Each metric needs `AWARD_MIN_FILMS` = 5 and 2+ eligible members. Tests `awards_need_enough_data_and_pick_extremes`, `conditional_extra_awards_fire_only_when_thresholds_met`. Front `GroupAwards.vue`; **i18n:** `awards.*`.
- **Knockout ("Mata-mata"):** button next to Settings in "What to watch" and in Roulette step 2; opens `BracketModal.vue` with the list on screen (needs 4+ films). Size 4/8/16 (default 8), entrants = top N seeded (`seedOrder`: 1 meets the last) or a draw weighted by score; one match at a time, keys 1/← and 2/→, Backspace/Z undoes; round labels; tick/clack/fanfare sounds. `lib/bracket.ts`: state is just entrants + picks, `replay()` recomputes rounds/current/champion. **i18n:** `bracket.*`.
- **Back:** `commands/analysis.rs::analyze_group` (loads once, returns comparison + recommendations; stale responses discarded), `compare_profiles`, `analysis/group.rs`, `recommend.rs`, `affinity.rs`, `load.rs`.
- **Front:** `views/GroupView.vue`, `GroupOverview.vue`, `CliqueHighlights.vue`, `lib/cliques.ts`, `MatchRing.vue`, `MatchBreakdown.vue`, `DualBars.vue`, `OverlapList.vue`, `Tabs.vue`, `AvatarStack.vue`. **i18n:** `match.*`, `group.*`.

### 12. Recommendations
- Backend returns 200 candidates; "All" shows top 20, each genre chip its top 20 renumbered. Filter All/Unseen + Settings button in the same tab. Paging 5/10 (`lb.pageSize`).
- **Back:** `analysis/recommend.rs::recommend_dataset` (`RecommendConfig`).
- **Front:** `GroupView.vue`, `FilmCard.vue` (reason tags with icons/avatars, full text in tooltip), `FilmLinks.vue` (Letterboxd, IMDb and JustWatch search by locale: br/busca, fr/recherche, us/search; `film.whereToWatch`), `GenreFilter.vue`, `RecommendSettingsModal.vue`, `Pager.vue`, `composables/{usePaging,useGenreBoard}.ts`, `lib/recommend.ts`. **i18n:** `film.*`, `reason.*`, `genres.*`, `pager.*`.

### 13. Share image export
- Canvas render (square / story / wide): profile photos (up to 4, rest "+N", names below), match ring, poster grid of 1/5/10 from the list on screen.
- **Back:** `commands/share.rs` (`fetch_image` — allowlisted IMDb/Amazon/`ltrbxd.com`, safe redirects, size cap; `save_image` → Downloads), `share.rs`.
- Flat look: plain background, solid lime `#c6dc2e` (no gradients); display numbers in Archivo, text in Plus Jakarta Sans (`renderShare` waits for `document.fonts` first). Every format has a signature at the bottom right (`signature()`: mini Joinha + 3 Estrelas icon + cinema-ticket `CROWD|PLEASER` lockup drawn on canvas); the poster grid ends `SIGN_H` + gap above it.
- **Front:** `ShareModal.vue`, `share/render.ts`. **i18n:** `share.*`.

### 14. Settings & data
- `SettingsModal.vue` (opened from sidebar): language (`LanguageSelect.vue`), theme (`lib/theme.ts`), ignored films list (with one-click restore via `set_film_ignored`), table names, DB size, wipe (`ConfirmDialog.vue`).
- **Back:** `commands/settings.rs` (`get_setting`, `set_setting`), `commands/data.rs` (`db_status`, `wipe_all_data`), `store/mod.rs::wipe_all`. **i18n:** `settings.*`.

### 15. Shell / shared UI
- `App.vue` + `TitleBar.vue` (custom window), `BrandMark.vue`, sidebar nav (`nav.*`, `sidebar.*`). Person search: `Combobox.vue` + `combo.ts` (keyboard, accent-insensitive) used by `PersonPicker.vue`. KPI grid `.kpi-grid` in `style.css`, `InfoTip` for explanations, `EmptyState`, `Modal`, `Icon`, `Avatar`.
- **Fonts:** Archivo at `font-stretch: 115%` (display, `--font-display` / `.font-display`: page titles, app name, step numbers, roulette winner, wheel initials, award titles; the user rejected Big Shoulders, Bricolage and Oswald for titles) + Plus Jakarta Sans (UI, `--font-sans`, the user likes it), both variable woff2 embedded in `src/assets/fonts` (OFL).
- **Long names:** Letterboxd display names can be huge. `lib/profile.ts::shortName(name, max=16)` (whole name if it fits, else first word with letters, else cut with …) in tight spots (wheel, sentences, clique/award lines, pair labels); chips use `truncate` + full name in `title`.
- **Cinema theme:** Sidebar right edge is a film strip (`.film-edge`). Tokens `--marquee`, `--tip-bg/--tip-fg/--tip-border` (dark tooltip in both themes), `--brand-*`, `--ticket-*`, and theme-aligned `--chart-1..6` (lime, green, gold, teal, blue, amber in both themes) in `style.css`. Nav icon of the roulette: `roulette` (wheel) in `Icon.vue`.
- **Tooltips:** `lib/tooltip.ts` (`installTooltips()` in `main.ts`) replaces the browser balloon for every element with `title`, with no component changes: on hover/focus the `title` is moved out, the styled `.app-tooltip` shows after 320 ms (multi-line with `\n`, arrow, no stripe), and the `title` comes back on leave.
- **Transitions:** route changes in `App.vue` roll vertically like film (old and new screen share one grid cell `[grid-area:1/1]`, `.reel-next`/`.reel-prev` by `NAV_ORDER`: going down the menu pulls the film up) while the sidebar's existing 35mm strip (`.film-edge`, `.film-roll-next`/`.film-roll-prev`) scrolls in sync — no extra overlay edges around the view. Roulette steps cross-slide horizontally (`.step-next`/`.step-prev`, same grid-cell trick, no height jump; scroll only after the transition if the top is off-screen). Buttons have a press effect, nav links a sliding marker. All motion off with reduced motion.
- **App icon & wordmark:** "Joinha + 3 Estrelas" (thumbs-up + three stars green / lime / yellow — no dots, zero Letterboxd trademark overlap). Source `src-tauri/app-icon.svg`, same as `public/favicon.svg`; `BrandMark.vue` and `BrandWordmark.vue` (cinema-ticket wordmark in `TitleBar.vue` and `App.vue`) switch palettes automatically via CSS variables (`--brand-*`, `--ticket-*`) between dark mode (`#141920` + `#c6dc2e`) and light mode (`#f7f6f2` + `#1e7a46` emerald). Standalone lockup in `public/logo.svg`; `tools/gen_icons.py` writes the SVGs. Regenerate the PNG/ICO set with `npx tauri icon src-tauri/app-icon.svg` (delete the android/ios folders it creates).

### 16. Roulette (`/roleta`)
- Three steps (stepper at the top, state kept in `stores/roulette.ts` when leaving the page):
  - Stepper: three big buttons, always clickable when a profile is on the wheel (step 2 without a winner = plain group suggestions); step 3 has no back buttons.
  1. **Wheel:** `RouletteWheel.vue` (SVG, one slice per person, only a photo (or initial) in each slice, no name (user request), `--chart-N` colors, fixed pointer at the top, 4.5 s CSS spin; 0 s with reduced motion). People = sidebar-checked profiles + extra people without Letterboxd (name only, italic, saved in `lb.roulette`). `lib/roulette.ts`: `pickPerson` (plain uniform draw; the "don't repeat" option was removed at the user's request), `wheelTarget` (angle that stops in the winner's slice). Draws use `crypto.getRandomValues`. Sounds (`lib/sound.ts`, Web Audio, no files): clapper clack on spin, a tick per slice crossing the pointer (follows the same `SPIN_EASE` curve via `bezierAt`), fanfare on the result; mute button in the header (`lb.sound`). The winner card has a marquee-bulb frame (`.marquee`).
  2. **Suggestions:** same recommender as Match (`recommend.rs`) with `RecommendConfig.focus` = winner's profile and `focusShare` (Light 0.4 / Strong 0.6 / Almost only theirs 0.9 of the total member weight): weighted mean in genre/director affinity and watchlist score; films the focus already saw are dropped. Uses the saved Match settings (`recommender_config`). Extra person won → plain group suggestions + nudge to step 3. All/Unseen, genre chips (`useGenreBoard`), pager, `FilmCard`, "Draw one of these" (weight = score²).
  3. **Look up:** title search (accent/case-insensitive, trailing year filters, e.g. "dune 2021") over films any downloaded profile has; per member: seen (+rating, like) / wants to see / not seen.
- **Back:** `recommend.rs` (`focus`, `focus_share`, test `focus_favors_that_member_and_drops_what_they_saw`), `analysis/roulette.rs::lookup` (+tests); commands `roulette_suggestions(ids, config)`, `lookup_film(query, ids)` in `commands/analysis.rs`.
- **Front:** `views/RouletteView.vue`, `components/RouletteWheel.vue`, `lib/roulette.ts`, `stores/roulette.ts` (`lb.roulette`: extras, focus level, unseen filter), nav item in `App.vue` (icon `roulette`). `useLazyPosters` is generic (any `{id, posterUrl, hasDetails}`). **i18n:** `roulette.*`, `nav.roulette`.

## Changelog
- Match metric, searchable picker, image export, pagination.
- Comparison merged into Match; code split into `commands/`, `store/`, `net.rs`; enums for states; `AppError` codes; analyses off main thread.
- Renamed to Crowdpleaser; Match tabs; compact film cards; profile status badges (v5); shared Letterboxd client.
- Nº/% toggles, actors card (v6), You × audience, missing-films modal, settings as modal.
- IMDb lookup via Letterboxd link, sticky Stats header, duration card, profile download queue, count-based status (v7).
- 2026-12-05: slim IMDb files, incremental profile sync, auto-check on open, Sync all.
- 2026-12-05: profile check queue with % and steps (`check-progress`, `CheckPanel`), inline diffs; one color per Stats chart (`--chart-1..6`).
- 2026-12-05: DB commands async (no UI freeze), suggestions modal app-wide without search, queued profiles visible, ratings card fills its height.
- 2026-12-05: shared Nº/% and order controls in the Stats header, ratings as horizontal bars, no scroll jump on profile switch, clearer active download in suggestions, IMDb import reruns for profiles downloaded mid-import.
- 2026-12-09: Roulette screen (who picks, weighted film draw, "has anyone seen it?"), Match best matches × biggest mismatches, queued existing profiles no longer repeated at the end of the profile list.
- 2026-12-10: Roulette redone as 3 steps: big wheel with extra people without Letterboxd, suggestions focused on the winner (`RecommendConfig.focus`), look-up.
- 2026-12-10: Match "Panelinhas" tab with group-size slider (pairs, trios…), rating agreements card; roulette draw without rotation.
- 2026-12-10: cinema theme (display font, clapper headers, film-strip sidebar), app tooltips, page/step transitions, roulette sounds with mute, new app icon.
- 2026-12-10: cancel profile downloads (`cancel_sync`), film-reel screen transitions, roulette step slides, roulette nav icon, dark tooltip, clapper above titles removed.
- 2026-12-10: friend's suggestions (SUGESTOES_CLAUDE.md): Joinha+Trio icon, Bricolage/Plus Jakarta fonts, JustWatch button, flat share card with signature, group awards, knockout bracket, `check:i18n`, explicit CSP.
- 2026-12-10: titles in Archivo, avatars on the roulette wheel, `shortName` for long names, tooltip stripe removed, Match "Sobreposição" renamed "Filmes em comum (%)" (it is the Jaccard share of films).
- 2026-12-10: check-before-download with "Download anyway", Letterboxd cooldown after blocks + slower pacing + rest after each profile, click-spam guard on cancel/sync, consistent cancel buttons.
- 2026-12-10: smart sync (friend's SYNC_INTELIGENTE_CLAUDE.md): check + download in one backend call, incremental watchlist, `Merge` early-stop fix (`hit_known`), initial always behind wheel photos.
- 2026-12-10: Joinha + 3 Estrelas brand identity & cinema-ticket wordmark (dark + light variations, README banner, canvas share signature), warm cinema-paper light theme & aligned chart palette, SQLite v8 (`idx_person_name`, `film.ignored`, `temp_store = MEMORY`, batch writes), offline Letterboxd CSV/ZIP import, film ignore list (MissingFilmsModal + SettingsModal), expanded "Troféus da Galera" awards (core + conditional extras).
- 2026-12-18: HTTP 403/cooldown network-block guidance and one-click fallback to official Letterboxd ZIP/CSV import in `AddProfileModal` (with direct `letterboxd.com/settings/data/` link), tag-vs-version guard and macOS/403 notes in `release.yml`, v0.1.2.
