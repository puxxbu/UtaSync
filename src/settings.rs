use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub enum RomajiMode {
    #[default]
    Word,
    Mora,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub enum LyricCardStyle {
    #[default]
    Wine,
    Dark,
    Midnight,
    Clear,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    pub show_romaji: bool,
    pub show_hiragana: bool,
    pub romaji_mode: RomajiMode,
    pub lyric_style: LyricCardStyle,
    pub karaoke_animation: bool,
    pub auto_hide: bool,
    pub always_on_top: bool,
    pub online_enabled: bool,
    pub font_size: f32,
    pub bg_opacity: f32,
    pub card_opacity: f32,
    pub offsets: HashMap<String, i64>,
    pub imports: HashMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            show_romaji: true,
            show_hiragana: true,
            romaji_mode: RomajiMode::Word,
            lyric_style: LyricCardStyle::Wine,
            karaoke_animation: true,
            auto_hide: false,
            always_on_top: false,
            online_enabled: true,
            font_size: 28.0,
            bg_opacity: 0.88,
            card_opacity: 0.92,
            offsets: HashMap::new(),
            imports: HashMap::new(),
        }
    }
}

impl Settings {
    /// Produces a stable key without collisions caused by delimiter characters.
    pub fn track(title: &str, artist: &str, album: &str) -> String {
        serde_json::to_string(&[
            title.trim().to_lowercase(),
            artist.trim().to_lowercase(),
            album.trim().to_lowercase(),
        ])
        .expect("strings are serializable")
    }

    pub fn app_dir() -> io::Result<PathBuf> {
        let appdata = std::env::var_os("APPDATA")
            .filter(|value| !value.is_empty())
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "APPDATA is unavailable"))?;
        Ok(PathBuf::from(appdata).join("MediaPresence"))
    }

    fn path() -> io::Result<PathBuf> {
        Ok(Self::app_dir()?.join("settings.json"))
    }

    pub fn load() -> io::Result<Self> {
        Self::load_from(&Self::path()?)
    }

    fn load_from(path: &Path) -> io::Result<Self> {
        match fs::read(path) {
            Ok(data) => serde_json::from_slice(&data).map_err(io::Error::other),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    pub fn save(&self) -> io::Result<()> {
        self.save_to(&Self::path()?)
    }

    fn save_to(&self, path: &Path) -> io::Result<()> {
        let data = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        write_atomic(path, &data)
    }
}

pub(crate) fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| io::Error::other("target path has no parent"))?;
    fs::create_dir_all(directory)?;
    let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let stem = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file");
    let temporary = directory.join(format!(".{stem}-{}-{unique}.tmp", std::process::id()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_replace_existing_file() {
        let path = std::env::temp_dir()
            .join(format!(
                "media-presence-settings-test-{}",
                std::process::id()
            ))
            .join("settings.json");
        let mut settings = Settings::default();
        settings.lyric_style = LyricCardStyle::Midnight;
        settings.card_opacity = 0.6;
        settings.karaoke_animation = false;
        let track = Settings::track("夜空", "Artist", "Album");
        settings.offsets.insert(track.clone(), 500);
        settings.imports.insert(track.clone(), "[00:01]夜空".into());
        settings.save_to(&path).unwrap();
        settings.offsets.insert(track.clone(), -100);
        settings.save_to(&path).unwrap();
        let loaded = Settings::load_from(&path).unwrap();
        assert_eq!(loaded.lyric_style, LyricCardStyle::Midnight);
        assert_eq!(loaded.card_opacity, 0.6);
        assert!(!loaded.karaoke_animation);
        assert_eq!(loaded.offsets.get(&track), Some(&-100));
        assert_eq!(
            loaded.imports.get(&track).map(String::as_str),
            Some("[00:01]夜空")
        );
        let _ = fs::remove_file(&path);
        let _ = fs::remove_dir(path.parent().unwrap());
    }
}
