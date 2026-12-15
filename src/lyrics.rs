use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_CACHE_ENTRIES: usize = 250;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LyricLine {
    pub text: String,
    pub time_ms: Option<i64>,
    #[serde(default)]
    pub tokens: Vec<crate::japanese::JapaneseToken>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LyricDocument {
    pub lines: Vec<LyricLine>,
    pub synced: bool,
    pub instrumental: bool,
    pub source: String,
}

impl LyricDocument {
    /// Pre-annotates every non-empty lyric line upfront so playback renders with zero delay.
    pub fn ensure_annotated(&mut self) -> bool {
        let mut changed = false;
        for line in &mut self.lines {
            if line.tokens.is_empty() && !line.text.trim().is_empty() {
                line.tokens = crate::japanese::annotate(&line.text);
                changed = true;
            }
        }
        changed
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CachedLyric {
    pub document: LyricDocument,
    pub updated_at: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LyricsCache {
    entries: HashMap<String, CachedLyric>,
}

impl LyricsCache {
    fn path() -> io::Result<std::path::PathBuf> {
        Ok(crate::settings::Settings::app_dir()?.join("lyrics_cache.json"))
    }

    pub fn load() -> Self {
        Self::path()
            .ok()
            .and_then(|path| Self::load_from(&path).ok())
            .unwrap_or_default()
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
        let data = serde_json::to_vec(self).map_err(io::Error::other)?;
        crate::settings::write_atomic(path, &data)
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut LyricDocument> {
        self.entries.get_mut(key).map(|entry| &mut entry.document)
    }

    pub fn insert(&mut self, key: String, document: LyricDocument) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.entries.insert(
            key,
            CachedLyric {
                document,
                updated_at: now,
            },
        );
        self.evict_if_needed(MAX_CACHE_ENTRIES);
    }

    pub fn remove(&mut self, key: &str) -> bool {
        self.entries.remove(key).is_some()
    }

    fn evict_if_needed(&mut self, limit: usize) {
        while self.entries.len() > limit {
            let Some(oldest_key) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.updated_at)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            self.entries.remove(&oldest_key);
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    track_name: String,
    artist_name: String,
    duration: Option<f64>,
    instrumental: bool,
    synced_lyrics: Option<String>,
    plain_lyrics: Option<String>,
}

fn timestamp(value: &str) -> Option<i64> {
    let (minutes, seconds) = value.split_once(':')?;
    let minutes: i64 = minutes.parse().ok()?;
    let seconds: f64 = seconds.parse().ok()?;
    if minutes < 0 || !(0.0..60.0).contains(&seconds) {
        return None;
    }
    Some(minutes.checked_mul(60_000)? + (seconds * 1000.0).round() as i64)
}

pub fn parse_lrc(input: &str) -> LyricDocument {
    let mut lines = Vec::new();
    let mut offset = 0_i64;
    let input = input.trim_start_matches('\u{feff}');
    for raw in input.lines() {
        let mut rest = raw.trim_end_matches('\r');
        let mut times = Vec::new();
        while let Some(tag) = rest.strip_prefix('[') {
            let Some((value, tail)) = tag.split_once(']') else {
                break;
            };
            if let Some(time) = timestamp(value) {
                times.push(time);
            } else if let Some(value) = value.strip_prefix("offset:") {
                offset = value.trim().parse().unwrap_or(0);
            }
            rest = tail;
        }
        for time in times {
            lines.push(LyricLine {
                text: rest.trim().to_owned(),
                time_ms: Some(time),
                tokens: Vec::new(),
            });
        }
    }
    if lines.is_empty() {
        lines = input
            .lines()
            .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('['))
            .map(|line| LyricLine {
                text: line.trim().to_owned(),
                time_ms: None,
                tokens: Vec::new(),
            })
            .collect();
    } else {
        for line in &mut lines {
            line.time_ms = line.time_ms.map(|time| time.saturating_sub(offset).max(0));
        }
        lines.sort_by_key(|line| line.time_ms);
    }
    let synced = lines.iter().any(|line| line.time_ms.is_some());
    let mut doc = LyricDocument {
        lines,
        synced,
        instrumental: false,
        source: "Local".into(),
    };
    doc.ensure_annotated();
    doc
}

pub fn active_index(document: &LyricDocument, position_ms: i64, offset_ms: i64) -> Option<usize> {
    let adjusted = position_ms.saturating_add(offset_ms);
    document
        .lines
        .iter()
        .rposition(|line| line.time_ms.is_some_and(|time| time <= adjusted))
}

fn normalize(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn document(record: Record) -> LyricDocument {
    let text = record
        .synced_lyrics
        .as_deref()
        .filter(|text| !text.trim().is_empty())
        .or(record.plain_lyrics.as_deref())
        .unwrap_or("");
    let mut result = parse_lrc(text);
    result.instrumental = record.instrumental;
    result.source = "LRCLIB".into();
    result
}

pub fn lookup(
    title: &str,
    artist: &str,
    album: &str,
    duration_secs: Option<f64>,
) -> Result<Option<LyricDocument>, String> {
    if title.trim().is_empty() {
        return Ok(None);
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("MediaPresence/0.1")
        .build()
        .map_err(|error| error.to_string())?;
    if !artist.trim().is_empty() {
        let mut query = vec![
            ("track_name", title.to_owned()),
            ("artist_name", artist.to_owned()),
        ];
        if !album.trim().is_empty() {
            query.push(("album_name", album.to_owned()));
        }
        if let Some(duration) = duration_secs.filter(|value| value.is_finite() && *value > 0.0) {
            query.push(("duration", duration.round().to_string()));
        }
        let response = client
            .get("https://lrclib.net/api/get")
            .query(&query)
            .send()
            .map_err(|error| error.to_string())?;
        if response.status().is_success() {
            return response
                .json::<Record>()
                .map(document)
                .map(Some)
                .map_err(|error| error.to_string());
        }
        if response.status() != reqwest::StatusCode::NOT_FOUND {
            return Err(format!("LRCLIB: {}", response.status()));
        }
    }
    let query = format!("{} {}", title.trim(), artist.trim());
    let response = client
        .get("https://lrclib.net/api/search")
        .query(&[("q", query)])
        .send()
        .and_then(|response| response.error_for_status())
        .map_err(|error| error.to_string())?;
    let records: Vec<Record> = response.json().map_err(|error| error.to_string())?;
    let wanted_title = normalize(title);
    let wanted_artist = normalize(artist);
    let mut matches = records.into_iter().filter(|record| {
        normalize(&record.track_name) == wanted_title
            && !wanted_artist.is_empty()
            && normalize(&record.artist_name) == wanted_artist
            && duration_secs
                .zip(record.duration)
                .is_none_or(|(a, b)| (a - b).abs() <= 2.0)
    });
    let first = matches.next();
    if matches.next().is_some() {
        return Ok(None);
    }
    Ok(first.map(document))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multiple_timestamps_and_applies_offset() {
        let lyrics =
            parse_lrc("\u{feff}[offset:500]\r\n[00:02.00][00:01.0]Hello\r\n[00:03.000]World");
        assert!(lyrics.synced);
        assert_eq!(
            lyrics
                .lines
                .iter()
                .map(|line| line.time_ms)
                .collect::<Vec<_>>(),
            vec![Some(500), Some(1500), Some(2500)]
        );
        assert_eq!(active_index(&lyrics, 1000, 0), Some(0));
        assert_eq!(active_index(&lyrics, 1000, 500), Some(1));
    }

    #[test]
    fn retains_plain_lyrics() {
        let lyrics = parse_lrc("First line\nSecond line");
        assert!(!lyrics.synced);
        assert_eq!(lyrics.lines.len(), 2);
        assert_eq!(active_index(&lyrics, 0, 0), None);
    }

    #[test]
    fn caches_and_evicts_played_lyrics() {
        let path = std::env::temp_dir()
            .join(format!("media-presence-cache-test-{}", std::process::id()))
            .join("lyrics_cache.json");
        let mut cache = LyricsCache::default();
        let doc = parse_lrc("[00:01.00]あんたは酔っ払うと");
        cache.insert("track-1".into(), doc.clone());
        cache.insert("track-2".into(), doc.clone());
        cache.evict_if_needed(1);
        assert_eq!(cache.entries.len(), 1);
        cache.save_to(&path).unwrap();
        let loaded = LyricsCache::load_from(&path).unwrap();
        assert_eq!(loaded.entries.len(), 1);
        let _ = fs::remove_file(&path);
        let _ = fs::remove_dir(path.parent().unwrap());
    }
}
