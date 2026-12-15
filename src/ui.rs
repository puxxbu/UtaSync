use crate::{
    japanese,
    lyrics::{self, LyricDocument, LyricsCache},
    media::{MediaMonitor, MediaState},
    settings::{LyricCardStyle, RomajiMode, Settings},
};
use gpui::{
    Animation, AnimationExt, Context, FontWeight, KeyBinding, MouseButton, Rgba, Window,
    WindowControlArea, actions, div, ease_out_quint, prelude::*, px, rgb, rgba,
};
use std::{
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant},
};

actions!(media_view, [Tab, TabPrev, CloseMenu]);

type LookupResult = (u64, String, Option<String>, Result<Option<LyricDocument>, String>);

const BG_BASE: u32 = 0x121212;
const BG_SURFACE: u32 = 0x181818;
const BG_PILL: u32 = 0x2A2A2A;
const BG_PILL_HOVER: u32 = 0x363636;
const BG_PANEL: u32 = 0x202020;
const ACCENT_GREEN: u32 = 0x1ED760;
const TEXT_PRIMARY: u32 = 0xFFFFFF;
const TEXT_SECONDARY: u32 = 0xB3B3B3;
const TEXT_NEAR_WHITE: u32 = 0xD4D4D4;
const TEXT_ERROR: u32 = 0xF3727F;

struct LyricPalette {
    card_bg: Rgba,
    card_border: Option<Rgba>,
    furigana: u32,
    show_shadow: bool,
}

fn lyric_palette(style: LyricCardStyle, card_opacity: f32) -> LyricPalette {
    let alpha = card_opacity.clamp(0.0, 1.0);
    match style {
        LyricCardStyle::Wine => LyricPalette {
            card_bg: rgb(0x3B1720).alpha(alpha),
            card_border: None,
            furigana: 0xE0869A,
            show_shadow: alpha >= 0.05,
        },
        LyricCardStyle::Dark => LyricPalette {
            card_bg: rgb(0x1E1E1E).alpha(alpha),
            card_border: (alpha >= 0.05).then(|| rgba(0xFFFFFF12)),
            furigana: 0x1ED760,
            show_shadow: alpha >= 0.05,
        },
        LyricCardStyle::Midnight => LyricPalette {
            card_bg: rgb(0x17223B).alpha(alpha),
            card_border: None,
            furigana: 0x8FB8FF,
            show_shadow: alpha >= 0.05,
        },
        LyricCardStyle::Clear => LyricPalette {
            card_bg: rgb(0xFFFFFF).alpha(alpha * 0.12),
            card_border: (alpha >= 0.05).then(|| rgb(0xFFFFFF).alpha(alpha * 0.18)),
            furigana: 0xE0869A,
            show_shadow: false,
        },
    }
}

pub struct MediaView {
    media_rx: Receiver<Result<MediaState, String>>,
    preferred_tx: Sender<Option<String>>,
    result_tx: Sender<LookupResult>,
    result_rx: Receiver<LookupResult>,
    media: MediaState,
    media_received_at: Option<Instant>,
    key: String,
    lyrics: Option<LyricDocument>,
    status: String,
    selected: Option<String>,
    offset: i64,
    show_hiragana: bool,
    show_romaji: bool,
    settings_open: bool,
    source_open: bool,
    pinned: bool,
    imported: bool,
    generation: u64,
    last_line_key: (u64, Option<usize>),
    line_anim_seq: u64,
    settings: Settings,
    settings_rx: Receiver<(Settings, LyricsCache)>,
    save_tx: Sender<Settings>,
    cache: LyricsCache,
    cache_save_tx: Sender<LyricsCache>,
    track_key: String,
    restore_pin: bool,
    focus_handle: gpui::FocusHandle,
    study_open: bool,
    study_select: bool,
    study_items: Vec<crate::study::StudyEntry>,
    study_tokens: Vec<japanese::JapaneseToken>,
    study_context: Option<crate::study::StudyContext>,
    pointer_inside: bool,
    pointer_left_at: Option<Instant>,
    border_hidden: Option<bool>,
    original_style: Option<isize>,
}

