<p align="center">
  <img src="assets/media-presence.png" alt="UtaSync / Media Presence icon" width="128" height="128">
</p>

<h1 align="center">UtaSync (Media Presence)</h1>

<p align="center">
  A lightweight Windows desktop companion for synchronized Japanese &amp; global lyrics — with furigana above kanji, per-token romaji, translucent karaoke styling, and a local vocabulary study list.
</p>

<p align="center">
  <a href="https://github.com/puxxbu/UtaSync/actions/workflows/windows.yml">
    <img src="https://github.com/puxxbu/UtaSync/actions/workflows/windows.yml/badge.svg" alt="Windows CI and Release">
  </a>
  <a href="https://github.com/puxxbu/UtaSync/releases">
    <img src="https://img.shields.io/github/v/release/puxxbu/UtaSync?color=1ED760&label=Release" alt="Latest Release">
  </a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-181818?logo=windows" alt="Windows 10/11 x64">
  <img src="https://img.shields.io/badge/Built%20with-Rust%20%2B%20GPUI-3B1720" alt="Rust + GPUI">
</p>

---

## Preview

<p align="center">
  <img src="assets/preview-lyrics.png" alt="Synchronized Japanese lyrics with furigana, per-token romaji, and next-line preview" width="760">
</p>

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/preview-settings.png" alt="Settings popover with block themes, opacity, romaji style, auto hide, and cache controls" width="100%">
      <sub><b>Settings</b> — themes, window &amp; block opacity, Word/Syllable romaji, Auto hide, sync offset, and cache controls</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/preview-study.png" alt="Study list popover and Syllable romaji mode in Midnight theme" width="100%">
      <sub><b>Study list &amp; Syllable mode</b> — save kanji compounds with lyric context, shown with Midnight theme</sub>
    </td>
  </tr>
</table>

---

## Features

- **Automatic Windows Media Tracking (GSMTC)** — Follows the active media session automatically or lets you manually pick between Spotify Desktop, browser playback (YouTube in Chrome/Edge), and local media players.
- **Zero-Delay Japanese Furigana & Separated Romaji** — Entire lyric sheets are pre-annotated in the background using embedded Lindera (IPADIC) and WanaKana:
  - **Furigana** appears cleanly above kanji-containing tokens only.
  - **Per-token Romaji** stays aligned beneath every kanji, katakana, and hiragana unit — switchable between **Word** (`anta / wa / yopparau / to`) and **Syllable** (`a / n / ta / wa / yo·ppa·ra·u / to`) in Settings.
  - Works in both **synchronized karaoke mode** and **unsynced reading mode**.
- **Smooth Karaoke Transitions & Gap Previews** — Hardware-accelerated GPUI animations (`ease_out_quint`) glide active, previous, and upcoming lines into place, preview next-line romaji, and show **Up next** during long instrumental gaps.
- **Frameless Translucent Window & Auto Hide** — Custom embedded drag header with independent **Window opacity** (`0%–100%`) and **Block opacity** (`0%–100%`), 4 lyric block themes (**Wine**, **Dark**, **Midnight**, **Clear**), **Pin** (always-on-top), and **Auto hide** (hides chrome and OS window border after ~2s when the pointer leaves).
- **Local Vocabulary Study List** — Click **Save for study** on any active line to save Japanese words (preserving compounds like `名前` or `酔っ払う`) with reading and full track/lyric context into `%APPDATA%\MediaPresence\study.json`.
- **Free Multi-Provider Waterfall & Local Cache** — No paid API keys required. Found lyrics and pre-annotated tokens are cached locally (`lyrics_cache.json`, up to 250 tracks) for instant offline replay, with one-click **Reload** and **Clear cache** controls plus local `.lrc` file import.

---

## Lyrics Provider Waterfall

When **Online search** is enabled and a track is not found in local `.lrc` imports or `lyrics_cache.json`, UtaSync queries free public sources sequentially and stops as soon as valid duration-matched synced lyrics are found:

