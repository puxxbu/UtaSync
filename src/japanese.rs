use std::borrow::Cow;
use std::sync::OnceLock;

use lindera::{
    dictionary::{Dictionary, load_dictionary},
    mode::Mode,
    segmenter::Segmenter,
};
use serde::{Deserialize, Serialize};
use wana_kana::ConvertJapanese;

static DICTIONARY: OnceLock<Option<Dictionary>> = OnceLock::new();

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JapaneseToken {
    pub surface: String,
    pub hiragana: String,
    pub romaji: String,
}

impl JapaneseToken {
    /// Returns the hiragana reading only when the token contains kanji.
    pub fn furigana(&self) -> Option<&str> {
        if has_kanji(&self.surface) && !self.hiragana.is_empty() && self.hiragana != self.surface {
            Some(self.hiragana.as_str())
        } else {
            None
        }
    }

    /// Returns spaced furigana (e.g. `よ っ ぱ ら う`) for mora-level reading.
    pub fn spaced_furigana(&self) -> Option<String> {
        let reading = self.furigana()?;
        let spaced = reading
            .chars()
            .map(|ch| ch.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        Some(spaced)
    }
}

pub fn is_kanji(ch: char) -> bool {
    matches!(
        ch,
        '\u{3005}' | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}'
    )
}

pub fn is_kana(ch: char) -> bool {
    matches!(ch, '\u{3040}'..='\u{309F}' | '\u{30A0}'..='\u{30FF}')
}

pub fn has_kanji(text: &str) -> bool {
    text.chars().any(is_kanji)
}

pub fn has_kana(text: &str) -> bool {
    text.chars().any(is_kana)
}

pub fn has_japanese(text: &str) -> bool {
    text.chars().any(|ch| is_kanji(ch) || is_kana(ch))
}

fn is_small_combining_kana(ch: char) -> bool {
    matches!(
        ch,
        'ゃ' | 'ゅ'
            | 'ょ'
            | 'ぁ'
            | 'ぃ'
            | 'ぅ'
            | 'ぇ'
            | 'ぉ'
            | 'ゎ'
            | 'ャ'
            | 'ュ'
            | 'ョ'
            | 'ァ'
            | 'ィ'
            | 'ゥ'
            | 'ェ'
            | 'ォ'
            | 'ヮ'
            | 'ヵ'
            | 'ヶ'
    )
}

fn is_sokuon(ch: char) -> bool {
    matches!(ch, 'っ' | 'ッ')
}

/// Splits a pure hiragana/katakana sequence into readable mora chunks.
/// Keeps digraphs (`きゃ`, `ディ`), prolonged vowels (`コー`), and geminate consonants (`っぱ`) intact.
pub fn split_kana_morae(kana: &str) -> Vec<String> {
    let chars: Vec<char> = kana.chars().collect();
    let mut chunks = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let mut chunk = String::new();
        if is_sokuon(chars[i]) && i + 1 < chars.len() && is_kana(chars[i + 1]) {
            chunk.push(chars[i]);
            i += 1;
        }
        chunk.push(chars[i]);
        i += 1;
        while i < chars.len() && (is_small_combining_kana(chars[i]) || chars[i] == 'ー') {
            chunk.push(chars[i]);
            i += 1;
        }
        chunks.push(chunk);
    }
    chunks
}

fn kana_chunk_to_romaji(chunk: &str) -> String {
    let normalized = chunk.to_hiragana();
    let mapped = match normalized.as_str() {
        "てぃ" => Some("ti"),
        "でぃ" => Some("di"),
        "とぅ" => Some("tu"),
        "どぅ" => Some("du"),
        "でゅ" => Some("dyu"),
        "てゅ" => Some("tyu"),
        "ふぁ" => Some("fa"),
        "ふぃ" => Some("fi"),
        "ふぇ" => Some("fe"),
        "ふぉ" => Some("fo"),
        "うぃ" => Some("wi"),
        "うぇ" => Some("we"),
        "うぉ" => Some("wo"),
        "しぇ" => Some("she"),
        "じぇ" => Some("je"),
        "ちぇ" => Some("che"),
        "つぁ" => Some("tsa"),
        "つぃ" => Some("tsi"),
        "つぇ" => Some("tse"),
        "つぉ" => Some("tso"),
        "ゔぁ" => Some("va"),
        "ゔぃ" => Some("vi"),
        "ゔ" => Some("vu"),
        "ゔぇ" => Some("ve"),
        "ゔぉ" => Some("vo"),
        _ => None,
    };
    if let Some(romaji) = mapped {
        return romaji.to_owned();
    }
    chunk.to_romaji()
}