impl MediaView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.bind_keys([
            KeyBinding::new("tab", Tab, None),
            KeyBinding::new("shift-tab", TabPrev, None),
            KeyBinding::new("escape", CloseMenu, None),
        ]);
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        let (media_tx, media_rx) = mpsc::channel();
        let (preferred_tx, preferred_rx) = mpsc::channel::<Option<String>>();
        std::thread::spawn(move || {
            let mut preferred = None;
            let mut monitor = None;
            loop {
                while let Ok(value) = preferred_rx.try_recv() {
                    preferred = value;
                }
                if monitor.is_none() {
                    monitor = MediaMonitor::new().ok();
                }
                let value = match &mut monitor {
                    Some(monitor) => monitor.snapshot(preferred.as_deref()),
                    None => Err("Windows media is unavailable".into()),
                };
                if media_tx.send(value).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        });
        let (result_tx, result_rx) = mpsc::channel();
        let (settings_tx, settings_rx) = mpsc::channel();
        let (save_tx, save_rx) = mpsc::channel::<Settings>();
        let (cache_save_tx, cache_save_rx) = mpsc::channel::<LyricsCache>();
        std::thread::spawn(move || {
            let settings = Settings::load().unwrap_or_default();
            let cache = LyricsCache::load();
            let _ = settings_tx.send((settings, cache));
            while let Ok(settings) = save_rx.recv() {
                let _ = settings.save();
            }
        });
        std::thread::spawn(move || {
            while let Ok(cache) = cache_save_rx.recv() {
                let _ = cache.save();
            }
        });
        cx.spawn(async move |this, cx| {
            let mut fast_tick = false;
            loop {
                let wait_ms = if fast_tick { 33 } else { 250 };
                cx.background_executor()
                    .timer(Duration::from_millis(wait_ms))
                    .await;
                if this
                    .update(cx, |view, cx| {
                        view.refresh();
                        fast_tick = view.is_actively_playing();
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Self {
            media_rx,
            preferred_tx,
            result_tx,
            result_rx,
            media: MediaState::default(),
            media_received_at: None,
            key: String::new(),
            lyrics: None,
            status: "Play music to display lyrics.".into(),
            selected: None,
            offset: 0,
            show_hiragana: true,
            show_romaji: true,
            settings_open: false,
            source_open: false,
            pinned: false,
            imported: false,
            generation: 0,
            last_line_key: (0, None),
            line_anim_seq: 0,
            settings: Settings::default(),
            settings_rx,
            save_tx,
            cache: LyricsCache::default(),
            cache_save_tx,
            track_key: String::new(),
            restore_pin: false,
            focus_handle,
            study_open: false,
            study_select: false,
            study_items: Vec::new(),
            study_tokens: Vec::new(),
            study_context: None,
            pointer_inside: false,
            pointer_left_at: Some(Instant::now()),
            border_hidden: None,
            original_style: None,
        }
    }

    fn is_actively_playing(&self) -> bool {
        let synced = self
            .lyrics
            .as_ref()
            .is_some_and(|doc| doc.synced && !doc.instrumental);
        synced
            && self
                .media
                .selected
                .and_then(|i| self.media.sessions.get(i))
                .is_some_and(|session| session.playing)
    }

    fn save_settings(&self) {
        let _ = self.save_tx.send(self.settings.clone());
    }

    fn save_cache(&self) {
        let _ = self.cache_save_tx.send(self.cache.clone());
    }

    fn toggle_pin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match crate::window::set_always_on_top(window, !self.pinned) {
            Ok(()) => self.pinned = !self.pinned,
            Err(error) => self.status = error,
        };
        self.settings.always_on_top = self.pinned;
        self.save_settings();
        cx.notify();
    }

    fn select_source(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        self.selected = id.clone();
        let _ = self.preferred_tx.send(id);
        self.source_open = false;
        cx.notify();
    }

    fn toggle_hiragana(&mut self, cx: &mut Context<Self>) {
        self.show_hiragana = !self.show_hiragana;
        self.settings.show_hiragana = self.show_hiragana;
        self.save_settings();
        cx.notify();
    }

    fn toggle_romaji(&mut self, cx: &mut Context<Self>) {
        self.show_romaji = !self.show_romaji;
        self.settings.show_romaji = self.show_romaji;
        self.save_settings();
        cx.notify();
    }

    fn toggle_karaoke_animation(&mut self, cx: &mut Context<Self>) {
        self.settings.karaoke_animation = !self.settings.karaoke_animation;
        self.save_settings();
        cx.notify();
    }

    fn set_romaji_mode(&mut self, mode: RomajiMode, cx: &mut Context<Self>) {
        if self.settings.romaji_mode != mode {
            self.settings.romaji_mode = mode;
            self.save_settings();
            cx.notify();
        }
    }

    fn set_lyric_style(&mut self, style: LyricCardStyle, cx: &mut Context<Self>) {
        if self.settings.lyric_style != style {
            self.settings.lyric_style = style;
            self.save_settings();
            cx.notify();
        }
    }

    fn toggle_online(&mut self, cx: &mut Context<Self>) {
        self.settings.online_enabled = !self.settings.online_enabled;
        self.save_settings();
        self.key.clear();
        cx.notify();
    }

    fn adjust_offset(&mut self, delta: i64, cx: &mut Context<Self>) {
        self.offset += delta;
        self.settings
            .offsets
            .insert(self.track_key.clone(), self.offset);
        self.save_settings();
        cx.notify();
    }

    fn adjust_font_size(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.settings.font_size = (self.settings.font_size + delta).clamp(20.0, 44.0);
        self.save_settings();
        cx.notify();
    }

    fn adjust_bg_opacity(&mut self, delta: f32, cx: &mut Context<Self>) {
        let next = ((self.settings.bg_opacity + delta) * 100.0).round() / 100.0;
        self.settings.bg_opacity = next.clamp(0.0, 1.0);
        self.save_settings();
        cx.notify();
    }

    fn adjust_card_opacity(&mut self, delta: f32, cx: &mut Context<Self>) {
        let next = ((self.settings.card_opacity + delta) * 100.0).round() / 100.0;
        self.settings.card_opacity = next.clamp(0.0, 1.0);
        self.save_settings();
        cx.notify();
    }

    fn reload_current_lyrics(&mut self, cx: &mut Context<Self>) {
        if !self.track_key.is_empty() {
            if self.cache.remove(&self.track_key) {
                self.save_cache();
            }
            self.settings.imports.remove(&self.track_key);
            self.save_settings();
            self.imported = false;
            self.key.clear();
            self.settings_open = false;
            cx.notify();
        }
    }

    fn clear_all_cache(&mut self, cx: &mut Context<Self>) {
        let removed = self.cache.clear();
        self.save_cache();
        self.settings_open = false;
        if removed == 0 {
            self.status = "Lyrics cache is already empty.".into();
        } else {
            self.status = format!("Cache cleared ({removed} songs).");
            if !self.imported && !self.track_key.is_empty() {
                self.key.clear();
            }
        }
        cx.notify();
    }

    fn open_import_dialog(&self) {
        let tx = self.result_tx.clone();
        let generation = self.generation;
        let track_key = self.track_key.clone();
        std::thread::spawn(move || {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Lyrics", &["lrc"])
                .pick_file()
            {
                match std::fs::read_to_string(path) {
                    Ok(text) => {
                        let document = lyrics::parse_lrc(&text);
                        let _ = tx.send((generation, track_key, Some(text), Ok(Some(document))));
                    }
                    Err(error) => {
                        let _ = tx.send((generation, track_key, None, Err(error.to_string())));
                    }
                }
            }
        });
    }

    fn refresh(&mut self) {
        if let Ok((settings, cache)) = self.settings_rx.try_recv() {
            self.show_romaji = settings.show_romaji;
            self.show_hiragana = settings.show_hiragana;
            self.restore_pin = settings.always_on_top;
            self.settings = settings;
            self.cache = cache;
            self.key.clear();
        }
        while let Ok(result) = self.media_rx.try_recv() {
            match result {
                Ok(state) => {
                    self.media_received_at = Some(Instant::now());
                    if self
                        .selected
                        .as_ref()
                        .is_some_and(|id| !state.sessions.iter().any(|session| &session.id == id))
                    {
                        self.selected = None;
                        let _ = self.preferred_tx.send(None);
                    }
                    let session = state.selected.and_then(|i| state.sessions.get(i));
                    let key = session
                        .map(|s| {
                            format!(
                                "{}\u{1f}{}\u{1f}{}\u{1f}{}",
                                s.id, s.title, s.artist, s.album
                            )
                        })
                        .unwrap_or_default();
                    if key != self.key {
                        self.key = key.clone();
                        self.lyrics = None;
                        self.offset = 0;
                        self.imported = false;
                        self.generation = self.generation.wrapping_add(1);
                        self.last_line_key = (self.generation, None);
                        self.track_key = session
                            .map(|s| Settings::track(&s.title, &s.artist, &s.album))
                            .unwrap_or_default();
                        self.offset = *self.settings.offsets.get(&self.track_key).unwrap_or(&0);
                        if let Some(session) = session.filter(|s| !s.title.is_empty()) {
                            if let Some(text) = self.settings.imports.get(&self.track_key) {
                                let doc = lyrics::parse_lrc(text);
                                self.lyrics = Some(doc);
                                self.imported = true;
                                self.status = "Local lyrics".into();
                                self.media = state;
                                continue;
                            }
                            if let Some(cached) = self.cache.get_mut(&self.track_key) {
                                let updated = cached.ensure_annotated();
                                let doc = cached.clone();
                                if updated {
                                    self.save_cache();
                                }
                                self.status = status_label(&doc, true);
                                self.lyrics = Some(doc);
                                self.media = state;
                                continue;
                            }
                            if !self.settings.online_enabled {
                                self.status = "Online search is off.".into();
                                self.media = state;
                                continue;
                            }
                            self.status = "Searching for lyrics…".into();
                            let session = session.clone();
                            let tx = self.result_tx.clone();
                            let generation = self.generation;
                            let track_key = self.track_key.clone();
                            std::thread::spawn(move || {
                                let query = crate::providers::TrackQuery {
                                    title: session.title,
                                    artist: session.artist,
                                    album: session.album,
                                    duration_secs: session
                                        .duration_ms
                                        .map(|ms| ms as f64 / 1000.0),
                                    genres: session.genres,
                                };
                                let result = lyrics::lookup(&query);
                                let _ = tx.send((generation, track_key, None, result));
                            });
                        } else {
                            self.status = "Play music to display lyrics.".into();
                        }
                    }
                    self.media = state;
                }
                Err(error) => {
                    self.status = error;
                }
            }
        }
        while let Ok((generation, track_key, raw_import, result)) = self.result_rx.try_recv() {
            let imported = raw_import.is_some();
            if !imported
                && let Ok(Some(document)) = &result
                && !track_key.is_empty()
            {
                self.cache.insert(track_key.clone(), document.clone());
                self.save_cache();
            }
            if generation != self.generation || (self.imported && !imported) {
                continue;
            }
            if imported {
                self.imported = true;
                if let Some(text) = raw_import {
                    self.settings.imports.insert(self.track_key.clone(), text);
                    self.save_settings();
                }
            }
            match result {
                Ok(Some(document)) => {
                    self.status = status_label(&document, false);
                    self.lyrics = Some(document);
                }
                Ok(None) => self.status = "Lyrics not found. Import an .lrc file in Settings.".into(),
                Err(_) => {
                    self.status = "Failed to load lyrics. Try Reload or import an .lrc file.".into()
                }
            }
        }
    }
}

fn status_label(document: &LyricDocument, from_cache: bool) -> String {
    if document.instrumental {
        return "Instrumental track.".into();
    }
    let base = if document.synced {
        "Synced"
    } else {
        "Unsynced"
    };
    if from_cache {
        format!("{base} (cache)")
    } else if !document.source.is_empty() {
        format!("{base} ({})", document.source)
    } else {
        base.into()
    }
}

fn friendly_source(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("spotify") {
        "Spotify".into()
    } else if lower.contains("msedge") {
        "Edge".into()
    } else if lower.contains("chrome") {
        "Chrome".into()
    } else if lower.contains("firefox") {
        "Firefox".into()
    } else if lower.contains("vlc") {
        "VLC".into()
    } else if lower.contains("foobar") {
        "foobar2000".into()
    } else if lower.contains("musicbee") {
        "MusicBee".into()
    } else if raw.is_empty() {
        "Automatic".into()
    } else {
        let base = raw.rsplit('!').next().unwrap_or(raw);
        base.strip_suffix(".exe").unwrap_or(base).to_owned()
    }
}

fn clock(ms: u64) -> String {
    let seconds = ms / 1000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn ghost_pill<F>(
    id: impl Into<gpui::ElementId>,
    active: bool,
    open: bool,
    cx: &mut Context<MediaView>,
    on_activate: F,
) -> gpui::Stateful<gpui::Div>
where
    F: Fn(&mut MediaView, &mut Window, &mut Context<MediaView>) + Clone + 'static,
{
    let on_key = on_activate.clone();
    div()
        .id(id)
        .focusable()
        .tab_stop(true)
        .role(gpui::Role::Button)
        .cursor_pointer()
        .rounded_full()
        .px_2p5()
        .py_1()
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .bg(if active {
            rgb(ACCENT_GREEN)
        } else if open {
            rgba(0xFFFFFF22)
        } else {
            rgba(0x00000000)
        })
        .text_color(rgb(if active {
            0x000000
        } else if open {
            TEXT_PRIMARY
        } else {
            TEXT_SECONDARY
        }))
        .hover(move |style| {
            if active {
                style
            } else {
                style.bg(rgba(0xFFFFFF18)).text_color(rgb(TEXT_PRIMARY))
            }
        })
        .on_key_down(
            cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                if event.keystroke.key == "enter" || event.keystroke.key == "space" {
                    on_key(this, window, cx);
                }
            }),
        )
        .on_click(cx.listener(move |this, _, window, cx| {
            on_activate(this, window, cx);
        }))
}

fn setting_pill<F>(
    id: impl Into<gpui::ElementId>,
    active: bool,
    cx: &mut Context<MediaView>,
    on_activate: F,
) -> gpui::Stateful<gpui::Div>
where
    F: Fn(&mut MediaView, &mut Window, &mut Context<MediaView>) + Clone + 'static,
{
    let on_key = on_activate.clone();
    div()
        .id(id)
        .focusable()
        .tab_stop(true)
        .role(gpui::Role::Button)
        .cursor_pointer()
        .rounded_full()
        .px_3()
        .py_1()
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .bg(rgb(if active { ACCENT_GREEN } else { BG_PILL }))
        .text_color(rgb(if active { 0x000000 } else { TEXT_PRIMARY }))
        .hover(move |style| {
            if active {
                style
            } else {
                style.bg(rgb(BG_PILL_HOVER))
            }
        })
        .on_key_down(
            cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                if event.keystroke.key == "enter" || event.keystroke.key == "space" {
                    on_key(this, window, cx);
                }
            }),
        )
        .on_click(cx.listener(move |this, _, window, cx| {
            on_activate(this, window, cx);
        }))
}

