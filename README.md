<p align="center">
  <img src="public/logo.svg" alt="Crowdpleaser" width="380" />
</p>

<p align="center">
  <strong>Local-first desktop app to compare Letterboxd profiles, explore film stats, and pick the movie everyone wants to watch.</strong>
</p>

<p align="center">
  Built with Tauri 2, Rust, SQLite, Vue 3, and TypeScript. No accounts or API keys required. Available in English, Portuguese (Brazil), and French, with dark and light themes.
</p>

<p align="center">
  <a href="https://github.com/Geros-Von-Valdo/crowdpleaser/releases/latest"><strong>Download Latest Release (Windows / macOS / Linux)</strong></a>
</p>

---

## Overview

Picking a movie with friends usually means bouncing between watchlists, guessing who has already seen what, and arguing over genres. **Crowdpleaser** imports public Letterboxd profiles (or official Letterboxd `.zip` / `.csv` exports) into a local SQLite database, enriches films offline with IMDb's public non-commercial datasets, and calculates compatibility metrics, group awards, and ranked recommendations.

<p align="center">
  <img src="docs/screenshots/group-match.png" alt="Crowdpleaser Match overview in dark mode" width="900" />
</p>

## Key Features

### Group Match and Compatibility
- **Match score (0-100%)**: Combines rating agreement (35%), genre similarity (30%), film overlap (20%), and shared director affinity (15%), automatically rebalancing weights when a component has insufficient data.
- **Pairs and Cliques**: Compare two people side by side (shared films, unique counts, dual genre bars) or analyze larger groups with best matches, biggest mismatches, subgroup cliques (duos, trios, quartets), rating agreements, and biggest disagreements.
- **Crew Trophies**: Automatic group badges covering core archetypes (Walking Encyclopedia, The Contrarian, Harsh Critic, Soft Heart, Underground Buff, Sleep Enemy, Time Traveler, Soulmates, Oil and Water) plus conditional awards that unlock when a member stands out (Voice of the Crowd, Box Office King, Short & Sweet, Perpetual Watchlist, Like Machine, Five-Star Rain, Card-Carrying Fan, Genre Devotee).

### Recommendations and Knockout Bracket
- **Ranked group picks**: Scores unseen and partially seen films using shared watchlists, group genre and director affinity, IMDb ratings, and configurable weights, release-year bounds, max runtime, and excluded genres.
- **Knockout mode**: Turn the current recommendation list into a 4-, 8-, or 16-film head-to-head bracket with keyboard shortcuts and undo support until a single movie night winner remains.
- **Where to watch and sharing**: Direct links to Letterboxd, IMDb, and locale-aware JustWatch search, plus a built-in canvas exporter for Square, Story, and Wide share cards saved straight to your Downloads folder.

<p align="center">
  <img src="docs/screenshots/recommendations.png" alt="Group film recommendations ranked by score" width="900" />
</p>

### Personal Film Statistics
- **Complete breakdown**: Watched counts, watchlist size, liked films, total watch time, rating distribution, top genres, top directors, top actors, decades, and runtime buckets, with count/percentage and natural/ranked toggles.
- **You vs. the audience**: Diverging genre chart comparing your personal Letterboxd ratings against IMDb averages, along with the films where you rated highest above and farthest below the crowd.
- **Dark and light themes**: High-contrast dark mode and a warm cinema-paper light theme with matching brand graphics and harmonized chart palettes.

<p align="center">
  <img src="docs/screenshots/stats-light.png" alt="Personal film statistics in light mode" width="900" />
</p>

### Movie Night Roulette
- **Three-step workflow**: Spin the wheel to choose who picks tonight (including optional guests without a Letterboxd account), generate recommendations weighted toward the winner's taste while excluding films they have already watched, and quickly check whether anyone in the group has seen a specific title.

<p align="center">
  <img src="docs/screenshots/roulette.png" alt="Movie night roulette wheel" width="900" />
</p>