fn kana_to_romaji(kana: &str) -> String {
    split_kana_morae(kana)
        .into_iter()
        .map(|chunk| kana_chunk_to_romaji(&chunk))
        .collect::<String>()
}

fn mora_romaji_from_kana(kana: &str) -> String {
    split_kana_morae(kana)
        .into_iter()
        .map(|chunk| kana_chunk_to_romaji(&chunk))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("·")
}

/// Expands word tokens into mora-level tokens for syllable-by-syllable reading.
/// Kanji compounds keep their surface intact with mora-separated romaji (`yo·ppa·ra·u`),
/// while pure hiragana/katakana tokens split into per-mora columns (`あ`/`a`, `メ`/`me`, `ディ`/`di`).
pub fn to_mora_tokens(tokens: &[JapaneseToken]) -> Vec<JapaneseToken> {
    let mut out = Vec::with_capacity(tokens.len() * 2);
    for token in tokens {
        if has_kanji(&token.surface) {
            let romaji = if !token.hiragana.is_empty() {
                mora_romaji_from_kana(&token.hiragana)
            } else {
                token.romaji.clone()
            };
            out.push(JapaneseToken {
                surface: token.surface.clone(),
                hiragana: token.hiragana.clone(),
                romaji,
            });
            continue;
        }
        if has_kana(&token.surface) && token.surface.chars().all(is_kana) {
            let chunks = split_kana_morae(&token.surface);
            if chunks.len() <= 1 {
                out.push(token.clone());
            } else {
                for chunk in chunks {
                    let hiragana = chunk.to_hiragana();
                    let romaji = kana_chunk_to_romaji(&chunk);
                    out.push(JapaneseToken {
                        surface: chunk,
                        hiragana,
                        romaji,
                    });
                }
            }
            continue;
        }
        out.push(token.clone());
    }
    out
}

/// Formats a compact single-line romaji preview (used beneath the upcoming lyric line).
pub fn format_romaji_preview(text: &str, tokens: &[JapaneseToken], mora: bool) -> String {
    if !has_japanese(text) {
        return String::new();
    }
    let mut parts = Vec::new();
    for token in tokens {
        let trimmed = token.surface.trim();
        if trimmed.is_empty() {
            continue;
        }
        let piece = if mora {
            if has_kanji(trimmed) && !token.hiragana.is_empty() {
                mora_romaji_from_kana(&token.hiragana)
            } else if has_kana(trimmed) && trimmed.chars().all(is_kana) {
                let chunks = split_kana_morae(trimmed);
                if chunks.len() <= 1 {
                    token.romaji.clone()
                } else {
                    mora_romaji_from_kana(trimmed)
                }
            } else {
                token.romaji.clone()
            }
        } else {
            token.romaji.clone()
        };
        if !piece.is_empty() {
            parts.push(piece);
        } else if trimmed.chars().all(|c| c.is_ascii_alphanumeric()) {
            parts.push(trimmed.to_ascii_lowercase());
        }
    }
    parts.join(" ")
}

fn dictionary() -> Option<Dictionary> {
    DICTIONARY
        .get_or_init(|| load_dictionary("embedded://ipadic").ok())
        .clone()
}