fn interactive_row<F>(
    id: impl Into<gpui::ElementId>,
    active: bool,
    cx: &mut Context<MediaView>,
    on_activate: F,
) -> gpui::Stateful<gpui::Div>
where
    F: Fn(&mut MediaView, &mut Window, &mut Context<MediaView>) + Clone + 'static,
{
    let on_key = on_activate.clone();
    div()
        .id(id)
        .focusable()
        .tab_stop(true)
        .role(gpui::Role::Button)
        .cursor_pointer()
        .rounded(px(8.0))
        .px_3()
        .py_1p5()
        .text_size(px(12.0))
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .font_weight(if active {
            FontWeight::BOLD
        } else {
            FontWeight::NORMAL
        })
        .bg(rgb(if active { BG_PILL } else { BG_PANEL }))
        .text_color(rgb(if active {
            TEXT_PRIMARY
        } else {
            TEXT_NEAR_WHITE
        }))
        .hover(|style| style.bg(rgb(BG_PILL_HOVER)))
        .on_key_down(
            cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                if event.keystroke.key == "enter" || event.keystroke.key == "space" {
                    on_key(this, window, cx);
                }
            }),
        )
        .on_click(cx.listener(move |this, _, window, cx| {
            on_activate(this, window, cx);
        }))
}

