// ui/music.rs

use super::route::Route;
use super::types::{MusicPlayback, PluginHistory};

use crate::media::data::{MediaInfo, MediaType};
use crate::threading::command::Command;
use crate::music_download::MusicDownloader;

use base64::{engine::general_purpose, Engine as _};
use dioxus::prelude::*;
use lofty::file::TaggedFileExt;
use lofty::picture::PictureType;
use lofty::probe::Probe;
use std::collections::BTreeMap;

// ── Constants ────────────────────────────────────────────────────────────────

const MUSIC_ALBUMS_NEEDLE: &str = "media/music/album";
const UNKNOWN_ALBUM: &str = "Inconnu";

// ── CSS ──────────────────────────────────────────────────────────────────────

const CSS_MUSIC: &str = "
/* ── Reset / base ── */
* { box-sizing: border-box; margin: 0; padding: 0; }

/* ── Layout shell ── */
.sp-shell {
    display: grid;
    grid-template-columns: 240px 1fr;
    grid-template-rows: 1fr 90px;
    grid-template-areas:
        'sidebar main'
        'player  player';
    height: 100vh;
    width: 100vw;
    background: #000;
    color: #fff;
    font-family: 'Circular', 'Helvetica Neue', Helvetica, Arial, sans-serif;
    overflow: hidden;
}