| Priority | Provider | Scope & Role |
|---|---|---|
| 1 | **LRCLIB** | Open-source (MIT) primary catalog with exact match + normalized search |
| 2 | **NetEase Cloud Music (163)** | Large Japanese (major & indie), anime, and global synced catalog with credit sanitization |
| 3 | **PetitLyrics (プチリリ)** | Japanese/Asian track fallback (synced WSY when available + plain Japanese fallback) |
| 4 | **Kugou Music** | Asian/Japanese and global synced `.lrc` fallback with duration tolerance |

Metadata is normalized via Unicode NFKC, common streaming suffixes (`(Remastered ...)`, `[Official Video]`, `(feat. ...)`, `- TV Size`) are stripped for fallback matching, and duration mismatches `> 5s` are rejected to avoid TV-size vs. full-version desync.

---

## Download & Installation

### Portable Windows x64 Release (Recommended)

1. Download `UtaSync-windows-x64.zip` (and optional `UtaSync-windows-x64.zip.sha256`) from the [GitHub Releases](https://github.com/puxxbu/UtaSync/releases) page.
2. Extract the archive and run **`MediaPresence.exe`**.

*(Note: If this repository is private, Releases are accessible only to authenticated collaborators.)*

### Build from Source

Prerequisites on Windows 10/11 x64:
- Rust stable MSVC toolchain (`stable-x86_64-pc-windows-msvc`)
- Visual Studio C++ Build Tools
- Windows 10/11 SDK with `fxc.exe` (required by GPUI for release shaders — see [GPUI's Windows setup guide](https://gpui.rs/docs/platforms/windows/))

```powershell
# Run development build
cargo run --locked

# Run unit tests
cargo test --locked

# Build optimized release executable (target\release\media-presence.exe)
cargo build --release --locked
```

---

## Getting Started & Shortcuts

1. Play a song in Spotify Desktop, YouTube (Chrome/Edge), or another Windows media player, then open **MediaPresence.exe**.
2. Click the source pill (top-right) if you want to lock onto a specific player instead of **Automatic**.
3. Open **Settings** to toggle **Furigana**, **Romaji**, **Word / Syllable**, **Auto hide**, **Lyrics style & opacity**, **Sync offset** (`±100ms`), **Import .lrc**, or **Clear cache**.
4. Click **Save for study** on the active lyric card to build your personal Japanese study list under **Study**.

| Shortcut | Action |
|---|---|
| `Tab` / `Shift+Tab` | Move keyboard focus across controls |
| `Enter` / `Space` | Activate focused button or toggle |
| `Esc` | Close any open popover (Source, Settings, Study) |

---

## Local Data Storage

All user data is stored locally under `%APPDATA%\MediaPresence`:

- `settings.json` — Display toggles, romaji style, theme & opacity, per-track sync offsets, and imported `.lrc` files
- `lyrics_cache.json` — Bounded local cache (max 250 songs) with pre-annotated Japanese tokens
- `study.json` — Saved Japanese words, readings, and song/lyric contexts

You can turn off **Online search** in Settings at any time to run purely offline with cached songs and local `.lrc` imports.

---

## Automated Windows Releases (GitHub Actions)

The workflow in [.github/workflows/windows.yml](.github/workflows/windows.yml) automatically runs `cargo test --locked` and builds the Windows x64 release binary on every push and pull request.

To publish a new Windows Release:

```powershell
git tag v0.1.0
git push origin v0.1.0
```

GitHub Actions builds `UtaSync-windows-x64.zip` (embedding the app icon in `MediaPresence.exe`), computes `UtaSync-windows-x64.zip.sha256`, and publishes both assets to the matching GitHub Release. You can also trigger a build or update an existing tag release manually via **Actions → Windows CI and Release → Run workflow**.

---

## Roadmap

- [x] Multi-provider free synced lyrics waterfall (`LRCLIB`, `NetEase`, `PetitLyrics`, `Kugou`)
- [x] Zero-delay pre-annotated Japanese furigana & Word/Syllable romaji (synced + reading mode)
- [x] Frameless translucent window, block style presets, Auto hide, and local cache controls
- [x] Local Japanese vocabulary Study list with track context
- [ ] Yomitan lookup integration & Anki deck export
- [ ] Optional translation line (EN / ID)

See [PLAN.md](PLAN.md) and [DESIGN.md](DESIGN.md) for architecture and design system notes.