### Respectful Sync and Offline Import
- **Incremental web sync**: Checks profile activity before re-downloading, fetches pages with paced delays, supports cancellation at any time, and stops automatically with a cooldown if rate-limited (`403` / `429`).
- **Official Letterboxd CSV / ZIP import**: Import your personal Letterboxd data export (`letterboxd-*.zip` or `watched.csv`, `ratings.csv`, `watchlist.csv`, `likes/films.csv`, `profile.csv`) from [letterboxd.com/settings/data](https://letterboxd.com/settings/data/) completely offline without making requests to Letterboxd — ideal if a corporate network, VPN, or Cloudflare returns `HTTP 403` during direct sync.
- **IMDb enrichment and ignore list**: Matches titles against IMDb's public TSV datasets (`title.basics`, `title.ratings`, `title.crew`, `title.principals`, `name.basics`) with local slim caching and on-demand poster fetching. Obscure shorts or entries without an IMDb record can be added to (and restored from) an Ignore List in Settings.

## Installation

Download the installer for your platform from the [Latest Release](https://github.com/Geros-Von-Valdo/crowdpleaser/releases/latest):

- **Windows**: `Crowdpleaser_*_x64-setup.exe` (recommended) or `.msi`
- **macOS**: `Crowdpleaser_*_aarch64.dmg` (Apple Silicon) or `Crowdpleaser_*_x64.dmg` (Intel)
- **Linux**: `.deb`, `.rpm`, or `.AppImage`

> **Note:** Release builds are currently unsigned. On Windows, SmartScreen may warn on first run; click **More info -> Run anyway**. On macOS, open via **Right-click -> Open** (or allow it in **System Settings -> Privacy & Security**) if Gatekeeper prompts.

## Building from Source

### Prerequisites
- [Node.js](https://nodejs.org/) 20 or newer
- [Rust](https://www.rust-lang.org/tools/install) (stable toolchain)
- Tauri 2 system prerequisites for your platform (see the [Tauri prerequisites guide](https://v2.tauri.app/start/prerequisites/))

### Commands

```bash
npm install
npm run tauri dev        # Run the desktop app in development mode
npm run tauri build      # Build native release installers
npm run build            # Type-check and build the frontend only
npm run check:i18n       # Verify translation key parity across pt-BR, en, and fr
```

Run Rust unit tests:

```bash
cargo test --manifest-path src-tauri/Cargo.toml --lib
```

Regenerate icons after editing `tools/gen_icons.py`:

```bash
python tools/gen_icons.py
npx tauri icon src-tauri/app-icon.svg
```

## Architecture

All user data stays on disk in a local SQLite database inside the OS application data directory. Nothing is sent to third-party servers owned by this project.

```text
src/                      Frontend (Vue 3 + TypeScript + Pinia + Tailwind 4)
  api.ts                  Single typed boundary for Tauri invoke() and listen()
  types.ts                TypeScript mirrors of Rust serialized structs and enums
  lib/                    Pure utilities (formatting, match math, CSV/ZIP parser, roulette, bracket, theme)
  composables/            Stateful composables (paging, genre filters, lazy posters)
  stores/                 Pinia stores (profiles, selection, IMDb import, posters, roulette, UI)
  components/ views/      UI components and route views
  share/render.ts         HTML5 Canvas generator for shareable match cards
  i18n/                   Full translations for en, pt-BR, and fr

src-tauri/src/            Backend (Rust + Tauri 2 + rusqlite)
  commands/               Tauri command handlers grouped by domain
  store/                  SQLite repositories (profiles, films, posters, settings)
  analysis/               Pure statistical, comparison, recommendation, and roulette engines
  scraper/                Paced Letterboxd HTTP client and HTML/RSS parsers
  imdb.rs, posters.rs     IMDb public dataset processing and on-demand poster lookup
  net.rs                  Shared HTTP clients, pacing, and cooldown handling
  db.rs, share.rs         Schema migrations and image proxy/export helpers
  error.rs                Stable AppError codes translated on the frontend
```

Design rules followed across the codebase:
- All frontend-to-Rust communication goes through `src/api.ts`.
- Heavy analytical queries run off the main thread on a read-only SQLite connection (`Db::read` + `spawn_blocking`).
- The backend never returns user-facing prose; errors use typed `AppError` codes rendered via i18n on the frontend.
- Every visible string is kept in strict key parity across `en`, `pt-BR`, and `fr` (enforced by `npm run check:i18n` and CI).

## Disclaimer

Crowdpleaser is an unofficial, independent project and is not affiliated with, endorsed by, or connected to Letterboxd or IMDb. Please use the sync features responsibly and in accordance with each site's terms of service.

## License

Licensed under the [MIT License](LICENSE). Bundled variable fonts (`Archivo` and `Plus Jakarta Sans`) are distributed under the SIL Open Font License 1.1 (see `src/assets/fonts/`).
