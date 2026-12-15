<p align="center">
  <img src="assets/media-presence.png" alt="Media Presence icon" width="120" height="120">
</p>

# Media Presence

Follow the song you’re listening to and save Japanese words you want to learn. Media Presence is a compact Windows desktop app that displays synchronized lyrics for players that publish a Windows media session. It puts furigana above kanji and romaji beneath the original text, so you can follow the reading as the song plays.

## What you can do

- **Follow playback.** Use the automatic media source or switch between detected sessions. Spotify Desktop and browser playback such as YouTube can appear when they publish a Windows media session. Available metadata and timing vary by player.
- **Read along.** Follow synchronized lyrics, import a local `.lrc` file, or read plain lyrics when timing is unavailable. During long gaps, the app can preview the upcoming line. Use **Sync offset** to adjust the timing for a track.
- **Read Japanese lyrics.** Toggle furigana and romaji independently and choose romaji by word or syllable. Readings are generated automatically and may differ from the singer’s pronunciation.
- **Save words from songs.** Choose **Save for study** on the active lyric line and select a word. A compound such as `午前` stays together, with its reading and the lyric and track context saved locally. Open **Study** to revisit it.
- **Keep the lyrics in view.** Use **Pin** to keep the window on top. Enable **Auto hide** in Settings to hide the controls after the pointer leaves the window for about two seconds.

## Build and run

For a portable Windows x64 build, download `UtaSync-windows-x64.zip` from the repository's Releases page, extract it, and run `MediaPresence.exe`. Releases in a private repository are available only to people with access to that repository.

Use Windows with Rust’s MSVC toolchain, Visual Studio C++ Build Tools, and a Windows SDK. For release builds, install a Windows SDK that includes `fxc.exe`. [GPUI’s Windows setup guide](https://gpui.rs/docs/platforms/windows/)

Run the development build from the checkout directory.

```powershell
cargo run --locked
```

For an optimized build, run `cargo build --release --locked` and open `target\release\media-presence.exe`. The debug executable is at `target\debug\media-presence.exe`.

## Getting started

1. Play a song, open Media Presence, and choose a media source if the automatic selection is following a different player.
2. If the lyrics are missing or match a different version of the song, open **Settings → Import .lrc**.
3. For Japanese lyrics, turn on **Furigana** or **Romaji** and try saving a word you hear to **Study**.

## Local data and lyric lookup

Settings, imported lyrics, the lyrics cache, and saved study entries are kept in `%APPDATA%\MediaPresence`. When **Online search** is enabled, the app sends track metadata such as title, artist, or duration to lyric providers to find a match. You can disable online lookup and use local `.lrc` files. The current provider chain uses LRCLIB, NetEase Cloud Music, Kugou, and PetitLyrics for relevant tracks, depending on availability.

## Development and roadmap

Run `cargo test --locked` to run the Rust test suite. If you report a playback or timing issue, include your Windows version, the media player or browser, and the steps to reproduce it.

GitHub Actions tests and builds the Windows app on pushes and pull requests. To publish a release, push a version tag such as `v0.1.0`; the workflow uploads a portable ZIP and its SHA-256 checksum to the corresponding GitHub release.

The study list is available locally. Yomitan lookup and Anki export are planned. See the [development plan](PLAN.md) and [design notes](DESIGN.md) for details.

The README structure takes inspiration from [Yomitan](https://github.com/yomidevs/yomitan), [JPOP Corpus Tool](https://github.com/Yisoragoto/jpop-corpus-tool), and [SubMiner](https://github.com/ksyasuda/SubMiner).