fn group_title(label: &'static str) -> gpui::Div {
    div()
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT_SECONDARY))
        .child(label)
}

#[allow(clippy::too_many_arguments)]
fn render_token_row(
    line_text: &str,
    tokens: &[japanese::JapaneseToken],
    romaji_mode: RomajiMode,
    show_hiragana: bool,
    show_romaji: bool,
    main_size: f32,
    furigana_color: u32,
    centered: bool,
) -> gpui::Div {
    let furigana_size = (main_size * 0.44).clamp(9.5, 15.0);
    let romaji_size = (main_size * 0.45).clamp(10.0, 15.0);
    let romaji_slot_h = (romaji_size * 1.35).ceil();
    let line_has_japanese = japanese::has_japanese(line_text);
    let display_tokens = match romaji_mode {
        RomajiMode::Word => tokens.to_vec(),
        RomajiMode::Mora => japanese::to_mora_tokens(tokens),
    };
    let token_gap = match romaji_mode {
        RomajiMode::Word => (main_size * 0.34).clamp(6.0, 11.0),
        RomajiMode::Mora => (main_size * 0.24).clamp(4.0, 7.5),
    };
    let show_token_romaji = show_romaji && line_has_japanese;

    let mut row = div()
        .relative()
        .flex()
        .flex_wrap()
        .items_end()
        .gap_x(px(token_gap))
        .gap_y(px(if centered { 12.0 } else { 8.0 }));
    row = if centered {
        row.justify_center()
    } else {
        row.justify_start()
    };

    for token in display_tokens {
        let furigana = if show_hiragana {
            match romaji_mode {
                RomajiMode::Word => token.furigana().map(str::to_owned),
                RomajiMode::Mora => token.spaced_furigana(),
            }
        } else {
            None
        };
        let romaji_text = if show_token_romaji {
            token.romaji
        } else {
            String::new()
        };
        row = row.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .when_some(furigana, |col, reading| {
                    col.child(
                        div()
                            .mb(px(2.0))
                            .text_size(px(furigana_size))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(gpui::relative(1.2))
                            .text_color(rgb(furigana_color))
                            .child(reading),
                    )
                })
                .child(
                    div()
                        .text_size(px(main_size))
                        .font_weight(FontWeight::BOLD)
                        .line_height(gpui::relative(1.2))
                        .text_color(rgb(TEXT_PRIMARY))
                        .child(token.surface),
                )
                .when(show_token_romaji, |col| {
                    col.child(
                        div()
                            .mt(px(4.0))
                            .h(px(romaji_slot_h))
                            .text_size(px(romaji_size))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(gpui::relative(1.2))
                            .text_color(rgba(0xFFFFFFAD))
                            .child(romaji_text),
                    )
                }),
        );
    }
    row
}

