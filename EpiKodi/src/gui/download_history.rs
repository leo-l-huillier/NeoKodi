
use dioxus::prelude::*;

use crate::gui::route::Route;
use crate::gui::types::DownloadQueue;
use crate::music_download::downloader::DownloadProgress;
use crate::music_download::history;
use crate::threading::command::Command;
use std::collections::HashSet;
use std::sync::mpsc;

const CSS_HISTORY: &str = r#"
.history-page {
    height: 100%;
    overflow-y: auto;
    overflow-x: hidden;
    box-sizing: border-box;
    padding: 32px;
    background: #121212;
    color: #fff;
    font-family: 'Circular', 'Helvetica Neue', Helvetica, Arial, sans-serif;
}

.history-page::-webkit-scrollbar {
    width: 8px;
}

.history-page::-webkit-scrollbar-track {
    background: #121212;
}

.history-page::-webkit-scrollbar-thumb {
    background: #444;
    border-radius: 8px;
}

.history-page::-webkit-scrollbar-thumb:hover {
    background: #666;
}

.history-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 32px;
}

.history-header h1 {
    font-size: 2rem;
    font-weight: 800;
}

.history-back {
    color: #b3b3b3;
    text-decoration: none;
    font-size: 0.9rem;
}

.history-back:hover {
    color: #fff;
}

.download-section {
    background: #181818;
    padding: 24px;
    border-radius: 12px;
    margin-bottom: 32px;
}

.download-section h2,
.history-section h2 {
    font-size: 1.25rem;
    margin-bottom: 16px;
}

.download-description {
    color: #b3b3b3;
    font-size: 0.85rem;
    margin-bottom: 16px;
}

.download-input-row {
    display: flex;
    gap: 12px;
}

.download-input {
    flex: 1;
    min-width: 0;
    padding: 12px 16px;
    background: #282828;
    border: 1px solid #444;
    border-radius: 6px;
    color: #fff;
    font-size: 0.9rem;
    outline: none;
}

.download-input:focus {
    border-color: #1db954;
}

.download-input::placeholder {
    color: #777;
}

.download-button {
    padding: 12px 24px;
    background: #1db954;
    color: #000;
    border: none;
    border-radius: 24px;
    font-weight: 700;
    cursor: pointer;
    white-space: nowrap;
}

.download-button:hover:not(:disabled) {
    background: #1ed760;
}

.download-button:disabled {
    opacity: 0.5;
    cursor: not-allowed;
}

.download-status {
    margin-top: 16px;
    font-size: 0.85rem;
    color: #b3b3b3;
}

.history-count {
    color: #777;
    font-size: 0.85rem;
    margin-bottom: 16px;
}

.history-list {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
    gap: 16px;
}

.history-item {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 12px;
    min-width: 0;
    padding: 12px;
    background: #181818;
    border-radius: 12px;
    transition: background 0.2s, transform 0.2s;
}

.history-item:hover {
    background: #282828;
    transform: translateY(-2px);
}

.history-icon {
    width: 100%;
    aspect-ratio: 16 / 9;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    background: #282828;
    border-radius: 6px;
    font-size: 2rem;
}

.history-thumbnail {
    width: 100%;
    aspect-ratio: 16 / 9;
    height: auto;
    flex-shrink: 0;
    object-fit: cover;
    border-radius: 6px;
    background: #282828;
}

.history-url {
    color: #b3b3b3;
    font-size: 0.85rem;
    overflow-wrap: anywhere;
}

.history-empty {
    padding: 48px 20px;
    text-align: center;
    background: #181818;
    border-radius: 12px;
    color: #777;
}