pub fn annotate(text: &str) -> Vec<JapaneseToken> {
    if text.is_empty() {
        return Vec::new();
    }
    if !has_japanese(text) {
        return vec![JapaneseToken {
            surface: text.to_owned(),
            hiragana: String::new(),
            romaji: String::new(),
        }];
    }
    let Some(dictionary) = dictionary() else {
        return vec![JapaneseToken {
            surface: text.to_owned(),
            hiragana: String::new(),
            romaji: String::new(),
        }];
    };
    let segmenter = Segmenter::new(Mode::Normal, dictionary, None);
    let Ok(mut tokens) = segmenter.segment(Cow::Borrowed(text)) else {
        return vec![JapaneseToken {
            surface: text.to_owned(),
            hiragana: String::new(),
            romaji: String::new(),
        }];
    };
    let mut result = Vec::new();
    for token in &mut tokens {
        let surface = token.surface.to_string();
        let details = token.details();
        let dict_reading = details
            .get(7)
            .copied()
            .filter(|reading| *reading != "*")
            .unwrap_or("");

        // Fall back to direct kana conversion when IPADIC lacks a dictionary reading for kana.
        let hiragana = if !dict_reading.is_empty() {
            dict_reading.to_hiragana()
        } else if !has_kanji(&surface) && has_kana(&surface) {
            surface.to_hiragana()
        } else {
            String::new()
        };

        let romaji = if details.first().copied() == Some("助詞") {
            match surface.as_str() {
                "は" => "wa".to_owned(),
                "へ" => "e".to_owned(),
                "を" => "o".to_owned(),
                _ => kana_to_romaji(&hiragana),
            }
        } else if !dict_reading.is_empty() {
            kana_to_romaji(dict_reading)
        } else if !has_kanji(&surface) && has_kana(&surface) {
            kana_to_romaji(&surface)
        } else {
            String::new()
        };

        result.push(JapaneseToken {
            surface,
            hiragana,
            romaji,
        });
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compound_kanji_remains_a_single_word() {
        let tokens = annotate("午前に会う");
        assert!(tokens.iter().any(|token| token.surface == "午前" && token.hiragana == "ごぜん"));
    }

    #[test]
    fn furigana_and_word_tokens_separate_each_script() {
        let line = "あんたは酔っ払うと";
        let tokens = annotate(line);
        let summary: Vec<(&str, Option<&str>, &str)> = tokens
            .iter()
            .map(|token| {
                (
                    token.surface.as_str(),
                    token.furigana(),
                    token.romaji.as_str(),
                )
            })
            .collect();
        assert_eq!(
            summary,
            vec![
                ("あんた", None, "anta"),
                ("は", None, "wa"),
                ("酔っ払う", Some("よっぱらう"), "yopparau"),
                ("と", None, "to"),
            ]
        );
    }

    #[test]
    fn mora_mode_splits_hiragana_katakana_and_kanji_reading() {
        let tokens = annotate("あんたは酔っ払うと");
        let morae = to_mora_tokens(&tokens);
        let pairs: Vec<(&str, &str)> = morae
            .iter()
            .map(|t| (t.surface.as_str(), t.romaji.as_str()))
            .collect();
        assert_eq!(
            pairs,
            vec![
                ("あ", "a"),
                ("ん", "n"),
                ("た", "ta"),
                ("は", "wa"),
                ("酔っ払う", "yo·ppa·ra·u"),
                ("と", "to"),
            ]
        );
        assert_eq!(
            morae[4].spaced_furigana().as_deref(),
            Some("よ っ ぱ ら う")
        );
    }

    #[test]
    fn katakana_fallback_and_digraph_morae_preserve_romaji() {
        let tokens = annotate("メロディ");
        let morae = to_mora_tokens(&tokens);
        let pairs: Vec<(&str, &str)> = morae
            .iter()
            .map(|t| (t.surface.as_str(), t.romaji.as_str()))
            .collect();
        assert_eq!(pairs, vec![("メ", "me"), ("ロ", "ro"), ("ディ", "di")]);
    }

    #[test]
    fn formats_next_line_romaji_preview_in_word_and_mora_modes() {
        let line = "あんたは酔っ払うと";
        let tokens = annotate(line);
        assert_eq!(
            format_romaji_preview(line, &tokens, false),
            "anta wa yopparau to"
        );
        assert_eq!(
            format_romaji_preview(line, &tokens, true),
            "a·n·ta wa yo·ppa·ra·u to"
        );
        assert_eq!(format_romaji_preview("Hello world", &annotate("Hello world"), false), "");
    }

    #[test]
    fn skips_romaji_for_non_japanese_lines() {
        let tokens = annotate("Hello world");
        assert_eq!(tokens.len(), 1);
        assert!(tokens[0].furigana().is_none());
        assert_eq!(tokens[0].romaji, "");
    }
}
