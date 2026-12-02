use super::music::{album_from_path, extract_cover_base64};
use super::types::{MusicPlayback, PlayMode, PluginHistory};
use super::utils::make_url;
use crate::media::data::{MediaInfo, MediaType};
use crate::threading::command::Command;
use dioxus::prelude::*;
use rand::Rng;

const CSS_PLAYER: &str = r#"
.sp-player {
    position: fixed;
    left: 0;
    bottom: 0;
    width: 100%;
    height: 90px;
    background: #181818;
    border-top: 1px solid #282828;
    display: grid;
    grid-template-columns: 1fr 2fr 1fr;
    align-items: center;
    padding: 0 16px;
    z-index: 1000;
    color: #fff;
    font-family: 'Circular', 'Helvetica Neue', Helvetica, Arial, sans-serif;
}
.sp-now-playing { display: flex; align-items: center; gap: 12px; min-width: 0; }
.sp-np-art {
    width: 56px; height: 56px; border-radius: 4px; background: #333;
    flex-shrink: 0; overflow: hidden; display: flex; align-items: center;
    justify-content: center; position: relative;
}
.sp-np-art img {
    position: absolute; top: 0; left: 0; width: 100%; height: 100%;
    object-fit: cover;
}
.sp-np-text { min-width: 0; flex: 1; }
.sp-np-title {
    font-size: .875rem; font-weight: 500; color: #fff; white-space: nowrap;
    overflow: hidden; text-overflow: ellipsis;
}
.sp-np-artist { font-size: .75rem; color: #b3b3b3; margin-top: 2px; }
.sp-np-playlist-control { position: relative; flex-shrink: 0; }
.sp-add-playlist-btn {
    width: 28px; height: 28px; border: 1px solid #555; border-radius: 50%;
    background: transparent; color: #b3b3b3; cursor: pointer; font-size: 1rem;
}
.sp-add-playlist-btn:hover { border-color: #1db954; color: #1db954; }
.sp-player-playlist-menu {
    position: absolute; bottom: calc(100% + 10px); left: 0; width: 220px;
    max-height: 260px; overflow-y: auto; background: #282828; border-radius: 8px;
    box-shadow: 0 16px 48px rgba(0,0,0,.8); padding: 6px; z-index: 3000;
    border: 1px solid rgba(255,255,255,.1);
}
.sp-player-playlist-menu-title {
    padding: 8px 10px; color: #b3b3b3; font-size: .75rem; font-weight: 700;
}
.sp-player-playlist-menu button {
    width: 100%; padding: 9px 10px; border: 0; border-radius: 4px;
    background: transparent; color: #fff; text-align: left; cursor: pointer;
}
.sp-player-playlist-menu button:hover { background: rgba(255,255,255,.1); }
.sp-player-playlist-empty { padding: 8px 10px; color: #888; font-size: .8rem; }
.sp-controls { display: flex; flex-direction: column; align-items: center; gap: 6px; }
.sp-ctrl-btns { display: flex; align-items: center; gap: 16px; }
.sp-ctrl-btn {
    background: none; border: none; color: #b3b3b3; cursor: pointer;
    font-size: 1rem; display: flex; align-items: center; padding: 4px;
    border-radius: 50%;
}
.sp-ctrl-btn:hover { color: #fff; }
.sp-ctrl-btn.active { color: #1db954; }
.sp-controls audio {
    width: 100%; max-width: 480px; height: 36px;
    filter: invert(1) hue-rotate(90deg) saturate(.6); outline: none;
}
.sp-extra-ctrl { display: flex; align-items: center; justify-content: flex-end; gap: 10px; }
.sp-queue-popup {
    position: absolute; bottom: 100px; left: 16px; width: 320px;
    max-height: 400px; overflow-y: auto; background: #282828; border-radius: 8px;
    box-shadow: 0 16px 48px rgba(0,0,0,.8); padding: 12px; z-index: 2000;
    border: 1px solid rgba(255,255,255,.1);
}
.sp-queue-popup::-webkit-scrollbar { width: 4px; }
.sp-queue-popup::-webkit-scrollbar-thumb { background: #555; border-radius: 2px; }
@media (max-width: 650px) {
    .sp-player { grid-template-columns: 1fr 1fr; }
    .sp-extra-ctrl { display: none; }
}
"#;

#[component]
pub fn PersistentMusicPlayer() -> Element {
    let cmd_tx = use_context::<std::sync::mpsc::Sender<Command>>();
    let list_signal = use_context::<Signal<Vec<MediaInfo>>>();
    let root_path_signal = use_context::<Signal<String>>();
    let playlists = use_context::<Signal<Vec<(i64, String)>>>();
    let plugin_history = use_context::<PluginHistory>().0;
    let playback = use_context::<MusicPlayback>();
    let mut current_audio = playback.current_audio;
    let mut play_mode = playback.play_mode;
    let mut queue = playback.queue;
    let open_album = playback.open_album;
    let open_playlist = playback.open_playlist;
    let mut show_queue_popup = use_signal(|| false);
    let mut show_playlist_menu = use_signal(|| false);
    let root_path = root_path_signal();
    let current_track = current_audio();
    let np_cover = current_track.as_ref().and_then(|track| {
        let album = album_from_path(&track.path);
        let album_tracks: Vec<_> = list_signal()
            .into_iter()
            .filter(|item| {
                item.media_type == MediaType::Audio && album_from_path(&item.path) == album
            })
            .collect();
        extract_cover_base64(&album_tracks)
    });

    rsx! {
        style { "{CSS_PLAYER}" }
        div { class: "sp-player",
            div { class: "sp-now-playing",
                if let Some(ref track) = current_track {
                    div { class: "sp-np-art",
                        span { "💿" }
                        if let Some(ref cover) = np_cover {
                            img { src: "{cover}" }
                        }
                    }
                    div { class: "sp-np-text",
                        div { class: "sp-np-title", "{track.title.as_deref().unwrap_or(&track.path)}" }
                        div { class: "sp-np-artist", "{track.artist.as_deref().unwrap_or(\"Artiste inconnu\")}" }
                    }
                    div { class: "sp-np-playlist-control",
                        button {
                            class: "sp-add-playlist-btn",
                            title: "Ajouter ce titre à une playlist",
                            onclick: move |_| show_playlist_menu.set(!show_playlist_menu()),
                            "＋"
                        }
                        if show_playlist_menu() {
                            div { class: "sp-player-playlist-menu",
                                div { class: "sp-player-playlist-menu-title", "Ajouter à une playlist" }
                                if playlists().is_empty() {
                                    div { class: "sp-player-playlist-empty", "Aucune playlist disponible" }
                                }
                                for (playlist_id, playlist_name) in playlists() {
                                    button {
                                        onclick: {
                                            let tx = cmd_tx.clone();
                                            let track_id = track.id;
                                            let refresh_playlist = open_playlist() == Some(playlist_id);
                                            let mut show_playlist_menu = show_playlist_menu;
                                            move |evt: Event<MouseData>| {
                                                evt.stop_propagation();
                                                if tx.send(Command::AddMediaToPlaylist(track_id, playlist_id)).is_err() {
                                                    eprintln!("Unable to add track to playlist");
                                                } else if refresh_playlist
                                                    && tx.send(Command::GetMediaFromPlaylist(playlist_id)).is_err()
                                                {
                                                    eprintln!("Unable to refresh playlist after adding track");
                                                }
                                                show_playlist_menu.set(false);
                                            }
                                        },
                                        "{playlist_name}"
                                    }
                                }
                            }
                        }
                    }
                    if !queue().is_empty() {
                        div {
                            style: "position: relative; cursor: help;",
                            onmouseenter: move |_| show_queue_popup.set(true),
                            onmouseleave: move |_| show_queue_popup.set(false),
                            span {
                                style: "background: #1db954; color: #000; border-radius: 10px; padding: 2px 8px; font-size: 0.75rem; font-weight: 700;",
                                "⏭ {queue().len()}"
                            }
                            if show_queue_popup() {
                                div { class: "sp-queue-popup",
                                    div { style: "font-weight: 700; margin-bottom: 10px; font-size: 0.875rem;", "File d'attente" }
                                    for (index, song) in queue().iter().enumerate() {
                                        div { style: "display: flex; gap: 10px; padding: 6px 0; border-bottom: 1px solid #333; font-size: 0.85rem; color: #ccc;",
                                            span { style: "color: #555; font-family: monospace; min-width: 20px;", "{index + 1}." }
                                            span { style: "white-space: nowrap; overflow: hidden; text-overflow: ellipsis;",
                                                "{song.title.as_deref().unwrap_or(&song.path)}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                } else {
                    div { style: "color: #555; font-size: 0.85rem;", "Aucune lecture en cours" }
                }
            }

            div { class: "sp-controls",
                div { class: "sp-ctrl-btns",
                    button {
                        class: if play_mode() == PlayMode::StopAtEnd { "sp-ctrl-btn" } else { "sp-ctrl-btn active" },
                        title: "Mode de lecture",
                        onclick: move |_| play_mode.set(play_mode().next()),
                        match play_mode() {
                            PlayMode::StopAtEnd => "⏹",
                            PlayMode::Sequential => "⏭",
                            PlayMode::Random => "🔀",
                            PlayMode::Loop => "🔁",
                        }
                    }
                    if current_audio().is_some() {
                        button {
                            class: "sp-ctrl-btn",
                            title: "Arrêter",
                            onclick: move |_| current_audio.set(None),
                            "⏹"
                        }
                    }
                    if !queue().is_empty() {
                        button {
                            class: "sp-ctrl-btn",
                            style: "color: #e74c3c;",
                            title: "Vider la file",
                            onclick: move |_| queue.write().clear(),
                            "🗑"
                        }
                    }
                }
                if let Some(ref track) = current_track {
                    audio {
                        controls: true,
                        autoplay: true,
                        src: "{make_url(&track.path, &root_path)}",
                        r#loop: play_mode() == PlayMode::Loop,
                        onended: {
                            let cmd_tx = cmd_tx.clone();
                            move |_| {
                                if !queue().is_empty() {
                                    let next = queue.write().remove(0);
                                    current_audio.set(Some(next.clone()));
                                    let _ = cmd_tx.send(Command::Play(next.id));
                                    let _ = cmd_tx.send(Command::GetArtistMetadataFromPlugin(next.path));
                                    return;
                                }

                                let audios: Vec<MediaInfo> = list_signal()
                                    .into_iter()
                                    .filter(|item| item.media_type == MediaType::Audio)
                                    .filter(|item| {
                                        open_album()
                                            .as_deref()
                                            .map(|album| album_from_path(&item.path) == album)
                                            .unwrap_or(true)
                                    })
                                    .collect();
                                let track_id = current_audio()
                                    .as_ref()
                                    .map(|item| item.id)
                                    .unwrap_or(0);

                                match play_mode() {
                                    PlayMode::StopAtEnd => current_audio.set(None),
                                    PlayMode::Loop => {}
                                    PlayMode::Sequential => {
                                        if let Some(index) =
                                            audios.iter().position(|item| item.id == track_id)
                                        {
                                            if let Some(next) = audios.get(index + 1) {
                                                current_audio.set(Some(next.clone()));
                                                let _ = cmd_tx.send(Command::Play(next.id));
                                            } else {
                                                current_audio.set(None);
                                            }
                                        }
                                    }
                                    PlayMode::Random => {
                                        if !audios.is_empty() {
                                            let mut rng = rand::thread_rng();
                                            let next =
                                                audios[rng.gen_range(0..audios.len())].clone();
                                            current_audio.set(Some(next.clone()));
                                            let _ = cmd_tx.send(Command::Play(next.id));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            div { class: "sp-extra-ctrl",
                div { style: "color: #b3b3b3; font-size: 0.75rem; max-width: 180px; text-align: right; white-space: nowrap; overflow: hidden; text-overflow: ellipsis;",
                    "{plugin_history().first().cloned().unwrap_or_default()}"
                }
            }
        }
    }
}