.queue-list { display: flex; flex-direction: column; gap: 8px; margin-top: 16px; }
.queue-item { padding: 10px 12px; background: #282828; border-radius: 6px; color: #b3b3b3; overflow-wrap: anywhere; font-size: .85rem; }
.progress-track { height: 8px; background: #333; border-radius: 8px; overflow: hidden; margin-top: 12px; }
.progress-fill { height: 100%; background: #1db954; transition: width .2s ease; }
.progress-stats { display: flex; flex-wrap: wrap; gap: 16px; margin-top: 12px; color: #b3b3b3; font-size: .82rem; }
.history-empty h3 {
    color: #fff;
    margin-bottom: 8px;
}

@media (max-width: 650px) {
    .download-input-row {
        flex-direction: column;
    }

    .download-button {
        width: 100%;
    }

    .history-header {
        align-items: flex-start;
        gap: 16px;
        flex-direction: column;
    }
}
"#;

fn load_download_history() -> Vec<history::DownloadHistoryEntry> {
    order_download_history(history::load_entries())
}

fn order_download_history(
    mut entries: Vec<history::DownloadHistoryEntry>,
) -> Vec<history::DownloadHistoryEntry> {
    entries.reverse();
    let mut seen_legacy_playlists = HashSet::new();
    let mut has_unnamed_legacy_downloads = false;
    let mut ordered = Vec::new();

    for mut entry in entries {
        if !entry.track_urls.is_empty() {
            ordered.push(entry);
        } else if entry.playlist_name.trim().is_empty() {
            if !has_unnamed_legacy_downloads {
                has_unnamed_legacy_downloads = true;
                entry.playlist_name = "Anciens téléchargements".to_string();
                entry.artist_name.clear();
                entry.track_title.clear();
                ordered.push(entry);
            }
        } else {
            let key = format!(
                "{}\0{}",
                entry.playlist_name.trim().to_lowercase(),
                entry.artist_name.trim().to_lowercase()
            );
            if seen_legacy_playlists.insert(key) {
                entry.track_title.clear();
                ordered.push(entry);
            }
        }
    }

    ordered
}

fn queued_playlists(queue: Vec<String>, progress: &DownloadProgress) -> Vec<String> {
    if progress.playlist_url.is_empty() {
        return queue;
    }

    let mut active_playlist_removed = false;
    queue
        .into_iter()
        .filter(|url| {
            if !active_playlist_removed && url.trim() == progress.playlist_url.trim() {
                active_playlist_removed = true;
                false
            } else {
                true
            }
        })
        .collect()
}

#[component]
pub fn DownloadHistory() -> Element {
    rsx! { crate::gui::music::MusicPage { show_downloads: true, show_artists: false } }
}

#[component]
pub fn DownloadHistoryContent() -> Element {
    let mut playlist_url = use_signal(String::new);
    let mut downloads = use_signal(load_download_history);
    let mut status = use_signal(String::new);
    let mut queue = use_context::<DownloadQueue>().0;
    let mut progress = use_context::<Signal<DownloadProgress>>();
    let cmd_tx = use_context::<mpsc::Sender<Command>>();

    let history_progress = progress;
    use_effect(move || {
        let _ = history_progress();
        downloads.set(load_download_history());
    });

    // print queue 
    // queue.with(|q| {
    //     println!("Current download queue: {:?}", q);
    // });

    let current_progress = progress();
    let upcoming_playlists = queued_playlists(queue(), &current_progress);
    let percentage = if current_progress.total_tracks == 0 {
        0
    } else {
        (current_progress.current_track * 100 / current_progress.total_tracks).min(100)
    };

    rsx! {
        style { "{CSS_HISTORY}" }
        div {
            class: "history-page",
            div {
                class: "history-header",
                div {
                    h1 { "Téléchargements" }
                    p {
                        style: "color: #b3b3b3; margin-top: 8px;",
                        "Ajoutez plusieurs playlists : elles seront téléchargées l'une après l'autre."
                    }
                }
                Link {
                    to: Route::Music {},
                    class: "history-back",
                    "← Retour aux albums"
                }
            }

            div {
                class: "download-section",
                h2 { "File de téléchargement" }
                p {
                    class: "download-description",
                    "Les playlists sont traitées séquentiellement, et les titres d'une playlist sont téléchargés un par un. Vous pouvez continuer à ajouter des playlists pendant un téléchargement."
                }
                div {
                    class: "download-input-row",
                    input {
                        class: "download-input",
                        r#type: "text",
                        placeholder: "https://music.youtube.com/playlist?list=...",
                        value: "{playlist_url}",
                        oninput: move |event| playlist_url.set(event.value())
                    }
                    button {
                        class: "download-button",
                        disabled: playlist_url().trim().is_empty(),
                        onclick: move |_| {
                            let url = playlist_url().trim().to_string();

                            if url.is_empty() {
                                return;
                            }

                            queue.with_mut(|items| items.push(url.clone()));

                            match cmd_tx.send(Command::QueueDownloadPlaylist(url.clone())) {
                                Ok(()) => {
                                    playlist_url.set(String::new());
                                    status.set("Playlist envoyée à la file du media thread".to_string());
                                }
                                Err(error) => {
                                    status.set(format!("Impossible d'envoyer la commande : {}", error));
                                }
                            }
                        },
                        "＋ Ajouter à la file"
                    }
                }

                if !status().is_empty() {
                    p { class: "download-status", "{status}" }
                }

                h2 { style: "margin-top: 24px;", "Playlist en cours" }
                if current_progress.playlist_url.is_empty() {
                    p { class: "download-description", "Aucune playlist en cours." }
                } else {
                    if current_progress.playlist_name.is_empty() {
                        p { class: "download-description", "Récupération des informations de la playlist..." }
                    } else {
                        p {
                            style: "color: #fff; overflow-wrap: anywhere;",
                            "{current_progress.playlist_name} — {current_progress.artist_name}"
                        }
                    }
                    p { class: "download-description", "{current_progress.status}" }
                    if current_progress.total_tracks > 0 {
                        p { class: "download-description", "Titre {current_progress.current_track} / {current_progress.total_tracks} — {current_progress.current_track_title}" }
                        div { class: "progress-track", div { class: "progress-fill", style: "width: {percentage}%" } }
                    }
                    div {
                        class: "progress-stats",
                        span { "✓ {current_progress.downloaded} téléchargé(s)" }
                        span { "✕ {current_progress.failed} échec(s)" }
                        span { "↷ {current_progress.skipped} ignoré(s)" }
                    }
                }

                h2 { style: "margin-top: 24px;", "À venir ({upcoming_playlists.len()})" }
                if upcoming_playlists.is_empty() {
                    p { class: "download-description", "Aucune playlist en attente." }
                } else {
                    div {
                        class: "queue-list",
                        for (index, url) in upcoming_playlists.iter().enumerate() {
                            div { key: "{index}-{url}", class: "queue-item", "{index + 1}. {url}" }
                        }
                    }
                }
            }

            div {
                class: "history-section",
                h2 { "Historique des téléchargements" }
                p { class: "history-count", "{downloads().len()} playlist(s) téléchargée(s)" }
                if downloads().is_empty() {
                    div {
                        class: "history-empty",
                        h3 { "Aucun téléchargement" }
                        p { "Les playlists téléchargées apparaîtront ici." }
                    }
                } else {
                    div {
                        class: "history-list",
                        for (index, entry) in downloads().iter().enumerate() {
                            div {
                                key: "{index}",
                                class: "history-item",
                                if !entry.thumbnail_url.is_empty() {
                                    img {
                                        class: "history-thumbnail",
                                        src: "{entry.thumbnail_url}",
                                        alt: "Miniature de {entry.playlist_name}"
                                    }
                                } else {
                                    div { class: "history-icon", "🎵" }
                                }
                                div {
                                    style: "min-width: 0; flex: 1;",
                                    div {
                                        style: "font-weight: 600; margin-bottom: 5px;",
                                        if entry.playlist_name.is_empty() {
                                            "Ancien téléchargement"
                                        } else {
                                            "{entry.playlist_name}"
                                        }
                                    }
                                    div { class: "history-url",
                                        if !entry.artist_name.is_empty() {
                                            if entry.track_urls.is_empty() {
                                                "{entry.artist_name}"
                                            } else {
                                                "{entry.artist_name} — {entry.track_urls.len()} titre(s)"
                                            }
                                        }
                                        if entry.artist_name.is_empty() {
                                            "Nom indisponible pour cette ancienne entrée"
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

#[cfg(test)]
mod tests {
    use super::{order_download_history, queued_playlists};
    use crate::music_download::downloader::DownloadProgress;
    use crate::music_download::history::DownloadHistoryEntry;

    #[test]
    fn active_playlist_is_removed_from_upcoming_queue_once() {
        let playlist = "https://music.youtube.com/playlist?list=abc";
        let progress = DownloadProgress {
            playlist_url: playlist.to_string(),
            status: "Préparation de la playlist".to_string(),
            ..Default::default()
        };

        assert_eq!(
            queued_playlists(vec![playlist.to_string(), playlist.to_string()], &progress),
            vec![playlist.to_string()]
        );
    }

    #[test]
    fn completed_playlist_does_not_reappear_in_upcoming_queue() {
        let playlist = "https://music.youtube.com/playlist?list=abc";
        let progress = DownloadProgress {
            playlist_url: playlist.to_string(),
            status: "Playlist terminée".to_string(),
            ..Default::default()
        };

        assert_eq!(
            queued_playlists(vec![playlist.to_string()], &progress),
            Vec::<String>::new()
        );
    }

    #[test]
    fn history_is_newest_first_and_groups_legacy_tracks_by_playlist() {
        let legacy_track = |url: &str, playlist_name: &str| DownloadHistoryEntry {
            url: url.to_string(),
            track_title: "Track".to_string(),
            playlist_name: playlist_name.to_string(),
            artist_name: "Artist".to_string(),
            ..Default::default()
        };
        let newest_playlist = DownloadHistoryEntry {
            url: "playlist-new".to_string(),
            playlist_name: "Newest".to_string(),
            track_urls: vec!["track-new-1".to_string(), "track-new-2".to_string()],
            ..Default::default()
        };

        let ordered = order_download_history(vec![
            legacy_track("old-1", "Older"),
            legacy_track("new-1", "Recent"),
            legacy_track("new-2", "Recent"),
            newest_playlist.clone(),
        ]);
        let mut recent_playlist = legacy_track("new-2", "Recent");
        recent_playlist.track_title.clear();
        let mut older_playlist = legacy_track("old-1", "Older");
        older_playlist.track_title.clear();

        assert_eq!(
            ordered,
            vec![
                newest_playlist,
                recent_playlist,
                older_playlist,
            ]
        );
    }
}
