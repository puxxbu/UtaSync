use serde::{Deserialize, Serialize};
use std::{fs, io, time::{SystemTime, UNIX_EPOCH}};
use crate::settings::{write_atomic, Settings};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct StudyContext {
    pub line: String,
    pub title: String,
    pub artist: String,
    pub timestamp_ms: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StudyEntry {
    pub text: String,
    pub reading: String,
    pub kind: String,
    pub saved_at: u64,
    pub contexts: Vec<StudyContext>,
}

pub fn load() -> io::Result<Vec<StudyEntry>> {
    let path = Settings::app_dir()?.join("study.json");
    match fs::read(path) {
        Ok(data) => serde_json::from_slice(&data).map_err(io::Error::other),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

pub fn save_entry(text: String, reading: String, kind: &str, context: StudyContext) -> io::Result<()> {
    let mut entries = load()?;
    if let Some(entry) = entries.iter_mut().find(|entry| entry.text == text && entry.reading == reading && entry.kind == kind) {
        if !entry.contexts.contains(&context) {
            entry.contexts.push(context);
        }
    } else {
        entries.push(StudyEntry {
            text, reading, kind: kind.into(),
            saved_at: SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs(),
            contexts: vec![context],
        });
    }
    let data = serde_json::to_vec_pretty(&entries).map_err(io::Error::other)?;
    write_atomic(&Settings::app_dir()?.join("study.json"), &data)
}
