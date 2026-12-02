// ui/types.rs
// Shared types used across multiple UI components

use dioxus::prelude::Signal;
use crate::media::data::MediaInfo;

#[derive(Clone, Copy)]
pub struct DownloadQueue(pub Signal<Vec<String>>);

#[derive(Clone, Copy)]
pub struct PluginHistory(pub Signal<Vec<String>>);

#[derive(Clone, Copy)]
pub struct LibraryScanStatus(pub Signal<String>);

#[derive(Clone, Copy)]
pub struct MusicPlayback {
    pub current_audio: Signal<Option<MediaInfo>>,
    pub play_mode: Signal<PlayMode>,
    pub queue: Signal<Vec<MediaInfo>>,
    pub open_album: Signal<Option<String>>,
    pub open_playlist: Signal<Option<i64>>,
}

#[derive(Clone, PartialEq)]
pub struct PluginSearchResult {
    pub text: String,
}

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum PlayMode {
    StopAtEnd,
    Sequential,
    Random,
    Loop,
}

impl PlayMode {
    pub fn next(&self) -> Self {
        match self {
            PlayMode::StopAtEnd => PlayMode::Sequential,
            PlayMode::Sequential => PlayMode::Random,
            PlayMode::Random => PlayMode::Loop,
            PlayMode::Loop => PlayMode::StopAtEnd,
        }
    }

    pub fn icon(&self) -> &'static str {
        match self {
            PlayMode::StopAtEnd => "🛑 Stop",
            PlayMode::Sequential => "➡️ Suite",
            PlayMode::Random => "🔀 Hasard",
            PlayMode::Loop => "🔁 Boucle",
        }
    }

    pub fn color(&self) -> &'static str {
        match self {
            PlayMode::StopAtEnd => "#7f8c8d",
            PlayMode::Sequential => "#3498db",
            PlayMode::Random => "#9b59b6",
            PlayMode::Loop => "#e67e22",
        }
    }
}