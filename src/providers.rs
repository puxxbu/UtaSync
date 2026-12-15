use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use reqwest::blocking::Client;
use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;

use crate::japanese;
use crate::lyrics::{self, LyricDocument, LyricLine};

const PROVIDER_MIN_INTERVAL: Duration = Duration::from_millis(350);
const DURATION_IDEAL_TOLERANCE_SECS: f64 = 3.0;
const DURATION_MAX_TOLERANCE_SECS: f64 = 5.0;

static RATE_LIMITER: OnceLock<Mutex<HashMap<&'static str, Instant>>> = OnceLock::new();

fn throttle(provider: &'static str) {
    let limiter = RATE_LIMITER.get_or_init(|| Mutex::new(HashMap::new()));
    let sleep_for = {
        let mut guard = limiter.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        let wait = guard
            .get(provider)
            .and_then(|last| PROVIDER_MIN_INTERVAL.checked_sub(now.saturating_duration_since(*last)));
        guard.insert(provider, now + wait.unwrap_or(Duration::ZERO));
        wait
    };
    if let Some(delay) = sleep_for
        && !delay.is_zero()
    {
        std::thread::sleep(delay);
    }
}

#[derive(Clone, Debug)]
pub struct TrackQuery {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_secs: Option<f64>,
    pub genres: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct NormalizedQuery {
    pub raw_title: String,
    pub raw_artist: String,
    pub raw_album: String,
    pub clean_title: String,
    pub clean_artist: String,
    pub duration_secs: Option<f64>,
    pub is_japanese: bool,
}

impl NormalizedQuery {
    pub fn from_track(query: &TrackQuery) -> Self {
        let raw_title = nfkc_collapse(&query.title);
        let raw_artist = nfkc_collapse(&query.artist);
        let raw_album = nfkc_collapse(&query.album);
        let clean_title = clean_metadata(&raw_title);
        let clean_artist = clean_artist_name(&raw_artist);
        let duration_secs = query
            .duration_secs
            .filter(|value| value.is_finite() && *value > 0.0);
        let is_japanese = is_japanese_or_asian(&raw_title, &raw_artist, &raw_album, &query.genres);
        Self {
            raw_title,
            raw_artist,
            raw_album,
            clean_title,
            clean_artist,
            duration_secs,
            is_japanese,
        }
    }

    pub fn search_term(&self) -> String {
        if self.clean_artist.is_empty() {
            self.clean_title.clone()
        } else {
            format!("{} {}", self.clean_title, self.clean_artist)
        }
    }

