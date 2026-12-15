use std::time::{SystemTime, UNIX_EPOCH};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as SessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};

#[derive(Clone, Debug)]
pub struct MediaSession {
    pub id: String,
    pub source: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub subtitle: String,
    pub genres: Vec<String>,
    pub track_number: Option<i32>,
    pub album_track_count: Option<i32>,
    pub position_ms: Option<u64>,
    pub duration_ms: Option<u64>,
    pub playback_rate: f64,
    pub playing: bool,
}

#[derive(Clone, Debug, Default)]
pub struct MediaState {
    pub sessions: Vec<MediaSession>,
    pub selected: Option<usize>,
}

pub struct MediaMonitor {
    manager: SessionManager,
    known_sessions: Vec<(Session, String)>,
    next_id: u64,
    previous: Option<String>,
}

impl MediaMonitor {
    pub fn new() -> Result<Self, String> {
        let manager = SessionManager::RequestAsync()
            .and_then(|request| request.join())
            .map_err(|error| error.to_string())?;
        Ok(Self {
            manager,
            known_sessions: Vec::new(),
            next_id: 0,
            previous: None,
        })
    }

    pub fn snapshot(&mut self, preferred: Option<&str>) -> Result<MediaState, String> {
        let windows_sessions: Vec<Session> = self
            .manager
            .GetSessions()
            .map_err(|error| error.to_string())?
            .into_iter()
            .collect();
        let current = self.manager.GetCurrentSession().ok();
        self.known_sessions
            .retain(|(known, _)| windows_sessions.contains(known));

        let mut sessions = Vec::new();
        let mut current_index = None;
        for session in windows_sessions {
            let id = if let Some((_, id)) = self
                .known_sessions
                .iter()
                .find(|(known, _)| known == &session)
            {
                id.clone()
            } else {
                self.next_id += 1;
                let id = format!("session-{}", self.next_id);
                self.known_sessions.push((session.clone(), id.clone()));
                id
            };
            let Ok(properties) = session
                .TryGetMediaPropertiesAsync()
                .and_then(|operation| operation.join())
            else {
                continue;
            };
            let source = session
                .SourceAppUserModelId()
                .map(|value| value.to_string())
                .unwrap_or_default();
            let playback = session.GetPlaybackInfo().ok();
            let playing = playback
                .as_ref()
                .and_then(|info| info.PlaybackStatus().ok())
                == Some(PlaybackStatus::Playing);
            let playback_rate = playback
                .as_ref()
                .and_then(|info| info.PlaybackRate().ok())
                .and_then(|rate| rate.Value().ok())
                .filter(|rate| rate.is_finite() && *rate > 0.0)
                .unwrap_or(1.0);
            let timeline = session.GetTimelineProperties().ok();
            let position_ms = timeline.as_ref().and_then(|timeline| {
                let position = timeline.Position().ok()?.Duration;
                let start = timeline.StartTime().map(|time| time.Duration).unwrap_or(0);
                let mut elapsed_ms = (position.saturating_sub(start) / 10_000).max(0) as u64;
                if playing {
                    if let (Ok(updated), Ok(now)) = (
                        timeline.LastUpdatedTime(),
                        SystemTime::now().duration_since(UNIX_EPOCH),
                    ) {
                        // WinRT timestamps use 100 ns ticks since 1601-01-01.
                        let now_ticks = now.as_nanos() / 100 + 116_444_736_000_000_000u128;
                        if updated.UniversalTime > 0 {
                            let age_ms =
                                now_ticks.saturating_sub(updated.UniversalTime as u128) / 10_000;
                            let advance =
                                (age_ms as f64 * playback_rate).min(u64::MAX as f64) as u64;
                            elapsed_ms = elapsed_ms.saturating_add(advance);
                        }
                    }
                }
                if let Ok(end) = timeline.EndTime() {
                    let duration_ms = (end.Duration.saturating_sub(start) / 10_000).max(0) as u64;
                    if duration_ms > 0 {
                        elapsed_ms = elapsed_ms.min(duration_ms);
                    }
                }
                Some(elapsed_ms)
            });
            let duration_ms = timeline.as_ref().and_then(|timeline| {
                let start = timeline.StartTime().ok()?.Duration;
                let end = timeline.EndTime().ok()?.Duration;
                u64::try_from((end - start) / 10_000)
                    .ok()
                    .filter(|duration| *duration > 0)
            });
            let genres = properties
                .Genres()
                .ok()
                .map(|genres| genres.into_iter().map(|genre| genre.to_string()).collect())
                .unwrap_or_default();
            if current.as_ref() == Some(&session) {
                current_index = Some(sessions.len());
            }
            sessions.push(MediaSession {
                id,
                source,
                title: properties
                    .Title()
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                artist: properties
                    .Artist()
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                album: properties
                    .AlbumTitle()
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                album_artist: properties
                    .AlbumArtist()
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                subtitle: properties
                    .Subtitle()
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                genres,
                track_number: properties.TrackNumber().ok().filter(|value| *value > 0),
                album_track_count: properties.AlbumTrackCount().ok().filter(|value| *value > 0),
                position_ms,
                duration_ms,
                playback_rate,
                playing,
            });
        }

        let find_id = |id: &str| sessions.iter().position(|session| session.id == id);
        let selected = preferred
            .and_then(find_id)
            .or_else(|| current_index.filter(|index| sessions[*index].playing))
            .or_else(|| {
                self.previous
                    .as_deref()
                    .and_then(find_id)
                    .filter(|index| sessions[*index].playing)
            })
            .or_else(|| sessions.iter().position(|session| session.playing))
            .or(current_index)
            .or_else(|| self.previous.as_deref().and_then(find_id))
            .or_else(|| (!sessions.is_empty()).then_some(0));
        self.previous = selected.map(|index| sessions[index].id.clone());
        Ok(MediaState { sessions, selected })
    }
}
