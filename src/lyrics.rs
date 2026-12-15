use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::providers::{
    KugouProvider, LrclibProvider, LyricsProvider, NetEaseProvider, NormalizedQuery,
    PetitLyricsProvider, TrackQuery,
};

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

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn clear(&mut self) -> usize {
        let count = self.entries.len();
        self.entries.clear();
        count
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

fn timestamp(value: &str) -> Option<i64> {
    let (minutes, seconds) = value.split_once(':')?;
    let minutes: i64 = minutes.parse().ok()?;
    let seconds: f64 = seconds.parse().ok()?;
    if minutes < 0 || !(0.0..60.0).contains(&seconds) {
        return None;
    }
    Some(minutes.checked_mul(60_000)? + (seconds * 1000.0).round() as i64)
}

/// Validates that raw LRC text contains at least one standard `[mm:ss.xx]` / `[mm:ss.xxx]` timestamp.
pub fn has_valid_lrc_timestamps(input: &str) -> bool {
    let input = input.trim_start_matches('\u{feff}');
    input.lines().any(|raw| {
        let mut rest = raw.trim_end_matches('\r');
        while let Some(tag) = rest.strip_prefix('[') {
            let Some((value, tail)) = tag.split_once(']') else {
                break;
            };
            if timestamp(value).is_some() {
                return true;
            }
            rest = tail;
        }
        false
    })
}

fn is_credit_line(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    const CREDIT_PREFIXES: &[&str] = &[
        "作词",
        "作詞",
        "作曲",
        "编曲",
        "編曲",
        "制作人",
        "製作人",
        "监制",
        "混音",
        "母带",
        "录音",
        "吉他",
        "贝斯",
        "和声",
        "演唱",
        "原唱",
        "歌词",
        "词",
        "曲",
        "lyrics",
        "lyricist",
        "composer",
        "composed by",
        "arranged by",
        "produced by",
    ];
    let lower = trimmed.to_ascii_lowercase();
    for prefix in CREDIT_PREFIXES {
        let matched = if prefix.is_ascii() {
            lower
                .strip_prefix(prefix)
                .map(|rest| rest.trim_start())
        } else {
            trimmed
                .strip_prefix(prefix)
                .map(|rest| rest.trim_start())
        };
        if let Some(rest) = matched
            && (rest.starts_with(':')
                || rest.starts_with('：')
                || rest.starts_with('-')
                || rest.starts_with('/')
                || rest.is_empty())
        {
            return true;
        }
    }
    false
}

fn sanitize_lines(lines: &mut Vec<LyricLine>) {
    // Strip leading metadata credits (common in NetEase/Kugou, e.g. `作词 : ...`, `作曲 : ...`).
    let mut start = 0;
    while start < lines.len() {
        let line = &lines[start];
        let early = line.time_ms.is_none_or(|t| t <= 20_000);
        if early && (line.text.trim().is_empty() || is_credit_line(&line.text)) {
            start += 1;
        } else {
            break;
        }
    }
    if start > 0 && start < lines.len() {
        lines.drain(0..start);
    }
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
    sanitize_lines(&mut lines);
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

// LRC usually records only line start times. After a long gap, keep the
// previous line visible briefly before preparing the next line.
pub fn display_indices(
    document: &LyricDocument,
    position_ms: i64,
    offset_ms: i64,
) -> (Option<usize>, Option<usize>) {
    let adjusted = position_ms.saturating_add(offset_ms);
    let current = active_index(document, position_ms, offset_ms);
    let next = match current {
        Some(index) => ((index + 1)..document.lines.len())
            .find(|&i| !document.lines[i].text.trim().is_empty()),
        None => (0..document.lines.len()).find(|&i| !document.lines[i].text.trim().is_empty()),
    };
    let Some(index) = current else {
        return (None, next);
    };
    let line = &document.lines[index];
    let long_pause = line.text.trim().is_empty()
        || next
            .and_then(|i| document.lines[i].time_ms)
            .zip(line.time_ms)
            .is_some_and(|(next_time, start)| {
                next_time.saturating_sub(start) >= 12_000
                    && adjusted.saturating_sub(start) >= 8_000
            });
    if long_pause {
        (None, next)
    } else {
        (Some(index), next)
    }
}

/// Executes the free/open-source multi-provider waterfall:
/// - Japanese / Asian tracks: LRCLIB -> NetEase -> PetitLyrics -> Kugou
/// - Global / Western tracks: LRCLIB -> NetEase -> Kugou
///
/// Stops immediately on the first valid synced lyrics (or instrumental),
/// falling back to plain lyrics only if no synced source matches.
pub fn lookup(track: &TrackQuery) -> Result<Option<LyricDocument>, String> {
    let query = NormalizedQuery::from_track(track);
    if query.clean_title.is_empty() {
        return Ok(None);
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent("MediaPresence/0.1 (https://github.com/local/media-presence)")
        .build()
        .map_err(|error| error.to_string())?;

    let providers: Vec<Box<dyn LyricsProvider>> = if query.is_japanese {
        vec![
            Box::new(LrclibProvider),
            Box::new(NetEaseProvider),
            Box::new(PetitLyricsProvider),
            Box::new(KugouProvider),
        ]
    } else {
        vec![
            Box::new(LrclibProvider),
            Box::new(NetEaseProvider),
            Box::new(KugouProvider),
        ]
    };

    let mut plain_fallback: Option<LyricDocument> = None;
    let mut any_succeeded = false;
    let mut last_error: Option<String> = None;

    for provider in providers {
        match provider.search(&client, &query) {
            Ok(Some(mut doc)) => {
                any_succeeded = true;
                if doc.instrumental {
                    return Ok(Some(doc));
                }
                if doc.synced && !doc.lines.is_empty() {
                    doc.ensure_annotated();
                    return Ok(Some(doc));
                }
                if plain_fallback.is_none() && !doc.lines.is_empty() {
                    doc.ensure_annotated();
                    plain_fallback = Some(doc);
                }
            }
            Ok(None) => {
                any_succeeded = true;
            }
            Err(error) => {
                last_error = Some(format!("{}: {error}", provider.name()));
            }
        }
    }

    if let Some(doc) = plain_fallback {
        return Ok(Some(doc));
    }
    if any_succeeded {
        return Ok(None);
    }
    Err(last_error.unwrap_or_else(|| "Could not contact lyrics providers".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepares_next_line_during_long_and_explicit_gaps() {
        let lyrics = parse_lrc("[00:05.00]First\n[00:25.00]Next\n[00:30.00]\n[00:40.00]Last");
        assert_eq!(display_indices(&lyrics, 0, 0), (None, Some(0)));
        assert_eq!(display_indices(&lyrics, 12_999, 0), (Some(0), Some(1)));
        assert_eq!(display_indices(&lyrics, 13_000, 0), (None, Some(1)));
        assert_eq!(display_indices(&lyrics, 24_000, 1_000), (Some(1), Some(3)));
        assert_eq!(display_indices(&lyrics, 30_000, 0), (None, Some(3)));
        assert_eq!(display_indices(&lyrics, 40_000, 0), (Some(3), None));
    }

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
    fn sanitizes_leading_netease_and_kugou_credit_lines() {
        let raw = "\
[00:00.000] 制作人 : Ayase
[00:00.357] 作词 : Ayase
[00:00.714] 作曲：Ayase
[00:01.071] 编曲 : Ayase
[00:01.430]沈むように溶けてゆくように
[00:08.831]二人だけの空が広がる夜に";
        assert!(has_valid_lrc_timestamps(raw));
        let lyrics = parse_lrc(raw);
        assert!(lyrics.synced);
        assert_eq!(lyrics.lines.len(), 2);
        assert_eq!(lyrics.lines[0].text, "沈むように溶けてゆくように");
        assert!(!lyrics.lines[0].tokens.is_empty());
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
        assert_eq!(loaded.len(), 1);
        let mut loaded = loaded;
        assert_eq!(loaded.clear(), 1);
        assert_eq!(loaded.len(), 0);
        let _ = fs::remove_file(&path);
        let _ = fs::remove_dir(path.parent().unwrap());
    }
}