    pub fn duration_ms(&self) -> Option<u64> {
        self.duration_secs.map(|s| (s * 1000.0).round() as u64)
    }
}

/// Applies Unicode NFKC normalization and collapses whitespace (including full-width spaces).
pub fn nfkc_collapse(input: &str) -> String {
    let normalized: String = input.nfkc().collect();
    normalized.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_noise_tag(content: &str) -> bool {
    let lower = content.trim().to_ascii_lowercase();
    const PREFIXES: &[&str] = &[
        "feat.",
        "feat ",
        "ft.",
        "ft ",
        "featuring ",
        "with ",
        "prod.",
        "prod ",
        "remaster",
        "official",
        "lyric",
        "music video",
        "mv",
        "m/v",
        "audio",
        "visualizer",
        "tv size",
        "tv edit",
        "short ver",
        "full ver",
        "single ver",
        "album ver",
        "radio edit",
        "explicit",
        "clean",
        "live",
        "acoustic",
        "instrumental",
        "karaoke",
        "off vocal",
        "ver.",
        "version",
    ];
    if PREFIXES.iter().any(|p| lower.contains(p)) {
        return true;
    }
    // Year-prefixed remaster tags such as "2020 remaster" or "2011 mix".
    let tokens: Vec<&str> = lower.split_whitespace().collect();
    tokens.len() >= 2
        && tokens[0].len() == 4
        && tokens[0].chars().all(|c| c.is_ascii_digit())
        && matches!(tokens[1], "remaster" | "remastered" | "mix" | "version")
}

fn strip_bracketed_noise(input: &str, open: char, close: char) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == open
            && let Some(end_rel) = chars[i + 1..].iter().position(|&c| c == close)
        {
            let inner: String = chars[i + 1..i + 1 + end_rel].iter().collect();
            if is_noise_tag(&inner) {
                i += end_rel + 2;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Cleans streaming suffixes like `(Remastered 2020)`, `[Official Video]`, `(feat. ...)`, and `- TV Size`.
pub fn clean_metadata(input: &str) -> String {
    let nfkc = nfkc_collapse(input);
    let mut cleaned = strip_bracketed_noise(&nfkc, '(', ')');
    cleaned = strip_bracketed_noise(&cleaned, '[', ']');
    cleaned = strip_bracketed_noise(&cleaned, '【', '】');
    for separator in [" - ", " / ", " | "] {
        if let Some((head, tail)) = cleaned.rsplit_once(separator)
            && !head.trim().is_empty()
            && is_noise_tag(tail)
        {
            cleaned = head.to_owned();
        }
    }
    let result = nfkc_collapse(&cleaned);
    if result.is_empty() { nfkc } else { result }
}

fn clean_artist_name(input: &str) -> String {
    let cleaned = clean_metadata(input);
    // Keep the primary artist when multiple collaborators are separated by standard delimiters.
    for sep in [", ", " & ", " feat. ", " ft. ", " x ", " × "] {
        if let Some((primary, _)) = cleaned.split_once(sep)
            && !primary.trim().is_empty()
        {
            return primary.trim().to_owned();
        }
    }
    cleaned
}

pub fn is_japanese_or_asian(title: &str, artist: &str, album: &str, genres: &[String]) -> bool {
    if japanese::has_japanese(title)
        || japanese::has_japanese(artist)
        || japanese::has_japanese(album)
    {
        return true;
    }
    genres.iter().any(|genre| {
        let lower = genre.to_ascii_lowercase();
        lower.contains("j-pop")
            || lower.contains("j-rock")
            || lower.contains("jpop")
            || lower.contains("jrock")
            || lower.contains("anime")
            || lower.contains("japanese")
            || lower.contains("vocaloid")
            || lower.contains("city pop")
            || lower.contains("anisong")
    })
}

pub fn normalize_key(value: &str) -> String {
    value
        .nfkc()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DurationFit {
    Ideal,
    Acceptable,
    Unknown,
    Rejected,
}

pub fn evaluate_duration(expected_secs: Option<f64>, candidate_secs: Option<f64>) -> DurationFit {
    match (expected_secs, candidate_secs.filter(|v| v.is_finite() && *v > 0.0)) {
        (Some(expected), Some(candidate)) => {
            let diff = (expected - candidate).abs();
            if diff <= DURATION_IDEAL_TOLERANCE_SECS {
                DurationFit::Ideal
            } else if diff <= DURATION_MAX_TOLERANCE_SECS {
                DurationFit::Acceptable
            } else {
                DurationFit::Rejected
            }
        }
        _ => DurationFit::Unknown,
    }
}

fn score_candidate(
    query: &NormalizedQuery,
    cand_title: &str,
    cand_artist: &str,
    cand_duration_secs: Option<f64>,
) -> Option<i32> {
    let duration_fit = evaluate_duration(query.duration_secs, cand_duration_secs);
    if duration_fit == DurationFit::Rejected {
        return None;
    }

    let wanted_title = normalize_key(&query.clean_title);
    let wanted_raw_title = normalize_key(&query.raw_title);
    let wanted_artist = normalize_key(&query.clean_artist);
    let got_title = normalize_key(&clean_metadata(cand_title));
    let got_raw_title = normalize_key(cand_title);
    let got_artist = normalize_key(cand_artist);

    let title_score = if got_title == wanted_title || got_raw_title == wanted_raw_title {
        60
    } else if !wanted_title.is_empty()
        && (got_title.contains(&wanted_title) || wanted_title.contains(&got_title))
    {
        35
    } else {
        return None;
    };

    let artist_score = if wanted_artist.is_empty() {
        10
    } else if got_artist == wanted_artist {
        40
    } else if got_artist.contains(&wanted_artist) || wanted_artist.contains(&got_artist) {
        25
    } else {
        return None;
    };

    let duration_score = match duration_fit {
        DurationFit::Ideal => 25,
        DurationFit::Acceptable => 12,
        DurationFit::Unknown => 5,
        DurationFit::Rejected => unreachable!(),
    };

    Some(title_score + artist_score + duration_score)
}

pub trait LyricsProvider {
    fn name(&self) -> &'static str;
    fn search(
        &self,
        client: &Client,
        query: &NormalizedQuery,
    ) -> Result<Option<LyricDocument>, String>;
}

// ---------------------------------------------------------------------------
// Tier 1: LRCLIB (Open-Source, MIT, Free REST API)
// ---------------------------------------------------------------------------

pub struct LrclibProvider;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrclibRecord {
    track_name: String,
    artist_name: String,
    duration: Option<f64>,
    instrumental: bool,
    synced_lyrics: Option<String>,
    plain_lyrics: Option<String>,
}

impl LrclibRecord {
    fn into_document(self) -> LyricDocument {
        let synced_raw = self
            .synced_lyrics
            .as_deref()
            .filter(|text| lyrics::has_valid_lrc_timestamps(text));
        let text = synced_raw
            .or(self.plain_lyrics.as_deref())
            .unwrap_or("");
        let mut doc = lyrics::parse_lrc(text);
        doc.instrumental = self.instrumental;
        doc.source = "LRCLIB".into();
        doc
    }
}

impl LrclibProvider {
    fn exact_get(
        client: &Client,
        title: &str,
        artist: &str,
        album: Option<&str>,
        duration_secs: Option<f64>,
    ) -> Result<Option<LrclibRecord>, String> {
        if title.is_empty() || artist.is_empty() {
            return Ok(None);
        }
        throttle("lrclib");
        let mut params = vec![
            ("track_name", title.to_owned()),
            ("artist_name", artist.to_owned()),
        ];
        if let Some(album) = album.filter(|a| !a.is_empty()) {
            params.push(("album_name", album.to_owned()));
        }
        if let Some(duration) = duration_secs {
            params.push(("duration", duration.round().to_string()));
        }
        let response = client
            .get("https://lrclib.net/api/get")
            .query(&params)
            .send()
            .map_err(|error| error.to_string())?;
        if response.status().is_success() {
            return response
                .json::<LrclibRecord>()
                .map(Some)
                .map_err(|error| error.to_string());
        }
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        Err(format!("LRCLIB: {}", response.status()))
    }

    fn search_query(
        client: &Client,
        search_q: &str,
        query: &NormalizedQuery,
    ) -> Result<Option<LyricDocument>, String> {
        if search_q.trim().is_empty() {
            return Ok(None);
        }
        throttle("lrclib");
        let response = client
            .get("https://lrclib.net/api/search")
            .query(&[("q", search_q)])
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|error| error.to_string())?;
        let records: Vec<LrclibRecord> = response.json().map_err(|error| error.to_string())?;
        let best = records
            .into_iter()
            .filter_map(|record| {
                let mut score = score_candidate(
                    query,
                    &record.track_name,
                    &record.artist_name,
                    record.duration,
                )?;
                if record
                    .synced_lyrics
                    .as_deref()
                    .is_some_and(lyrics::has_valid_lrc_timestamps)
                {
                    score += 30;
                }
                Some((score, record))
            })
            .max_by_key(|(score, _)| *score)
            .map(|(_, record)| record.into_document());
        Ok(best)
    }
}

impl LyricsProvider for LrclibProvider {
    fn name(&self) -> &'static str {
        "LRCLIB"
    }

    fn search(
        &self,
        client: &Client,
        query: &NormalizedQuery,
    ) -> Result<Option<LyricDocument>, String> {
        let mut plain_fallback: Option<LyricDocument> = None;

        // 1) Exact match with full normalized metadata (including album).
        if let Some(record) = Self::exact_get(
            client,
            &query.raw_title,
            &query.raw_artist,
            Some(&query.raw_album),
            query.duration_secs,
        )? {
            let doc = record.into_document();
            if doc.synced || doc.instrumental {
                return Ok(Some(doc));
            }
            if !doc.lines.is_empty() {
                plain_fallback = Some(doc);
            }
        }

        // 2) Dual query without album using cleaned title/artist.
        if (query.clean_title != query.raw_title
            || query.clean_artist != query.raw_artist
            || !query.raw_album.is_empty())
            && let Some(record) = Self::exact_get(
                client,
                &query.clean_title,
                &query.clean_artist,
                None,
                query.duration_secs,
            )?
        {
            let doc = record.into_document();
            if doc.synced || doc.instrumental {
                return Ok(Some(doc));
            }
            if plain_fallback.is_none() && !doc.lines.is_empty() {
                plain_fallback = Some(doc);
            }
        }

        // 3) Search fallback with cleaned `Title Artist`.
        if let Some(doc) = Self::search_query(client, &query.search_term(), query)? {
            if doc.synced || doc.instrumental {
                return Ok(Some(doc));
            }
            if plain_fallback.is_none() && !doc.lines.is_empty() {
                plain_fallback = Some(doc);
            }
        }

        Ok(plain_fallback)
    }
}

// ---------------------------------------------------------------------------
// Tier 2A: NetEase Cloud Music / 163 Music (Massive Japanese + Global Catalog)
// ---------------------------------------------------------------------------

pub struct NetEaseProvider;

#[derive(Deserialize)]
struct NetEaseSearchResponse {
    result: Option<NetEaseSearchResult>,
}

#[derive(Deserialize)]
struct NetEaseSearchResult {
    songs: Option<Vec<NetEaseSong>>,
}

#[derive(Deserialize)]
struct NetEaseSong {
    id: u64,
    name: String,
    duration: Option<u64>,
    artists: Option<Vec<NetEaseArtist>>,
}

#[derive(Deserialize)]
struct NetEaseArtist {
    name: String,
}

#[derive(Deserialize)]
struct NetEaseLyricResponse {
    lrc: Option<NetEaseLrcField>,
}

#[derive(Deserialize)]
struct NetEaseLrcField {
    lyric: Option<String>,
}

impl LyricsProvider for NetEaseProvider {
    fn name(&self) -> &'static str {
        "NetEase"
    }

    fn search(
        &self,
        client: &Client,
        query: &NormalizedQuery,
    ) -> Result<Option<LyricDocument>, String> {
        let keyword = query.search_term();
        if keyword.is_empty() {
            return Ok(None);
        }
        throttle("netease");
        let response = client
            .get("https://music.163.com/api/search/get")
            .header("Referer", "https://music.163.com/")
            .header("Cookie", "appver=1.5.0.75771")
            .query(&[("s", keyword.as_str()), ("type", "1"), ("limit", "8")])
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|error| error.to_string())?;
        let parsed: NetEaseSearchResponse = response.json().map_err(|e| e.to_string())?;
        let songs = parsed
            .result
            .and_then(|r| r.songs)
            .unwrap_or_default();

        let mut ranked: Vec<(i32, NetEaseSong)> = songs
            .into_iter()
            .filter_map(|song| {
                let artist_joined = song
                    .artists
                    .as_deref()
                    .unwrap_or(&[])
                    .iter()
                    .map(|a| a.name.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                let dur_secs = song.duration.map(|ms| ms as f64 / 1000.0);
                let score = score_candidate(query, &song.name, &artist_joined, dur_secs)?;
                Some((score, song))
            })
            .collect();
        ranked.sort_by_key(|a| std::cmp::Reverse(a.0));

        let mut plain_fallback: Option<LyricDocument> = None;
        for (_, song) in ranked.into_iter().take(3) {
            throttle("netease");
            let lyric_res = client
                .get("https://music.163.com/api/song/lyric")
                .header("Referer", "https://music.163.com/")
                .query(&[("id", song.id.to_string()), ("lv", "1".into()), ("tv", "-1".into())])
                .send();
            let Ok(resp) = lyric_res.and_then(|r| r.error_for_status()) else {
                continue;
            };
            let Ok(lyric_json) = resp.json::<NetEaseLyricResponse>() else {
                continue;
            };
            let Some(raw_lrc) = lyric_json.lrc.and_then(|f| f.lyric) else {
                continue;
            };
            if raw_lrc.trim().is_empty() {
                continue;
            }
            let mut doc = lyrics::parse_lrc(&raw_lrc);
            doc.source = "NetEase".into();
            if doc.synced && !doc.lines.is_empty() {
                return Ok(Some(doc));
            }
            if plain_fallback.is_none() && !doc.lines.is_empty() {
                plain_fallback = Some(doc);
            }
        }
        Ok(plain_fallback)
    }
}

// ---------------------------------------------------------------------------
// Tier 2B: Kugou Music (Strong Asian/Japanese Synced LRC Catalog)
// ---------------------------------------------------------------------------

pub struct KugouProvider;

#[derive(Deserialize)]
struct KugouSearchResponse {
    candidates: Option<Vec<KugouCandidate>>,
}

#[derive(Deserialize)]
struct KugouCandidate {
    id: String,
    accesskey: String,
    song: String,
    singer: String,
    duration: Option<u64>,
}

#[derive(Deserialize)]
struct KugouDownloadResponse {
    content: Option<String>,
}

impl LyricsProvider for KugouProvider {
    fn name(&self) -> &'static str {
        "Kugou"
    }

    fn search(
        &self,
        client: &Client,
        query: &NormalizedQuery,
    ) -> Result<Option<LyricDocument>, String> {
        let keyword = query.search_term();
        if keyword.is_empty() {
            return Ok(None);
        }
        throttle("kugou");
        let mut params = vec![
            ("ver", "1".to_owned()),
            ("man", "yes".to_owned()),
            ("client", "pc".to_owned()),
            ("keyword", keyword),
        ];
        if let Some(duration_ms) = query.duration_ms() {
            params.push(("duration", duration_ms.to_string()));
        }
        let response = client
            .get("http://lyrics.kugou.com/search")
            .query(&params)
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|error| error.to_string())?;
        let parsed: KugouSearchResponse = response.json().map_err(|e| e.to_string())?;
        let candidates = parsed.candidates.unwrap_or_default();

        let mut ranked: Vec<(i32, KugouCandidate)> = candidates
            .into_iter()
            .filter_map(|cand| {
                let dur_secs = cand.duration.map(|ms| ms as f64 / 1000.0);
                let score = score_candidate(query, &cand.song, &cand.singer, dur_secs)?;
                Some((score, cand))
            })
            .collect();
        ranked.sort_by_key(|a| std::cmp::Reverse(a.0));

        for (_, cand) in ranked.into_iter().take(2) {
            throttle("kugou");
            let download_res = client
                .get("http://lyrics.kugou.com/download")
                .query(&[
                    ("ver", "1"),
                    ("client", "pc"),
                    ("id", cand.id.as_str()),
                    ("accesskey", cand.accesskey.as_str()),
                    ("fmt", "lrc"),
                    ("charset", "utf8"),
                ])
                .send();
            let Ok(resp) = download_res.and_then(|r| r.error_for_status()) else {
                continue;
            };
            let Ok(dl) = resp.json::<KugouDownloadResponse>() else {
                continue;
            };
            let Some(encoded) = dl.content else {
                continue;
            };
            let Ok(bytes) = BASE64.decode(encoded.trim()) else {
                continue;
            };
            let Ok(raw_lrc) = String::from_utf8(bytes) else {
                continue;
            };
            if lyrics::has_valid_lrc_timestamps(&raw_lrc) {
                let mut doc = lyrics::parse_lrc(&raw_lrc);
                doc.source = "Kugou".into();
                if doc.synced && !doc.lines.is_empty() {
                    return Ok(Some(doc));
                }
            }
        }
        Ok(None)
    }
}