impl Render for MediaView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.restore_pin {
            self.restore_pin = false;
            if crate::window::set_always_on_top(window, true).is_ok() {
                self.pinned = true;
            }
        }
        let session = self.media.selected.and_then(|i| self.media.sessions.get(i));
        let title = session
            .map(|s| s.title.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Media Presence".into());
        let artist = session
            .map(|s| s.artist.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_default();
        let source_label = format!(
            "{} ▾",
            session
                .map(|s| friendly_source(&s.source))
                .unwrap_or_else(|| "Automatic".into())
        );
        let playing = session.is_some_and(|s| s.playing);
        let duration = session.and_then(|s| s.duration_ms);
        let raw_position = session.and_then(|s| s.position_ms);
        let position = match raw_position {
            Some(base) => {
                let elapsed = if playing {
                    self.media_received_at
                        .map(|t| t.elapsed().as_millis() as u64)
                        .unwrap_or(0)
                        .min(1000)
                } else {
                    0
                };
                let estimated = base.saturating_add(elapsed);
                match duration {
                    Some(d) if d > 0 => estimated.min(d),
                    _ => estimated,
                }
            }
            None => 0,
        };

        let reading_mode = self
            .lyrics
            .as_ref()
            .is_some_and(|doc| !doc.instrumental && (!doc.synced || raw_position.is_none()));
        let reading_lines: Vec<(String, Vec<japanese::JapaneseToken>)> = if reading_mode {
            self.lyrics
                .as_ref()
                .map(|doc| {
                    doc.lines
                        .iter()
                        .map(|line| (line.text.clone(), line.tokens.clone()))
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };

        let mut active_index: Option<usize> = None;
        let mut prev_text = String::new();
        let mut active_text = String::new();
        let mut active_tokens: Vec<japanese::JapaneseToken> = Vec::new();
        let mut next_text = String::new();
        let mut next_tokens: Vec<japanese::JapaneseToken> = Vec::new();
        let mut next_anticipation: f32 = 0.0;
        let mut instrumental_gap = false;

        if let Some(doc) = &self.lyrics
            && !doc.instrumental
        {
            let (current, upcoming) = if doc.synced && raw_position.is_some() {
                lyrics::display_indices(doc, position as i64, self.offset)
            } else {
                (Some(0), Some(1))
            };
            instrumental_gap = doc.synced && raw_position.is_some() && current.is_none();
            if let Some(next) = upcoming.and_then(|index| doc.lines.get(index)) {
                next_text = next.text.clone();
                next_tokens = next.tokens.clone();
            }
            if let Some((index, line)) = current.and_then(|i| doc.lines.get(i).map(|line| (i, line))) {
                active_index = Some(index);
                active_text = line.text.clone();
                active_tokens = line.tokens.clone();
                if index > 0 {
                    prev_text = doc
                        .lines
                        .get(index - 1)
                        .map(|l| l.text.clone())
                        .unwrap_or_default();
                }
                let next_line = upcoming.and_then(|i| doc.lines.get(i));

                if doc.synced && raw_position.is_some() {
                    let adjusted = (position as i64).saturating_add(self.offset);
                    if let Some(next_start) = next_line.and_then(|l| l.time_ms) {
                        let remaining = next_start - adjusted;
                        if (0..=650).contains(&remaining) {
                            next_anticipation = 1.0 - (remaining as f32 / 650.0);
                        }
                    }
                }
            }
        }

        let current_line_key = (self.generation, active_index);
        if current_line_key != self.last_line_key {
            self.last_line_key = current_line_key;
            self.line_anim_seq = self.line_anim_seq.wrapping_add(1);
        }
        let anim_seq = self.line_anim_seq;
        let animate = self.settings.karaoke_animation;

        let bg_opacity = self.settings.bg_opacity.clamp(0.0, 1.0);
        let card_opacity = self.settings.card_opacity.clamp(0.0, 1.0);
        let palette = lyric_palette(self.settings.lyric_style, card_opacity);

        let main_size = self.settings.font_size.clamp(20.0, 44.0);
        let romaji_mode = self.settings.romaji_mode;
        let next_romaji = if self.show_romaji && !next_text.is_empty() {
            japanese::format_romaji_preview(
                &next_text,
                &next_tokens,
                romaji_mode == RomajiMode::Mora,
            )
        } else {
            String::new()
        };

        let words = render_token_row(
            &active_text,
            &active_tokens,
            romaji_mode,
            self.show_hiragana,
            self.show_romaji,
            main_size,
            palette.furigana,
            true,
        );

        let study_tokens = active_tokens.clone();
        let study_context = crate::study::StudyContext {
            line: active_text.clone(),
            title: session.map(|s| s.title.clone()).unwrap_or_default(),
            artist: session.map(|s| s.artist.clone()).unwrap_or_default(),
            timestamp_ms: active_index.and_then(|i| self.lyrics.as_ref()?.lines.get(i)?.time_ms),
        };

        let is_error = self.status.contains("Failed") || self.status.contains("unavailable");
        let popover_open = self.source_open || self.settings_open || self.study_open || self.study_select;
        let hide_controls = self.settings.auto_hide && !self.pointer_inside && !popover_open
            && self.pointer_left_at.is_some_and(|left| left.elapsed() >= Duration::from_secs(2));
        if self.border_hidden != Some(hide_controls) {
            if let Err(error) =
                crate::window::set_border_hidden(window, hide_controls, &mut self.original_style)
            {
                eprintln!("Could not update window border: {error}");
            }
            self.border_hidden = Some(hide_controls);
        }
        let next_alpha = (0.46 + next_anticipation * 0.36).clamp(0.46, 0.85);

        div()
            .id("media-view")
            .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.pointer_inside = *hovered;
                this.pointer_left_at = if *hovered { None } else { Some(Instant::now()) };
                cx.notify();
            }))
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|_, _: &Tab, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &TabPrev, window, cx| window.focus_prev(cx)))
            .on_action(cx.listener(|this, _: &CloseMenu, _, cx| {
                this.source_open = false;
                this.settings_open = false;
                this.study_open = false;
                this.study_select = false;
                cx.notify();
            }))
            .relative()
            .size_full()
            .rounded(px(14.0))
            .overflow_hidden()
            .when(!hide_controls && bg_opacity >= 0.05, |el| {
                el.border_1()
                    .border_color(rgb(0xFFFFFF).alpha((bg_opacity * 0.09).clamp(0.03, 0.09)))
            })
            .flex()
            .flex_col()
            .bg(rgb(BG_BASE).alpha(if hide_controls { 0.0 } else { bg_opacity }))
            .text_color(rgb(TEXT_PRIMARY))
            .when(!hide_controls, |el| el.child(
                div()
                    .h(px(44.0))
                    .pl_4()
                    .pr_3()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .id("titlebar-drag")
                            .window_control_area(WindowControlArea::Drag)
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .child(div().size(px(7.0)).rounded_full().flex_shrink_0().bg(rgb(
                                if playing { ACCENT_GREEN } else { 0x535353 },
                            )))
                            .child(
                                div()
                                    .flex()
                                    .items_baseline()
                                    .gap_2()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .truncate()
                                            .child(title),
                                    )
                                    .when(!artist.is_empty(), |row| {
                                        row.child(
                                            div()
                                                .text_size(px(12.0))
                                                .text_color(rgb(TEXT_SECONDARY))
                                                .truncate()
                                                .child(artist),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .flex_shrink_0()
                            .child(
                                ghost_pill(
                                    "source-menu",
                                    false,
                                    self.source_open,
                                    cx,
                                    |this, _, cx| {
                                        this.source_open = !this.source_open;
                                        this.settings_open = false;
                                        cx.notify();
                                    },
                                )
                                .child(source_label),
                            )
                            .child(
                                ghost_pill("study", false, self.study_open, cx, |this, _, cx| {
                                    match crate::study::load() {
                                        Ok(items) => { this.study_items = items; this.study_open = true; this.study_select = false; this.settings_open = false; this.source_open = false; }
                                        Err(error) => this.status = format!("Failed to load study list: {error}"),
                                    }
                                    cx.notify();
                                }).child("Study"),
                            )
                            .child(
                                ghost_pill("pin", self.pinned, false, cx, |this, window, cx| {
                                    this.toggle_pin(window, cx);
                                })
                                .child(if self.pinned { "Pinned" } else { "Pin" }),
                            )
                            .child(
                                ghost_pill(
                                    "settings",
                                    false,
                                    self.settings_open,
                                    cx,
                                    |this, _, cx| {
                                        this.settings_open = !this.settings_open;
                                        this.source_open = false;
                                        cx.notify();
                                    },
                                )
                                .child("Settings"),
                            )
                            .child(div().w(px(1.0)).h(px(14.0)).mx_1().bg(rgba(0xFFFFFF1F)))
                            .child(
                                div()
                                    .id("win-min")
                                    .focusable()
                                    .tab_stop(true)
                                    .role(gpui::Role::Button)
                                    .cursor_pointer()
                                    .w(px(26.0))
                                    .h(px(26.0))
                                    .rounded_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(13.0))
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .hover(|s| {
                                        s.bg(rgba(0xFFFFFF1C)).text_color(rgb(TEXT_PRIMARY))
                                    })
                                    .on_click(|_, window, _| window.minimize_window())
                                    .child("−"),
                            )
                            .child(
                                div()
                                    .id("win-close")
                                    .focusable()
                                    .tab_stop(true)
                                    .role(gpui::Role::Button)
                                    .cursor_pointer()
                                    .w(px(26.0))
                                    .h(px(26.0))
                                    .rounded_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(14.0))
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .hover(|s| s.bg(rgb(0xE81123)).text_color(rgb(TEXT_PRIMARY)))
                                    .on_click(|_, window, _| window.remove_window())
                                    .child("×"),
                            ),
                    ),
            ))
            .when_some(duration.filter(|d| *d > 0 && !hide_controls), |el, duration| {
                let progress = (position as f32 / duration as f32).clamp(0.0, 1.0);
                el.child(
                    div()
                        .h(px(2.5))
                        .w_full()
                        .bg(rgba(0xFFFFFF18))
                        .child(div().h_full().w(gpui::relative(progress)).bg(rgb(ACCENT_GREEN))),
                )
            })
            .when(reading_mode, |el| {
                let read_size = (main_size * 0.68).clamp(15.0, 24.0);
                let mut list = div()
                    .id("reading")
                    .flex_1()
                    .overflow_y_scroll()
                    .mx_5()
                    .my_2()
                    .p_5()
                    .rounded(px(14.0))
                    .bg(if card_opacity >= 0.05 {
                        palette.card_bg
                    } else {
                        rgb(BG_SURFACE).alpha(0.0)
                    })
                    .when_some(palette.card_border, |card, border| {
                        card.border_1().border_color(border)
                    })
                    .flex()
                    .flex_col()
                    .gap_4();
                for (text, tokens) in reading_lines {
                    if text.trim().is_empty() {
                        continue;
                    }
                    list = list.child(render_token_row(
                        &text,
                        &tokens,
                        romaji_mode,
                        self.show_hiragana,
                        self.show_romaji,
                        read_size,
                        palette.furigana,
                        false,
                    ));
                }
                el.child(list)
            })
            .when(!reading_mode, |el| {
                el.child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .px_6()
                        .pt_1()
                        .pb_2()
                        .gap_3()
                        .when(active_text.is_empty() && !instrumental_gap, |el| {
                            el.child(
                                div()
                                    .text_size(px(14.0))
                                    .text_color(rgb(if is_error {
                                        TEXT_ERROR
                                    } else {
                                        TEXT_SECONDARY
                                    }))
                                    .text_center()
                                    .child(self.status.clone()),
                            )
                        })
                        .when(instrumental_gap, |el| {
                            el.child(div().text_size(px(14.0)).text_color(rgb(TEXT_SECONDARY)).child("Instrumental"))
                                .when(!next_text.is_empty(), |el| {
                                    el.child(div().text_size(px(12.0)).text_color(rgb(TEXT_SECONDARY)).child("Up next"))
                                        .child(div().max_w(px(560.0)).text_size(px(20.0)).text_color(rgb(TEXT_PRIMARY)).text_center().child(next_text.clone()))
                                        .when(!next_romaji.is_empty(), |el| el.child(div().text_size(px(13.0)).text_color(rgb(TEXT_SECONDARY)).text_center().child(next_romaji.clone())))
                                })
                        })
                        .when(!active_text.is_empty(), |el| {
                            let mut lyric_card = div()
                                .relative()
                                .overflow_hidden()
                                .w_full()
                                .max_w(px(616.0))
                                .rounded(px(14.0))
                                .bg(palette.card_bg)
                                .when_some(palette.card_border, |card, border| {
                                    card.border_1().border_color(border)
                                })
                                .when(palette.show_shadow, |card| card.shadow_lg())
                                .px_7()
                                .py_5()
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center();
                            lyric_card = if animate {
                                lyric_card.child(words.with_animation(
                                    ("lyric-active", anim_seq),
                                    Animation::new(Duration::from_millis(340))
                                        .with_easing(ease_out_quint()),
                                    |el, delta| {
                                        let slide = (1.0 - delta) * 14.0;
                                        el.top(px(slide)).opacity(delta)
                                    },
                                ))
                            } else {
                                lyric_card.child(words)
                            };

                            el.when(!hide_controls && !prev_text.is_empty(), |stage| {
                                let prev = div()
                                    .relative()
                                    .max_w(px(540.0))
                                    .text_size(px(12.5))
                                    .text_color(rgb(TEXT_PRIMARY).alpha(0.32))
                                    .text_center()
                                    .truncate()
                                    .child(prev_text);
                                if animate {
                                    stage.child(prev.with_animation(
                                        ("lyric-prev", anim_seq),
                                        Animation::new(Duration::from_millis(320))
                                            .with_easing(ease_out_quint()),
                                        |el, delta| {
                                            let drift = (1.0 - delta) * 8.0;
                                            let fade = 0.35 + (1.0 - delta) * 0.55;
                                            el.top(px(drift)).opacity(fade)
                                        },
                                    ))
                                } else {
                                    stage.child(prev)
                                }
                            })
                            .child(lyric_card)
                            .when(!hide_controls, |el| el.child(ghost_pill("save-lyric", false, false, cx, move |this, _, cx| {
                                this.study_tokens = study_tokens.clone();
                                this.study_context = Some(study_context.clone());
                                this.study_select = true;
                                this.settings_open = false;
                                this.source_open = false;
                                cx.notify();
                            }).child("Save for study")))
                            .when(!hide_controls && !next_text.is_empty(), |stage| {
                                let next = div()
                                    .relative()
                                    .max_w(px(560.0))
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .w_full()
                                            .text_size(px(13.5))
                                            .text_color(rgb(TEXT_PRIMARY).alpha(next_alpha))
                                            .text_center()
                                            .truncate()
                                            .child(next_text),
                                    )
                                    .when(!next_romaji.is_empty(), |box_el| {
                                        box_el.child(
                                            div()
                                                .w_full()
                                                .text_size(px(11.0))
                                                .text_color(
                                                    rgb(TEXT_PRIMARY).alpha(next_alpha * 0.72),
                                                )
                                                .text_center()
                                                .truncate()
                                                .child(next_romaji),
                                        )
                                    });
                                if animate {
                                    stage.child(next.with_animation(
                                        ("lyric-next", anim_seq),
                                        Animation::new(Duration::from_millis(300))
                                            .with_easing(ease_out_quint()),
                                        |el, delta| {
                                            let slide = (1.0 - delta) * 8.0;
                                            el.top(px(slide)).opacity(0.35 + delta * 0.65)
                                        },
                                    ))
                                } else {
                                    stage.child(next)
                                }
                            })
                        }),
                )
            })
            .when(!hide_controls, |el| el.child(
                div()
                    .h(px(30.0))
                    .px_4()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(11.0))
                    .child(
                        div()
                            .text_color(if is_error {
                                rgb(TEXT_ERROR)
                            } else {
                                rgba(0xFFFFFF7A)
                            })
                            .truncate()
                            .child(if instrumental_gap { "Instrumental".to_owned() } else { self.status.clone() }),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_color(rgba(0xFFFFFF7A))
                            .child(match duration {
                                Some(d) => format!("{} / {}", clock(position), clock(d)),
                                None => clock(position),
                            }),
                    ),
            ))
            .when(popover_open, |el| {
                el.child(
                    div()
                        .id("popover-backdrop")
                        .absolute()
                        .inset_0()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.source_open = false;
                                this.settings_open = false;
                                this.study_open = false;
                                this.study_select = false;
                                cx.notify();
                            }),
                        ),
                )
            })
            .when(self.study_open, |el| {
                let mut panel = div().id("study-panel").occlude().absolute().top(px(48.0)).right(px(16.0)).w(px(320.0)).max_h(px(280.0)).overflow_y_scroll().p_4().rounded(px(10.0)).bg(rgb(BG_PANEL)).flex().flex_col().gap_2().child(group_title("Study list"));
                if self.study_items.is_empty() { panel = panel.child("No saved entries yet."); }
                for item in self.study_items.iter().rev() {
                    let context = item.contexts.last().map(|c| format!("{} · {}\n{}", c.title, c.artist, c.line)).unwrap_or_default();
                    panel = panel.child(div().flex().flex_col().gap_1().p_2().bg(rgb(BG_PILL)).rounded(px(6.0)).child(format!("{}  {}", item.text, item.reading)).child(div().text_size(px(12.0)).text_color(rgb(TEXT_SECONDARY)).child(context)));
                }
                el.child(panel)
            })
            .when(self.study_select, |el| {
                let context = self.study_context.clone();
                let mut panel = div().id("study-select").occlude().absolute().top(px(48.0)).right(px(16.0)).w(px(320.0)).max_h(px(280.0)).overflow_y_scroll().p_4().rounded(px(10.0)).bg(rgb(BG_PANEL)).flex().flex_col().gap_2().child(group_title("Select a word"));
                for (i, token) in self.study_tokens.iter().enumerate() {
                    if !japanese::has_japanese(&token.surface) { continue; }
                    let Some(context) = context.clone() else { continue; };
                    let text = token.surface.clone();
                    let reading = token.hiragana.clone();
                    let context = context.clone();
                    panel = panel.child(interactive_row(("study-token", i), false, cx, move |this, _, cx| {
                        this.status = match crate::study::save_entry(text.clone(), reading.clone(), "word", context.clone()) {
                            Ok(()) => "Saved to study list".into(),
                            Err(error) => format!("Failed to save: {error}"),
                        };
                        this.study_select = false;
                        cx.notify();
                    }).child(format!("{}  {}", token.surface, token.hiragana)));
                }
                el.child(panel)
            })
            .when(self.source_open, |el| {
                let mut panel = div()
                    .id("source-popover")
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .absolute()
                    .top(px(48.0))
                    .right(px(12.0))
                    .w(px(268.0))
                    .p_3()
                    .rounded(px(12.0))
                    .bg(rgba(0x202020F5))
                    .border_1()
                    .border_color(rgba(0xFFFFFF14))
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(group_title("Media source"))
                    .child(
                        interactive_row(
                            "source-auto",
                            self.selected.is_none(),
                            cx,
                            |this, _, cx| {
                                this.select_source(None, cx);
                            },
                        )
                        .child("Automatic")
                        .when(self.selected.is_none(), |row| {
                            row.child(div().size(px(6.0)).rounded_full().bg(rgb(ACCENT_GREEN)))
                        }),
                    );
                for (i, item) in self.media.sessions.iter().enumerate() {
                    let id = item.id.clone();
                    let is_selected = self.selected.as_deref() == Some(id.as_str());
                    let label = format!("{} — {}", friendly_source(&item.source), item.title);
                    panel = panel.child(
                        interactive_row(("source", i), is_selected, cx, move |this, _, cx| {
                            this.select_source(Some(id.clone()), cx);
                        })
                        .child(div().min_w_0().truncate().child(label))
                        .when(is_selected, |row| {
                            row.child(
                                div()
                                    .size(px(6.0))
                                    .rounded_full()
                                    .flex_shrink_0()
                                    .bg(rgb(ACCENT_GREEN)),
                            )
                        }),
                    );
                }
                el.child(panel)
            })
            .when(self.settings_open, |el| {
                let bg_pct = (bg_opacity * 100.0).round() as i32;
                let card_pct = (card_opacity * 100.0).round() as i32;
                let lyric_style = self.settings.lyric_style;
                let cache_count = self.cache.len();
                let clear_cache_label = if cache_count > 0 {
                    format!("Clear cache ({cache_count})")
                } else {
                    "Clear cache".into()
                };
                el.child(
                    div()
                        .id("settings-popover")
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .absolute()
                        .top(px(48.0))
                        .right(px(12.0))
                        .w(px(312.0))
                        .max_h(px(330.0))
                        .overflow_y_scroll()
                        .p_3p5()
                        .rounded(px(12.0))
                        .bg(rgba(0x202020F5))
                        .border_1()
                        .border_color(rgba(0xFFFFFF14))
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(group_title("Lyrics display"))
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            setting_pill(
                                                "hiragana",
                                                self.show_hiragana,
                                                cx,
                                                |this, _, cx| this.toggle_hiragana(cx),
                                            )
                                            .child("Furigana"),
                                        )
                                        .child(
                                            setting_pill(
                                                "romaji",
                                                self.show_romaji,
                                                cx,
                                                |this, _, cx| this.toggle_romaji(cx),
                                            )
                                            .child("Romaji"),
                                        )
                                        .child(
                                            setting_pill(
                                                "karaoke-anim",
                                                self.settings.karaoke_animation,
                                                cx,
                                                |this, _, cx| this.toggle_karaoke_animation(cx),
                                            )
                                            .child("Animation"),
                                        )
                                        .child(
                                            setting_pill("auto-hide", self.settings.auto_hide, cx, |this, _, cx| {
                                                this.settings.auto_hide = !this.settings.auto_hide;
                                                this.save_settings();
                                                cx.notify();
                                            }).child("Auto hide"),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .child(
                                                    setting_pill(
                                                        "font-minus",
                                                        false,
                                                        cx,
                                                        |this, _, cx| {
                                                            this.adjust_font_size(-2.0, cx)
                                                        },
                                                    )
                                                    .child("A−"),
                                                )
                                                .child(
                                                    div()
                                                        .px_1()
                                                        .text_size(px(11.0))
                                                        .text_color(rgb(TEXT_SECONDARY))
                                                        .child(format!("{}px", main_size as i32)),
                                                )
                                                .child(
                                                    setting_pill(
                                                        "font-plus",
                                                        false,
                                                        cx,
                                                        |this, _, cx| {
                                                            this.adjust_font_size(2.0, cx)
                                                        },
                                                    )
                                                    .child("A+"),
                                                ),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(group_title("Romaji style"))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            setting_pill(
                                                "mode-word",
                                                romaji_mode == RomajiMode::Word,
                                                cx,
                                                |this, _, cx| {
                                                    this.set_romaji_mode(RomajiMode::Word, cx)
                                                },
                                            )
                                            .child("By word"),
                                        )
                                        .child(
                                            setting_pill(
                                                "mode-mora",
                                                romaji_mode == RomajiMode::Mora,
                                                cx,
                                                |this, _, cx| {
                                                    this.set_romaji_mode(RomajiMode::Mora, cx)
                                                },
                                            )
                                            .child("By syllable"),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(group_title("Lyrics style & opacity"))
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            setting_pill(
                                                "style-wine",
                                                lyric_style == LyricCardStyle::Wine,
                                                cx,
                                                |this, _, cx| {
                                                    this.set_lyric_style(LyricCardStyle::Wine, cx)
                                                },
                                            )
                                            .child("Wine"),
                                        )
                                        .child(
                                            setting_pill(
                                                "style-dark",
                                                lyric_style == LyricCardStyle::Dark,
                                                cx,
                                                |this, _, cx| {
                                                    this.set_lyric_style(LyricCardStyle::Dark, cx)
                                                },
                                            )
                                            .child("Dark"),
                                        )
                                        .child(
                                            setting_pill(
                                                "style-midnight",
                                                lyric_style == LyricCardStyle::Midnight,
                                                cx,
                                                |this, _, cx| {
                                                    this.set_lyric_style(
                                                        LyricCardStyle::Midnight,
                                                        cx,
                                                    )
                                                },
                                            )
                                            .child("Midnight"),
                                        )
                                        .child(
                                            setting_pill(
                                                "style-clear",
                                                lyric_style == LyricCardStyle::Clear,
                                                cx,
                                                |this, _, cx| {
                                                    this.set_lyric_style(LyricCardStyle::Clear, cx)
                                                },
                                            )
                                            .child("Clear"),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(rgb(TEXT_SECONDARY))
                                                .child("Lyrics opacity"),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .child(
                                                    setting_pill(
                                                        "card-opacity-minus",
                                                        false,
                                                        cx,
                                                        |this, _, cx| {
                                                            this.adjust_card_opacity(-0.10, cx)
                                                        },
                                                    )
                                                    .child("−"),
                                                )
                                                .child(
                                                    div()
                                                        .w(px(38.0))
                                                        .text_center()
                                                        .text_size(px(11.5))
                                                        .text_color(rgb(TEXT_PRIMARY))
                                                        .child(format!("{card_pct}%")),
                                                )
                                                .child(
                                                    setting_pill(
                                                        "card-opacity-plus",
                                                        false,
                                                        cx,
                                                        |this, _, cx| {
                                                            this.adjust_card_opacity(0.10, cx)
                                                        },
                                                    )
                                                    .child("+"),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(rgb(TEXT_SECONDARY))
                                                .child("Window opacity"),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .child(
                                                    setting_pill(
                                                        "opacity-minus",
                                                        false,
                                                        cx,
                                                        |this, _, cx| {
                                                            this.adjust_bg_opacity(-0.10, cx)
                                                        },
                                                    )
                                                    .child("−"),
                                                )
                                                .child(
                                                    div()
                                                        .w(px(38.0))
                                                        .text_center()
                                                        .text_size(px(11.5))
                                                        .text_color(rgb(TEXT_PRIMARY))
                                                        .child(format!("{bg_pct}%")),
                                                )
                                                .child(
                                                    setting_pill(
                                                        "opacity-plus",
                                                        false,
                                                        cx,
                                                        |this, _, cx| {
                                                            this.adjust_bg_opacity(0.10, cx)
                                                        },
                                                    )
                                                    .child("+"),
                                                ),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(group_title("Sync offset"))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            setting_pill(
                                                "offset-minus",
                                                false,
                                                cx,
                                                |this, _, cx| this.adjust_offset(-100, cx),
                                            )
                                            .child("−100ms"),
                                        )
                                        .child(
                                            div()
                                                .px_1()
                                                .text_size(px(11.5))
                                                .text_color(rgb(TEXT_PRIMARY))
                                                .child(format!("{:+}ms", self.offset)),
                                        )
                                        .child(
                                            setting_pill(
                                                "offset-plus",
                                                false,
                                                cx,
                                                |this, _, cx| this.adjust_offset(100, cx),
                                            )
                                            .child("+100ms"),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(group_title("Lyrics source"))
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            setting_pill(
                                                "online",
                                                self.settings.online_enabled,
                                                cx,
                                                |this, _, cx| this.toggle_online(cx),
                                            )
                                            .child("Online search"),
                                        )
                                        .child(
                                            setting_pill("import-lrc", false, cx, |this, _, _| {
                                                this.open_import_dialog();
                                            })
                                            .child("Import .lrc"),
                                        )
                                        .child(
                                            setting_pill(
                                                "reload-lyrics",
                                                false,
                                                cx,
                                                |this, _, cx| this.reload_current_lyrics(cx),
                                            )
                                            .child("Reload"),
                                        )
                                        .child(
                                            setting_pill(
                                                "clear-cache",
                                                false,
                                                cx,
                                                |this, _, cx| this.clear_all_cache(cx),
                                            )
                                            .child(clear_cache_label),
                                        ),
                                ),
                        ),
                )
            })
    }
}