/* ── Sidebar ── */
.sp-sidebar {
    grid-area: sidebar;
    background: #000;
    display: flex;
    flex-direction: column;
    padding: 8px;
    gap: 8px;
    overflow-y: auto;
}
.sp-sidebar-box {
    background: #121212;
    border-radius: 8px;
    padding: 16px;
}
.sp-logo {
    font-size: 1.5rem;
    font-weight: 900;
    color: #1db954;
    padding: 8px 16px 16px;
    letter-spacing: -0.5px;
}
.sp-nav-item {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 8px 12px;
    border-radius: 4px;
    cursor: pointer;
    color: #b3b3b3;
    font-size: 0.9rem;
    font-weight: 600;
    text-decoration: none;
    transition: color 0.15s;
    border: none;
    background: none;
    width: 100%;
    text-align: left;
}
.sp-nav-item:hover  { color: #fff; }
.sp-nav-item.active { color: #fff; }
.sp-nav-icon { font-size: 1.4rem; width: 24px; text-align: center; }

.sp-library-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 4px 12px 8px;
    color: #b3b3b3;
    font-size: 0.85rem;
    font-weight: 700;
}
.sp-library-header button {
    background: none; border: none; color: #b3b3b3;
    cursor: pointer; font-size: 1.3rem; line-height: 1;
    transition: color 0.15s;
}
.sp-library-header button:hover { color: #fff; }

.sp-playlist-item {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
    border-radius: 4px;
    cursor: pointer;
    transition: background 0.15s;
}
.sp-playlist-item:hover { background: #1a1a1a; }
.sp-playlist-thumb {
    width: 40px; height: 40px;
    border-radius: 4px;
    background: #333;
    display: flex; align-items: center; justify-content: center;
    font-size: 1.2rem;
    flex-shrink: 0;
    overflow: hidden;
}
.sp-playlist-thumb img { width: 100%; height: 100%; object-fit: cover; }
.sp-playlist-meta { min-width: 0; }
.sp-playlist-name { font-size: 0.85rem; font-weight: 600; color: #fff;
                    white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.sp-playlist-sub  { font-size: 0.75rem; color: #b3b3b3; margin-top: 1px; }

/* ── Main content ── */
.sp-main {
    grid-area: main;
    background: #121212;
    overflow-y: auto;
    position: relative;
}
.sp-main::-webkit-scrollbar       { width: 8px; }
.sp-main::-webkit-scrollbar-thumb { background: #555; border-radius: 4px; }
.sp-main::-webkit-scrollbar-track { background: transparent; }

/* Top gradient header */
.sp-topbar {
    position: sticky;
    top: 0;
    z-index: 100;
    padding: 16px 24px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: rgba(18,18,18,0.9);
    backdrop-filter: blur(10px);
}
.sp-topbar-nav { display: flex; align-items: center; gap: 8px; }
.sp-topbar-btn {
    background: rgba(0,0,0,0.5);
    border: none;
    color: #fff;
    border-radius: 50%;
    width: 32px; height: 32px;
    cursor: pointer;
    font-size: 1.1rem;
    display: flex; align-items: center; justify-content: center;
    transition: background 0.15s;
}
.sp-topbar-btn:hover { background: rgba(255,255,255,0.15); }
.sp-search-bar {
    display: flex; align-items: center;
    background: #2a2a2a;
    border-radius: 20px;
    padding: 6px 14px;
    gap: 8px;
    transition: background 0.15s;
}
.sp-search-bar:focus-within { background: #333; }
.sp-search-bar input {
    background: none; border: none; outline: none;
    color: #fff; font-size: 0.9rem; width: 200px;
}
.sp-search-bar input::placeholder { color: #777; }

/* Section headings */
.sp-section { padding: 24px 24px 0; }
.sp-section-title {
    font-size: 1.5rem;
    font-weight: 700;
    margin-bottom: 16px;
}

/* Album grid */
.sp-album-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    gap: 16px;
    padding: 24px;
}
.sp-album-card {
    background: #181818;
    border-radius: 8px;
    padding: 16px;
    cursor: pointer;
    transition: background 0.2s;
    position: relative;
}
.sp-album-card:hover { background: #282828; }
.sp-album-card:hover .sp-play-btn { opacity: 1; transform: translateY(0); }
.sp-album-cover {
    width: 100%;
    aspect-ratio: 1;
    border-radius: 6px;
    background: #333;
    margin-bottom: 12px;
    overflow: hidden;
    position: relative;
    box-shadow: 0 8px 24px rgba(0,0,0,0.5);
    display: flex; align-items: center; justify-content: center;
    font-size: 3.5rem;
}
.sp-album-cover img { position: absolute; top:0; left:0; width:100%; height:100%; object-fit:cover; }
.sp-play-btn {
    position: absolute;
    bottom: 8px; right: 8px;
    width: 48px; height: 48px;
    border-radius: 50%;
    background: #1db954;
    border: none;
    color: #000;
    font-size: 1.2rem;
    display: flex; align-items: center; justify-content: center;
    cursor: pointer;
    opacity: 0;
    transform: translateY(8px);
    transition: opacity 0.2s, transform 0.2s;
    box-shadow: 0 8px 16px rgba(0,0,0,0.4);
}
.sp-play-btn:hover { transform: translateY(0) scale(1.05) !important; background: #1ed760; }
.sp-album-title { font-size: 0.9rem; font-weight: 600; color: #fff;
                  white-space: nowrap; overflow: hidden; text-overflow: ellipsis; margin-bottom: 4px; }
.sp-album-artist { font-size: 0.8rem; color: #b3b3b3;
                   white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.sp-album-card.now-playing { outline: 2px solid #1db954; }

/* Album view hero */
.sp-hero {
    display: flex;
    align-items: flex-end;
    gap: 24px;
    padding: 60px 24px 24px;
    background: linear-gradient(transparent, #121212 80%);
    min-height: 280px;
}
.sp-hero-cover {
    width: 200px; height: 200px;
    border-radius: 4px;
    box-shadow: 0 16px 48px rgba(0,0,0,0.6);
    flex-shrink: 0;
    overflow: hidden;
    background: #333;
    display: flex; align-items: center; justify-content: center;
    font-size: 5rem;
    position: relative;
}
.sp-hero-cover img { position: absolute; top:0; left:0; width:100%; height:100%; object-fit:cover; }
.sp-hero-info { display: flex; flex-direction: column; gap: 6px; }
.sp-hero-type { font-size: 0.75rem; font-weight: 700; text-transform: uppercase; }
.sp-hero-title { font-size: 3rem; font-weight: 900; line-height: 1.1; }
.sp-hero-sub { color: #b3b3b3; font-size: 0.9rem; margin-top: 4px; }

/* Action row below hero */
.sp-actions {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 24px;
}
.sp-btn-play-big {
    width: 56px; height: 56px;
    border-radius: 50%;
    background: #1db954;
    border: none;
    color: #000;
    font-size: 1.4rem;
    display: flex; align-items: center; justify-content: center;
    cursor: pointer;
    transition: transform 0.1s, background 0.15s;
}
.sp-btn-play-big:hover { transform: scale(1.05); background: #1ed760; }
.sp-btn-ghost {
    background: none;
    border: 1px solid #555;
    color: #b3b3b3;
    border-radius: 20px;
    padding: 7px 16px;
    font-size: 0.85rem;
    font-weight: 600;
    cursor: pointer;
    transition: border-color 0.15s, color 0.15s;
}
.sp-btn-ghost:hover { border-color: #fff; color: #fff; }

/* Track list table */
.sp-tracklist { padding: 0 24px 120px; }
.sp-tracklist-header {
    display: grid;
    grid-template-columns: 40px 1fr 1fr 60px 80px;
    padding: 4px 16px;
    border-bottom: 1px solid #2a2a2a;
    margin-bottom: 8px;
    color: #b3b3b3;
    font-size: 0.75rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
}
.sp-track-row {
    display: grid;
    grid-template-columns: 40px 1fr 1fr 60px 80px;
    align-items: center;
    padding: 6px 16px;
    border-radius: 4px;
    cursor: pointer;
    transition: background 0.15s;
    position: relative;
}
.sp-track-row:hover  { background: rgba(255,255,255,0.07); }
.sp-track-row.playing { background: rgba(29,185,84,0.08); }
.sp-track-row:hover .sp-track-actions { opacity: 1; }
.sp-track-num {
    font-size: 0.9rem;
    color: #b3b3b3;
    text-align: center;
}
.sp-track-num.playing { color: #1db954; font-weight: 700; }
.sp-track-title-cell { display: flex; align-items: center; gap: 12px; min-width: 0; }
.sp-track-mini-art {
    width: 40px; height: 40px;
    border-radius: 3px;
    background: #333;
    flex-shrink: 0;
    overflow: hidden;
    display: flex; align-items: center; justify-content: center;
    font-size: 1rem;
    position: relative;
}
.sp-track-mini-art img { position: absolute; top:0; left:0; width:100%; height:100%; object-fit:cover; }
.sp-track-name { font-size: 0.9rem; font-weight: 500; color: #fff;
                 white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.sp-track-name.playing { color: #1db954; }
.sp-track-artist { font-size: 0.8rem; color: #b3b3b3;
                   white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.sp-track-album-col { font-size: 0.8rem; color: #b3b3b3;
                      white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.sp-track-dur { font-size: 0.85rem; color: #b3b3b3; text-align: right; padding-right: 8px; }
.sp-track-actions {
    display: flex; gap: 6px; align-items: center;
    opacity: 0; transition: opacity 0.15s;
    position: absolute; right: 12px;
}
.sp-icon-btn {
    background: none; border: none; color: #b3b3b3;
    cursor: pointer; font-size: 0.9rem; padding: 4px;
    border-radius: 50%; transition: color 0.15s;
}
.sp-icon-btn:hover { color: #fff; }

/* Playlist dropdown */
.sp-pl-dropdown {
    position: absolute; right: 0; top: 40px;
    background: #282828; border-radius: 6px;
    padding: 4px 0; min-width: 220px;
    box-shadow: 0 16px 48px rgba(0,0,0,0.8);
    z-index: 200;
    border: 1px solid rgba(255,255,255,0.1);
}
.sp-pl-dropdown-item {
    padding: 10px 16px; cursor: pointer;
    font-size: 0.875rem; color: #fff;
    transition: background 0.1s;
}
.sp-pl-dropdown-item:hover { background: rgba(255,255,255,0.1); }
.sp-pl-new-input {
    padding: 8px 16px;
    border-bottom: 1px solid rgba(255,255,255,0.1);
}
.sp-pl-new-input input {
    width: 100%; padding: 6px 10px;
    background: #3e3e3e; border: none; border-radius: 4px;
    color: #fff; font-size: 0.85rem; outline: none;
}

/* ── Bottom player ── */
.sp-player {
    grid-area: player;
    background: #181818;
    border-top: 1px solid #282828;
    display: grid;
    grid-template-columns: 1fr 2fr 1fr;
    align-items: center;
    padding: 0 16px;
    z-index: 1000;
}
/* Left: now playing info */
.sp-now-playing {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
}
.sp-np-art {
    width: 56px; height: 56px;
    border-radius: 4px;
    background: #333;
    flex-shrink: 0;
    overflow: hidden;
    display: flex; align-items: center; justify-content: center;
    font-size: 1.5rem;
    position: relative;
}
.sp-np-art img { position: absolute; top:0; left:0; width:100%; height:100%; object-fit:cover; }
.sp-np-text { min-width: 0; }
.sp-np-title { font-size: 0.875rem; font-weight: 500; color: #fff;
               white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.sp-np-artist { font-size: 0.75rem; color: #b3b3b3; margin-top: 2px; }
/* Centre: controls + audio */
.sp-controls {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
}
.sp-ctrl-btns {
    display: flex;
    align-items: center;
    gap: 16px;
}
.sp-ctrl-btn {
    background: none; border: none; color: #b3b3b3;
    cursor: pointer; font-size: 1rem;
    display: flex; align-items: center;
    transition: color 0.15s;
    padding: 4px;
    border-radius: 50%;
}
.sp-ctrl-btn:hover { color: #fff; }
.sp-ctrl-btn.active { color: #1db954; }
audio {
    width: 100%; max-width: 480px;
    height: 36px;
    filter: invert(1) hue-rotate(90deg) saturate(0.6);
    outline: none;
}
/* Right: extra controls */
.sp-extra-ctrl {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 10px;
}

/* ── Scrollbar for sidebar ── */
.sp-sidebar::-webkit-scrollbar       { width: 6px; }
.sp-sidebar::-webkit-scrollbar-thumb { background: #444; border-radius: 3px; }

/* ── Queue popup ── */
.sp-queue-popup {
    position: absolute; bottom: 100px; left: 16px;
    width: 320px; max-height: 400px; overflow-y: auto;
    background: #282828; border-radius: 8px;
    box-shadow: 0 16px 48px rgba(0,0,0,0.8);
    padding: 12px; z-index: 2000;
    border: 1px solid rgba(255,255,255,0.1);
}
.sp-queue-popup::-webkit-scrollbar       { width: 4px; }
.sp-queue-popup::-webkit-scrollbar-thumb { background: #555; border-radius: 2px; }

/* ── Playlist modal ── */
.sp-modal-overlay {
    position: fixed; inset: 0;
    background: rgba(0,0,0,0.7);
    z-index: 3000;
    display: flex; align-items: center; justify-content: center;
}
.sp-modal {
    background: #282828;
    border-radius: 8px;
    padding: 24px;
    width: 420px;
    box-shadow: 0 24px 64px rgba(0,0,0,0.8);
}
.sp-modal h2 { font-size: 1.25rem; margin-bottom: 20px; }
.sp-modal input {
    width: 100%; padding: 10px 14px;
    background: #3e3e3e; border: none; border-radius: 4px;
    color: #fff; font-size: 0.9rem; outline: none;
    transition: background 0.15s;
}
.sp-modal input:focus { background: #4a4a4a; }
.sp-modal-footer { margin-top: 20px; text-align: right; }
.sp-btn-primary {
    background: #1db954; color: #000;
    border: none; border-radius: 20px;
    padding: 8px 22px; font-weight: 700; font-size: 0.875rem;
    cursor: pointer; transition: background 0.15s;
}
.sp-btn-primary:hover { background: #1ed760; }
.sp-btn-secondary {
    background: none; border: 1px solid #555; color: #fff;
    border-radius: 20px; padding: 8px 22px;
    font-size: 0.875rem; cursor: pointer;
    transition: border-color 0.15s;
}
.sp-btn-secondary:hover { border-color: #fff; }
";

// ── Helpers ──────────────────────────────────────────────────────────────────

pub(super) fn album_from_path(path: &str) -> String {
    let norm   = path.replace('\\', "/");
    let needle = MUSIC_ALBUMS_NEEDLE;
    if let Some(idx) = norm.find(needle) {
        let after = norm[idx + needle.len()..].trim_start_matches('/');
        if let Some(seg) = after.split('/').next() {
            if !seg.is_empty() { return seg.to_string(); }
        }
    }
    UNKNOWN_ALBUM.to_string()
}

fn group_by_album(tracks: &[MediaInfo]) -> BTreeMap<String, Vec<MediaInfo>> {
    let mut map: BTreeMap<String, Vec<MediaInfo>> = BTreeMap::new();
    for t in tracks {
        map.entry(album_from_path(&t.path)).or_default().push(t.clone());
    }
    for v in map.values_mut() {
        v.sort_by(|a, b| a.path.cmp(&b.path));
    }
    map
}

fn tracks_for_playlist(tracks: &[MediaInfo], media_ids: &[i64]) -> Vec<MediaInfo> {
    media_ids
        .iter()
        .filter_map(|id| tracks.iter().find(|track| track.id == *id).cloned())
        .collect()
}

fn tracks_for_artist(tracks: &[MediaInfo], artist: &str) -> Vec<MediaInfo> {
    tracks
        .iter()
        .filter(|track| {
            track
                .artist
                .as_deref()
                .map(|name| name.eq_ignore_ascii_case(artist))
                .unwrap_or(false)
        })
        .cloned()
        .collect()
}

pub(super) fn extract_cover_base64(tracks: &[MediaInfo]) -> Option<String> {
    let path   = tracks.first()?.path.clone();
    let tagged = Probe::open(&path).ok()?.guess_file_type().ok()?.read().ok()?;
    let tag    = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let pic    = tag.pictures().iter()
        .find(|p| p.pic_type() == PictureType::CoverFront)
        .or_else(|| tag.pictures().first())?;
    let mime = pic.mime_type()
        .map(|m| m.as_str().to_string())
        .unwrap_or_else(|| "image/jpeg".to_string());
    Some(format!("data:{};base64,{}", mime, general_purpose::STANDARD.encode(pic.data())))
}

#[derive(Props, Clone, PartialEq)]
struct CoverProps {
    src: Option<String>,
    class: String,
    emoji_size: String,
}

#[component]
fn Cover(props: CoverProps) -> Element {
    rsx! {
        div { class: "{props.class}",
            style: "font-size: {props.emoji_size};",
            span { "💿" }
            if let Some(ref src) = props.src {
                img { src: "{src}", style: "position:absolute;top:0;left:0;width:100%;height:100%;object-fit:cover;" }
            }
        }
    }
}

// ── Main component ────────────────────────────────────────────────────────────

#[component]
pub fn Music() -> Element {
    rsx! { MusicPage { show_downloads: false, show_artists: false } }
}

#[component]
pub fn Artists() -> Element {
    rsx! { MusicPage { show_downloads: false, show_artists: true } }
}

#[component]
pub fn MusicPage(show_downloads: bool, show_artists: bool) -> Element {
    let cmd_tx            = use_context::<std::sync::mpsc::Sender<Command>>();
    let list_signal       = use_context::<Signal<Vec<MediaInfo>>>();
    let plugin_history    = use_context::<PluginHistory>().0;
    let all_playlists     = use_context::<Signal<Vec<(i64, String)>>>();
    let artists           = use_context::<Signal<Vec<String>>>();
    let mut loaded_ids_signal = use_context::<Signal<Vec<i64>>>();
    let playback = use_context::<MusicPlayback>();
    let mut current_audio = playback.current_audio;
    let mut queue = playback.queue;
    let mut open_album = playback.open_album;
    let mut open_playlist = playback.open_playlist;
    let mut selected_artist = use_signal(|| Option::<String>::None);
  
    let mut show_download_modal = use_signal(|| false);
    let mut playlist_url = use_signal(|| String::new());

    let mut search_text              = use_signal(|| String::new());
    let mut show_playlist_manager    = use_signal(|| false);
    let mut new_playlist_name        = use_signal(|| String::new());
    let mut adding_media_to_playlist = use_signal(|| Option::<i64>::None);

    // Bootstrap
    let tx_init = cmd_tx.clone();
    use_hook(move || {
        if list_signal().is_empty() { tx_init.send(Command::GetAllMedia()).unwrap(); }
        tx_init.send(Command::GetAllPlaylists()).unwrap();
        tx_init.send(Command::GetPluginHistory).unwrap();
        let mut seen = std::collections::HashSet::<String>::new();
        for item in list_signal().iter().filter(|i| i.media_type == MediaType::Audio) {
            if let Some(ref a) = item.artist {
                if seen.insert(a.clone()) {
                    let _ = tx_init.send(Command::GetArtistMetadataFromPlugin(a.clone()));
                }
            }

                    }
    });

    let all_audio: Vec<MediaInfo> = list_signal()
        .iter().filter(|i| i.media_type == MediaType::Audio).cloned().collect();
    let albums = group_by_album(&all_audio);

    rsx! {
        style { "{CSS_MUSIC}" }

        div { class: "sp-shell",

            // ══════════════════════════════════════════════════════════════════
            // SIDEBAR
            // ══════════════════════════════════════════════════════════════════
            div { class: "sp-sidebar",

                // Logo
                div { class: "sp-logo", "EpiKodi" }

                // Main nav
                div { class: "sp-sidebar-box",
                    Link { to: Route::Home {}, class: "sp-nav-item",
                        span { class: "sp-nav-icon", "🏠" } "Accueil"
                    }
                    if show_downloads {
                        Link {
                            to: Route::Music {},
                            class: "sp-nav-item",
                            onclick: move |_| {
                                open_album.set(None);
                                open_playlist.set(None);
                                loaded_ids_signal.set(Vec::new());
                            },
                            span { class: "sp-nav-icon", "🎵" } "Albums"
                        }
                    } else if show_artists {
                        Link {
                            to: Route::Music {},
                            class: "sp-nav-item",
                            onclick: move |_| {
                                open_album.set(None);
                                open_playlist.set(None);
                                selected_artist.set(None);
                                loaded_ids_signal.set(Vec::new());
                            },
                            span { class: "sp-nav-icon", "🎵" } "Albums"
                        }
                    } else {
                        button {
                            class: "sp-nav-item active",
                            onclick: move |_| {
                                open_album.set(None);
                                open_playlist.set(None);
                                selected_artist.set(None);
                                loaded_ids_signal.set(Vec::new());
                            },
                            span { class: "sp-nav-icon", "🎵" } "Albums"
                        }
                    }
                    Link {
                        to: Route::Artists {},
                        class: if show_artists { "sp-nav-item active" } else { "sp-nav-item" },
                        onclick: move |_| {
                            open_album.set(None);
                            open_playlist.set(None);
                            loaded_ids_signal.set(Vec::new());
                        },
                        span { class: "sp-nav-icon", "🎤" } "Artistes"
                    }
                    Link {
                        to: Route::DownloadHistory {},
                        class: if show_downloads { "sp-nav-item active" } else { "sp-nav-item" },
                        span { class: "sp-nav-icon", "⬇️" }
                        "Téléchargements"
                    }
                }

                // Library (playlists)
                div { class: "sp-sidebar-box", style: "flex: 1; overflow: hidden; display: flex; flex-direction: column;",
                    div { class: "sp-library-header",
                        span { "Ma bibliothèque" }
                        button {
                            title: "Nouvelle playlist",
                            onclick: move |_| show_playlist_manager.set(true),
                            "＋"
                        }
                    }
                    div { style: "overflow-y: auto; flex: 1;",
                        for (id, name) in all_playlists() {
                            div {
                                class: "sp-playlist-item",
                                onclick: {
                                    let pname = name.clone();
                                    let tx    = cmd_tx.clone();
                                    let mut selected_playlist = open_playlist;
                                    let mut playlist_media_ids = loaded_ids_signal;
                                    move |_| {
                                        selected_playlist.set(Some(id));
                                        playlist_media_ids.set(Vec::new());
                                        let _ = tx.send(Command::GetMediaFromPlaylist(id));
                                        open_album.set(Some(pname.clone()));
                                    }
                                },
                                div { class: "sp-playlist-thumb", "📂" }
                                div { class: "sp-playlist-meta",
                                    div { class: "sp-playlist-name", "{name}" }
                                    div { class: "sp-playlist-sub", "Playlist" }
                                }
                            }
                        }
                        if all_playlists().is_empty() {
                            div { style: "padding: 12px; color: #555; font-size: 0.8rem; font-style: italic;",
                                "Créez votre première playlist"
                            }
                        }
                    }
                }
            }

            // ══════════════════════════════════════════════════════════════════
            // MAIN CONTENT
            // ══════════════════════════════════════════════════════════════════
            div { class: "sp-main",
                if show_downloads {
                    crate::gui::download_history::DownloadHistoryContent {}
                }
                if !show_downloads {

                // Sticky top bar
                div { class: "sp-topbar",
                    div { class: "sp-topbar-nav",
                        if open_album().is_some() || (show_artists && selected_artist().is_some()) {
                            button {
                                class: "sp-topbar-btn",
                                onclick: move |_| {
                                    if open_album().is_some() {
                                        open_album.set(None);
                                        open_playlist.set(None);
                                        loaded_ids_signal.set(Vec::new());
                                    } else {
                                        selected_artist.set(None);
                                    }
                                    search_text.set(String::new());
                                },
                                "‹"
                            }
                        }
                    }
                    div { class: "sp-search-bar",
                        span { style: "color: #777;", "🔍" }
                        input {
                            r#type: "text",
                            placeholder: if open_album().is_some() {
                                "Rechercher dans l'album..."
                            } else if show_artists && selected_artist().is_some() {
                                "Rechercher les albums..."
                            } else if show_artists {
                                "Rechercher un artiste..."
                            } else {
                                "Albums, artistes..."
                            },
                            value: "{search_text}",
                            oninput: move |e| search_text.set(e.value()),
                        }
                    }
                }

                // ── ALBUM GRID ────────────────────────────────────────────────
                if show_artists && selected_artist().is_none() {
                    div { class: "sp-section",
                        div { class: "sp-section-title", "Artistes" }
                    }
                    div { class: "sp-album-grid",
                        for artist_name in artists().iter().filter(|name| {
                            let query = search_text().to_lowercase();
                            query.is_empty() || name.to_lowercase().contains(&query)
                        }) {
                            {
                                let artist_name = artist_name.clone();
                                let artist_tracks = tracks_for_artist(&all_audio, &artist_name);
                                let album_count = group_by_album(&artist_tracks).len();
                                rsx! {
                                    div {
                                        class: "sp-album-card",
                                        onclick: {
                                            let name = artist_name.clone();
                                            move |_| {
                                                selected_artist.set(Some(name.clone()));
                                                search_text.set(String::new());
                                            }
                                        },
                                        div {
                                            class: "sp-album-cover",
                                            style: "font-size: 3.5rem;",
                                            "🎤"
                                        }
                                        div { class: "sp-album-title", "{artist_name}" }
                                        div { class: "sp-album-artist", "{album_count} album(s) téléchargé(s)" }
                                    }
                                }
                            }
                        }
                    }
                } else if open_album().is_none() && show_artists {
                    {
                        let artist_name = selected_artist().unwrap_or_default();
                        let artist_tracks = tracks_for_artist(&all_audio, &artist_name);
                        let artist_albums = group_by_album(&artist_tracks);
                        rsx! {
                            div { class: "sp-section",
                                div { class: "sp-section-title", "{artist_name} — Albums" }
                            }
                            div { class: "sp-album-grid",
                                for (album_name, tracks) in artist_albums.iter().filter(|(name, _)| {
                                    let query = search_text().to_lowercase();
                                    query.is_empty() || name.to_lowercase().contains(&query)
                                }) {
                                    {
                                        let name = album_name.clone();
                                        let cover = extract_cover_base64(tracks);
                                        let track_count = tracks.len();
                                        rsx! {
                                            div {
                                                class: "sp-album-card",
                                                onclick: {
                                                    let name = name.clone();
                                                    move |_| {
                                                        open_playlist.set(None);
                                                        loaded_ids_signal.set(Vec::new());
                                                        open_album.set(Some(name.clone()));
                                                        search_text.set(String::new());
                                                    }
                                                },
                                                Cover {
                                                    src: cover,
                                                    class: "sp-album-cover".to_string(),
                                                    emoji_size: "3.5rem".to_string()
                                                }
                                                div { class: "sp-album-title", "{name}" }
                                                div { class: "sp-album-artist", "{track_count} titre(s)" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                } else if open_album().is_none() {
                    div { class: "sp-section",
                        div { class: "sp-section-title", "Albums" }
                    }
                    div { class: "sp-album-grid",
                        for (album_name, tracks) in albums.iter().filter(|(name, _)| {
                            let q = search_text().to_lowercase();
                            q.is_empty() || name.to_lowercase().contains(&q)
                        }) {
                            {
                                let name     = album_name.clone();
                                let artist   = tracks.first().and_then(|t| t.artist.clone())
                                    .unwrap_or_else(|| "Artiste inconnu".to_string());
                                let cover    = extract_cover_base64(tracks);
                                let is_playing = current_audio().as_ref()
                                    .map(|c| album_from_path(&c.path) == *album_name)
                                    .unwrap_or(false);
                                let first_track = tracks.first().cloned();
                                let rest: Vec<MediaInfo> = tracks.iter().skip(1).cloned().collect();

                                rsx! {
                                    div {
                                        class: if is_playing { "sp-album-card now-playing" } else { "sp-album-card" },
                                        onclick: {
                                            let n = name.clone();
                                            move |_| {
                                                open_playlist.set(None);
                                                loaded_ids_signal.set(Vec::new());
                                                open_album.set(Some(n.clone()));
                                                search_text.set(String::new());
                                            }
                                        },
                                        // Cover with hover play button
                                        div { style: "position: relative;",
                                            Cover { src: cover, class: "sp-album-cover".to_string(), emoji_size: "3.5rem".to_string() }
                                            button {
                                                class: "sp-play-btn",
                                                onclick: {
                                                    let tx = cmd_tx.clone();
                                                    let ft = first_track.clone();
                                                    let r  = rest.clone();
                                                    move |evt: Event<MouseData>| {
                                                        evt.stop_propagation();
                                                        if let Some(ref t) = ft {
                                                            current_audio.set(Some(t.clone()));
                                                            tx.send(Command::Play(t.id)).unwrap();
                                                            *queue.write() = r.clone();
                                                        }
                                                    }
                                                },
                                                "▶"
                                            }
                                        }
                                        div { class: "sp-album-title", "{name}" }
                                        div { class: "sp-album-artist", "{artist}" }

                                        button {
                                            class: "sp-btn-ghost",
                                            style: "margin-top: 12px; width: 100%;",

                                            onclick: move |evt: Event<MouseData>| {
                                                evt.stop_propagation();
                                                playlist_url.set(String::new());
                                                show_download_modal.set(true);
                                            },

                                            "⬇ Télécharger une playlist"
                                        }
                                    }
                                }
                                }
                            }
                        }
                    }

                // ── ALBUM DRILL-DOWN ──────────────────────────────────────────
                else if let Some(ref album_name) = open_album() {
                    {
                        let source_tracks: Vec<MediaInfo> = if open_playlist().is_some() {
                            let playlist_media_ids = loaded_ids_signal();
                            tracks_for_playlist(&all_audio, &playlist_media_ids)
                        } else if show_artists {
                            selected_artist()
                                .as_deref()
                                .map(|artist| tracks_for_artist(&all_audio, artist))
                                .unwrap_or_default()
                                .into_iter()
                                .filter(|track| album_from_path(&track.path) == *album_name)
                                .collect()
                        } else {
                            albums.get(album_name).cloned().unwrap_or_default()
                        };
                        let tracks: Vec<MediaInfo> = source_tracks.into_iter()
                            .filter(|t| {
                                let q = search_text().to_lowercase();
                                q.is_empty() || t.title.as_deref().unwrap_or(&t.path).to_lowercase().contains(&q)
                            })
                            .collect();

                        let cover        = extract_cover_base64(&tracks);
                        let artist_label = tracks.first().and_then(|t| t.artist.clone())
                            .unwrap_or_else(|| "Artiste inconnu".to_string());
                        let an           = album_name.clone();
                        let first_track  = tracks.first().cloned();
                        let rest: Vec<MediaInfo> = tracks.iter().skip(1).cloned().collect();

                        rsx! {
                            // Hero header
                            div {
                                style: "background: linear-gradient(#333 0%, #121212 100%);",
                                div { class: "sp-hero",
                                    Cover { src: cover.clone(), class: "sp-hero-cover".to_string(), emoji_size: "5rem".to_string() }
                                    div { class: "sp-hero-info",
                                        span { class: "sp-hero-type", "Album" }
                                        h1 { class: "sp-hero-title", "{an}" }
                                        div { class: "sp-hero-sub",
                                            "{artist_label} • {tracks.len()} titre(s)"
                                        }
                                    }

                                }
                                // Action row
                                div { class: "sp-actions",
                                    button {
                                        class: "sp-btn-play-big",
                                        onclick: {
                                            let tx = cmd_tx.clone();
                                            let ft = first_track.clone();
                                            let r  = rest.clone();
                                            move |_| {
                                                if let Some(ref t) = ft {
                                                    current_audio.set(Some(t.clone()));
                                                    tx.send(Command::Play(t.id)).unwrap();
                                                    *queue.write() = r.clone();
                                                }
                                            }
                                        },
                                        "▶"
                                    }
                                    button {
                                        class: "sp-btn-ghost",
                                        onclick: move |_| show_playlist_manager.set(true),
                                        "📂 Playlists"
                                    }
                                    button {
                                        class: "sp-btn-ghost",
                                        onclick: {
                                            let tx = cmd_tx.clone();
                                            let album_name = an.clone();
                                            move |_| {
                                                let album_path = format!("./media/music/album/{}", album_name);
                                                tx.send(Command::RenameAlbumTracks(album_path)).unwrap();
                                            }
                                        },
                                        "🏷️ Renommer"
                                    }
                                    button {
                                        class: "sp-btn-ghost",
                                        onclick: move |_| {
                                            playlist_url.set(String::new());
                                            show_download_modal.set(true);
                                        },
                                        "⬇ Télécharger"
                                    }
                                }
                            }

                            // Track table
                            div { class: "sp-tracklist",
                                // Header row
                                div { class: "sp-tracklist-header",
                                    span { "#" }
                                    span { "Titre" }
                                    span { "Artiste" }
                                    span { "" }
                                    span { style: "text-align:right; padding-right: 8px;", "⏱" }
                                }

                                for (idx, item) in tracks.iter().enumerate() {
                                    {
                                        let is_playing   = current_audio().as_ref().map(|c| c.id) == Some(item.id);
                                        let is_menu_open = adding_media_to_playlist() == Some(item.id);
                                        let z_idx        = if is_menu_open { 100i32 } else { 0i32 };
                                        let num_class    = if is_playing { "sp-track-num playing" } else { "sp-track-num" };
                                        let row_class    = if is_playing { "sp-track-row playing" } else { "sp-track-row" };
                                        let name_class   = if is_playing { "sp-track-name playing" } else { "sp-track-name" };
                                        let track_cover  = cover.clone();

                                        rsx! {
                                            div {
                                                class: "{row_class}",
                                                style: "z-index: {z_idx};",
                                                onclick: {
                                                    let track = item.clone();
                                                    let tx    = cmd_tx.clone();
                                                    let mut h = plugin_history.clone();
                                                    move |_| {
                                                        h.write().insert(0, "...".to_string());
                                                        current_audio.set(Some(track.clone()));
                                                        tx.send(Command::Play(track.id)).unwrap();
                                                        if let Some(ref a) = track.artist {
                                                            let _ = tx.send(Command::GetArtistMetadataFromPlugin(a.clone()));
                                                        }
                                                    }
                                                },

                                                // Col 1: number / speaker
                                                div { class: "{num_class}",
                                                    if is_playing { "♫" } else { "{idx + 1}" }
                                                }

                                                // Col 2: mini art + title
                                                div { class: "sp-track-title-cell",
                                                    Cover { src: track_cover, class: "sp-track-mini-art".to_string(), emoji_size: "1rem".to_string() }
                                                    div {
                                                        div { class: "{name_class}",
                                                            "{item.title.as_deref().unwrap_or(&item.path)}"
                                                        }
                                                    }
                                                }

                                                // Col 3: artist
                                                div { class: "sp-track-album-col",
                                                    "{item.artist.as_deref().unwrap_or(\"Artiste inconnu\")}"
                                                }

                                                // Col 4: action buttons (appear on hover)
                                                div { style: "position: relative;",
                                                    div { class: "sp-track-actions",
                                                        button {
                                                            class: "sp-icon-btn",
                                                            title: "Ajouter à la file",
                                                            onclick: {
                                                                let track = item.clone();
                                                                move |evt: Event<MouseData>| {
                                                                    evt.stop_propagation();
                                                                    queue.write().push(track.clone());
                                                                }
                                                            },
                                                            "⊕"
                                                        }
                                                        button {
                                                            class: "sp-icon-btn",
                                                            title: "Sauvegarder dans playlist",
                                                            onclick: {
                                                                let id = item.id;
                                                                move |evt: Event<MouseData>| {
                                                                    evt.stop_propagation();
                                                                    let cur = adding_media_to_playlist();
                                                                    adding_media_to_playlist.set(if cur == Some(id) { None } else { Some(id) });
                                                                }
                                                            },
                                                            "💾"
                                                        }
                                                    }

                                                    // Playlist dropdown
                                                    if is_menu_open {
                                                        div {
                                                            class: "sp-pl-dropdown",
                                                            onclick: |e: Event<MouseData>| e.stop_propagation(),
                                                            div { class: "sp-pl-new-input",
                                                                input {
                                                                    r#type: "text",
                                                                    value: "{new_playlist_name}",
                                                                    placeholder: "Créer une playlist...",
                                                                    oninput: move |e| new_playlist_name.set(e.value()),
                                                                }
                                                                if !new_playlist_name().is_empty() {
                                                                    div {
                                                                        class: "sp-pl-dropdown-item",
                                                                        style: "color: #1db954; font-weight: 600;",
                                                                        onclick: {
                                                                            let tx = cmd_tx.clone();
                                                                            move |_| {
                                                                                tx.send(Command::AddPlaylist(new_playlist_name())).unwrap();
                                                                                tx.send(Command::GetAllPlaylists()).unwrap();
                                                                                new_playlist_name.set(String::new());
                                                                            }
                                                                        },
                                                                        "＋ Créer \"{new_playlist_name}\""
                                                                    }
                                                                }
                                                            }
                                                            for (pl_id, pl_name) in all_playlists() {
                                                                div {
                                                                    class: "sp-pl-dropdown-item",
                                                                    onclick: {
                                                                        let pid = pl_id;
                                                                        let mid = item.id;
                                                                        let tx  = cmd_tx.clone();
                                                                        let refresh_playlist = open_playlist() == Some(pid);
                                                                        move |_| {
                                                                            if tx.send(Command::AddMediaToPlaylist(mid, pid)).is_err() {
                                                                                eprintln!("Unable to add track to playlist");
                                                                            } else if refresh_playlist
                                                                                && tx.send(Command::GetMediaFromPlaylist(pid)).is_err()
                                                                            {
                                                                                eprintln!("Unable to refresh playlist after adding track");
                                                                            }
                                                                            adding_media_to_playlist.set(None);
                                                                        }
                                                                    },
                                                                    "📂 {pl_name}"
                                                                }
                                                            }
                                                        }
                                                    }
                                                }

                                                // Col 5: duration
                                                div { class: "sp-track-dur",
                                                    if let Some(dur) = item.duration {
                                                        { format!("{}:{:02}", dur as u32 / 60, dur as u32 % 60) }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                }
            }

        }



        // ══════════════════════════════════════════════════════════════════════
        // PLAYLIST download MODAL
        // ══════════════════════════════════════════════════════════════════════
        if show_download_modal() {
            div {
                class: "sp-modal-overlay",
                onclick: move |_| show_download_modal.set(false),

                div {
                    class: "sp-modal",
                    onclick: |e| e.stop_propagation(),

                    h2 { "Télécharger une playlist" }

                    p {
                        style: "color: #b3b3b3; font-size: 0.85rem; margin-bottom: 16px;",
                        "Collez un lien YouTube ou YouTube Music."
                    }

                    input {
                        r#type: "text",
                        value: "{playlist_url}",
                        placeholder: "https://music.youtube.com/playlist?list=...",
                        oninput: move |e| playlist_url.set(e.value()),
                    }

                    div {
                        class: "sp-modal-footer",
                        style: "display: flex; justify-content: flex-end; gap: 10px;",

                        button {
                            class: "sp-btn-secondary",
                            onclick: move |_| show_download_modal.set(false),
                            "Annuler"
                        }

                        button {
                            class: "sp-btn-primary",

                            disabled: playlist_url().trim().is_empty(),

                            onclick: {
                                let tx = cmd_tx.clone();

                                move |_| {
                                    let url = playlist_url().trim().to_string();

                                    if url.is_empty() {
                                        return;
                                    }

                                    show_download_modal.set(false);
                                    playlist_url.set(String::new());

                                    let download_tx = tx.clone();
                                    std::thread::spawn(move || {
                                        let rt = tokio::runtime::Runtime::new().unwrap();

                                        rt.block_on(async move {
                                            let downloader = MusicDownloader::new();

                                            downloader.download(vec![url], None).await;
                                        });

                                        // Refresh the library after downloading
                                        let _ = download_tx.send(Command::Reload());
                                    });
                                }
                            },

                            "Télécharger"
                        }
                    }
                }
            }
        }

        // ══════════════════════════════════════════════════════════════════════
        // PLAYLIST MANAGER MODAL
        // ══════════════════════════════════════════════════════════════════════
        if show_playlist_manager() {
            div {
                class: "sp-modal-overlay",
                onclick: move |_| show_playlist_manager.set(false),
                div {
                    class: "sp-modal",
                    onclick: |e| e.stop_propagation(),
                    h2 { "Mes Playlists" }

                    div { style: "display: flex; gap: 10px; margin-bottom: 16px;",
                        input {
                            r#type: "text",
                            value: "{new_playlist_name}",
                            placeholder: "Nom de la playlist...",
                            oninput: move |e| new_playlist_name.set(e.value()),
                        }
                        button {
                            class: "sp-btn-primary",
                            style: "white-space: nowrap;",
                            onclick: {
                                let tx = cmd_tx.clone();
                                move |_| {
                                    if !new_playlist_name().is_empty() {
                                        tx.send(Command::AddPlaylist(new_playlist_name())).unwrap();
                                        tx.send(Command::GetAllPlaylists()).unwrap();
                                        new_playlist_name.set(String::new());
                                    }
                                }
                            },
                            "Créer"
                        }
                    }

                    div { style: "max-height: 300px; overflow-y: auto;",
                        for (id, name) in all_playlists() {
                            div {
                                style: "display: flex; align-items: center; justify-content: space-between; padding: 10px 0; border-bottom: 1px solid #333;",
                                div {
                                    style: "cursor: pointer; flex: 1; font-size: 0.9rem;",
                                    onclick: {
                                        let pid = id; let pname = name.clone(); let tx = cmd_tx.clone();
                                        let mut selected_playlist = open_playlist;
                                        let mut playlist_media_ids = loaded_ids_signal;
                                        move |_| {
                                            selected_playlist.set(Some(pid));
                                            playlist_media_ids.set(Vec::new());
                                            let _ = tx.send(Command::GetMediaFromPlaylist(pid));
                                            open_album.set(Some(pname.clone()));
                                            show_playlist_manager.set(false);
                                        }
                                    },
                                    "📂 {name}"
                                }
                                button {
                                    class: "sp-icon-btn",
                                    style: "color: #e74c3c;",
                                    onclick: {
                                        let pid = id; let tx = cmd_tx.clone();
                                        move |e: Event<MouseData>| {
                                            e.stop_propagation();
                                            tx.send(Command::DeletePlaylist(pid)).unwrap();
                                            tx.send(Command::GetAllPlaylists()).unwrap();
                                        }
                                    },
                                    "🗑"
                                }
                            }
                        }
                        if all_playlists().is_empty() {
                            div { style: "color: #555; text-align: center; padding: 20px; font-size: 0.875rem;",
                                "Aucune playlist créée."
                            }
                        }
                    }

                    div { class: "sp-modal-footer",
                        button {
                            class: "sp-btn-secondary",
                            onclick: move |_| show_playlist_manager.set(false),
                            "Fermer"
                        }
                    }
                }
            }

        }
    }
}

#[cfg(test)]
mod tests {
    use super::{tracks_for_artist, tracks_for_playlist};
    use crate::media::data::{MediaInfo, MediaType};

    fn audio(id: i64) -> MediaInfo {
        MediaInfo {
            id,
            path: format!("media/music/album/Test/{id}.mp3"),
            title: Some(format!("Track {id}")),
            artist: None,
            duration: None,
            media_type: MediaType::Audio,
            last_position: 0.0,
            tags: Vec::new(),
        }
    }

    #[test]
    fn playlist_tracks_follow_playlist_order_and_skip_missing_media() {
        let tracks = vec![audio(1), audio(2)];
        let playlist_tracks = tracks_for_playlist(&tracks, &[2, 99, 1]);

        assert_eq!(
            playlist_tracks.iter().map(|track| track.id).collect::<Vec<_>>(),
            vec![2, 1]
        );
    }

    #[test]
    fn artist_tracks_match_without_case_sensitivity() {
        let mut track = audio(1);
        track.artist = Some("Example Artist".to_string());
        let tracks = vec![track, audio(2)];

        assert_eq!(tracks_for_artist(&tracks, "example artist").len(), 1);
    }
}