// ---------------------------------------------------------------------------
// Tier 2C: PetitLyrics / プチリリ (Japanese Major & Indie Fallback)
// ---------------------------------------------------------------------------

pub struct PetitLyricsProvider;

fn form_urlencode(pairs: &[(&str, &str)]) -> String {
    let mut encoded = String::new();
    for (idx, (key, value)) in pairs.iter().enumerate() {
        if idx > 0 {
            encoded.push('&');
        }
        percent_encode(key, &mut encoded);
        encoded.push('=');
        percent_encode(value, &mut encoded);
    }
    encoded
}

fn percent_encode(input: &str, out: &mut String) {
    for &byte in input.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push('+'),
            _ => {
                use std::fmt::Write as _;
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
}

fn extract_xml_tag<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let rest = &xml[start..];
    let end = rest.find(&close)?;
    Some(&rest[..end])
}

/// Parses PetitLyrics `<wsy>` XML payload into a synced `LyricDocument`.
pub fn parse_petitlyrics_wsy(xml: &str) -> Option<LyricDocument> {
    if !xml.contains("<wsy>") && !xml.contains("<line>") {
        return None;
    }
    let mut lines = Vec::new();
    let mut rest = xml;
    while let Some(line_start) = rest.find("<line>") {
        let after_start = &rest[line_start + 6..];
        let Some(line_end) = after_start.find("</line>") else {
            break;
        };
        let block = &after_start[..line_end];
        rest = &after_start[line_end + 7..];

        let text = extract_xml_tag(block, "linestring")
            .map(xml_unescape)
            .unwrap_or_default()
            .trim()
            .to_owned();
        let time_ms = extract_xml_tag(block, "starttime")
            .and_then(|val| val.trim().parse::<i64>().ok());
        if !text.is_empty() || time_ms.is_some() {
            lines.push(LyricLine {
                text,
                time_ms,
                tokens: Vec::new(),
            });
        }
    }
    let synced = lines.iter().any(|l| l.time_ms.is_some());
    if lines.is_empty() || !synced {
        return None;
    }
    let mut doc = LyricDocument {
        lines,
        synced: true,
        instrumental: false,
        source: "PetitLyrics".into(),
    };
    doc.ensure_annotated();
    Some(doc)
}

fn xml_unescape(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

impl PetitLyricsProvider {
    fn fetch(
        client: &Client,
        query: &NormalizedQuery,
        lyrics_type: &str,
    ) -> Result<Option<String>, String> {
        throttle("petitlyrics");
        let body = form_urlencode(&[
            ("clientAppId", "p1110417"),
            ("lyricsType", lyrics_type),
            ("terminalType", "10"),
            ("key_title", query.clean_title.as_str()),
            ("key_artist", query.clean_artist.as_str()),
        ]);
        let response = client
            .post("https://p1.petitlyrics.com/api/GetPetitLyricsData.php")
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|error| error.to_string())?;
        let xml = response.text().map_err(|e| e.to_string())?;
        let status = extract_xml_tag(&xml, "status").unwrap_or("");
        if status != "00000000" {
            return Ok(None);
        }
        // Validate duration if returned by PetitLyrics.
        if let Some(dur_ms) = extract_xml_tag(&xml, "duration")
            .and_then(|d| d.trim().parse::<u64>().ok())
            .filter(|d| *d > 0)
            && evaluate_duration(query.duration_secs, Some(dur_ms as f64 / 1000.0))
                == DurationFit::Rejected
        {
            return Ok(None);
        }
        let Some(encoded) = extract_xml_tag(&xml, "lyricsData") else {
            return Ok(None);
        };
        let Ok(bytes) = BASE64.decode(encoded.trim()) else {
            return Ok(None);
        };
        Ok(String::from_utf8(bytes).ok())
    }
}

impl LyricsProvider for PetitLyricsProvider {
    fn name(&self) -> &'static str {
        "PetitLyrics"
    }

    fn search(
        &self,
        client: &Client,
        query: &NormalizedQuery,
    ) -> Result<Option<LyricDocument>, String> {
        if !query.is_japanese || query.clean_title.is_empty() {
            return Ok(None);
        }
        // Try synced WSY XML first if available.
        if let Ok(Some(decoded)) = Self::fetch(client, query, "3")
            && let Some(doc) = parse_petitlyrics_wsy(&decoded)
        {
            return Ok(Some(doc));
        }
        // Fallback to plain UTF-8 Japanese lyrics for reading mode.
        if let Some(plain) = Self::fetch(client, query, "1")?
            && !plain.trim().is_empty()
        {
            let mut doc = lyrics::parse_lrc(&plain);
            doc.source = "PetitLyrics".into();
            if !doc.lines.is_empty() {
                return Ok(Some(doc));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_fullwidth_and_strips_streaming_noise() {
        let query = NormalizedQuery::from_track(&TrackQuery {
            title: "ＡＢＣ　夜に駆ける (Remastered 2020) [Official Video] - TV Size".into(),
            artist: "ＹＯＡＳＯＢＩ (feat. Guest)".into(),
            album: "THE　BOOK".into(),
            duration_secs: Some(261.0),
            genres: vec![],
        });
        assert_eq!(query.clean_title, "ABC 夜に駆ける");
        assert_eq!(query.clean_artist, "YOASOBI");
        assert!(query.is_japanese);
    }

    #[test]
    fn cleans_western_rock_metadata_and_detects_global_route() {
        let query = NormalizedQuery::from_track(&TrackQuery {
            title: "Bohemian Rhapsody (2011 Remaster)".into(),
            artist: "Queen".into(),
            album: "A Night at the Opera".into(),
            duration_secs: Some(354.0),
            genres: vec!["Classic Rock".into()],
        });
        assert_eq!(query.clean_title, "Bohemian Rhapsody");
        assert_eq!(query.clean_artist, "Queen");
        assert!(!query.is_japanese);
    }

    #[test]
    fn enforces_duration_tolerance_rules() {
        assert_eq!(evaluate_duration(Some(261.0), Some(263.5)), DurationFit::Ideal);
        assert_eq!(
            evaluate_duration(Some(261.0), Some(265.2)),
            DurationFit::Acceptable
        );
        assert_eq!(
            evaluate_duration(Some(261.0), Some(90.0)),
            DurationFit::Rejected
        );
    }

    #[test]
    fn parses_petitlyrics_wsy_xml_into_synced_document() {
        let xml = r#"<wsy><line><linestring>夜空を見上げて</linestring><word><starttime>1200</starttime><endtime>2000</endtime><wordstring>夜空を見上げて</wordstring></word></line></wsy>"#;
        let doc = parse_petitlyrics_wsy(xml).expect("should parse wsy");
        assert!(doc.synced);
        assert_eq!(doc.source, "PetitLyrics");
        assert_eq!(doc.lines.len(), 1);
        assert_eq!(doc.lines[0].time_ms, Some(1200));
        assert_eq!(doc.lines[0].text, "夜空を見上げて");
        assert!(!doc.lines[0].tokens.is_empty());
    }
}
