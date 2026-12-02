use dioxus::prelude::*;

use std::sync::{mpsc, OnceLock};
use tokio::sync::broadcast;

use crate::threading::command::{Command, Event};
use crate::threading::media_thread::launch_media_thread;

use crate::gui::types::{DownloadQueue, LibraryScanStatus, MusicPlayback, PlayMode, PluginHistory};
use crate::gui::route::Route;
use crate::media::data::MediaInfo;
use crate::music_download::downloader::DownloadProgress;

use crate::config::AppConfig;
use crate::iptv::parser::TVChannel;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

pub static RELOAD_SIGNAL: OnceLock<broadcast::Sender<()>> = OnceLock::new();

fn startup_commands() -> Vec<Command> {
    vec![
        Command::GetAllMedia(),
        Command::GetAllPlaylists(),
        Command::GetPluginHistory,
    ]
}

struct Backend {
    tx: mpsc::Sender<Command>,
    rx: RefCell<Option<mpsc::Receiver<Event>>>,
}

// === COMPOSANT RACINE (DÉPLACÉ) ===
pub fn App() -> Element {
    let backend_channels = use_hook(|| {
        let (cmd_tx, cmd_rx) = mpsc::channel::<Command>();
        let (evt_tx, evt_rx) = mpsc::channel::<Event>();

        launch_media_thread(cmd_rx, evt_tx);

        for command in startup_commands() {
            let _ = cmd_tx.send(command);
        }

        Rc::new(Backend {
            tx: cmd_tx,
            rx: RefCell::new(Some(evt_rx)),
        })
    });

    use_context_provider(|| backend_channels.tx.clone());

    // États globaux
    let mut media_list = use_context_provider(|| Signal::new(Vec::<MediaInfo>::new()));
    use_context_provider(|| MusicPlayback {
        current_audio: Signal::new(None),
        play_mode: Signal::new(PlayMode::Sequential),
        queue: Signal::new(Vec::new()),
        open_album: Signal::new(None),
        open_playlist: Signal::new(None),
    });
    let mut download_progress = use_context_provider(|| Signal::new(DownloadProgress::default()));
    let mut download_queue =
        use_context_provider(|| DownloadQueue(Signal::new(Vec::<String>::new()))).0;
    let mut library_scan_status =
        use_context_provider(|| LibraryScanStatus(Signal::new(String::new()))).0;

    // Pour recevoir le contenu d'une playlist
    let mut playlists = use_context_provider(|| Signal::new(Vec::<(i64, String)>::new()));
    let mut loaded_ids = use_context_provider(|| Signal::new(Vec::<i64>::new()));
    let mut artists = use_context_provider(|| Signal::new(Vec::<String>::new()));

    // Plugin Result
    let mut plugin_result =
        use_context_provider(|| PluginHistory(Signal::new(Vec::<String>::new()))).0;

    let mut root_path_signal = use_context_provider(|| Signal::new(String::new()));
    let current_config = AppConfig::load();
    root_path_signal.set(current_config.media_path);

    if let Some(tx) = RELOAD_SIGNAL.get() {
        use_context_provider(|| tx.clone());
    }

    let mut iptv_loading = use_context_provider(|| Signal::new(false));
    let mut iptv_channels = use_context_provider(|| Signal::new(Vec::<TVChannel>::new()));

    // BOUCLE D'ÉVÉNEMENTS
    use_coroutine(|_: UnboundedReceiver<()>| {
        let backend = backend_channels.clone();
        async move {
            let mut rx_opt = backend.rx.borrow_mut();
            if let Some(rx) = rx_opt.take() {
                drop(rx_opt);
                loop {
                    while let Ok(msg) = rx.try_recv() {
                        match msg {
                            Event::MediaList(list) => {
                                media_list.set(list);
                                if backend.tx.send(Command::GetAllArtists()).is_err() {
                                    eprintln!("Unable to request artist list after media update");
                                }
                            }

                            Event::PlaylistList(list) => {
                                playlists.set(list);
                            }
                            Event::ArtistList(list) => {
                                artists.set(list);
                            }
                            Event::IDList(ids) => {
                                loaded_ids.set(ids);
                            }

                            Event::PluginDataReceived(info) => {
                                plugin_result.write().insert(0, info);
                            }

                            Event::NowPlaying(id) => println!("▶️ Lecture ID: {}", id),
                            Event::Info(info) => println!("ℹ️ Info: {:?}", info.title),
                            Event::M3UList(channels) => {
                                iptv_channels.set(channels);
                                iptv_loading.set(false);
                            }
                            Event::TracksRenamed(count, files) => {
                                println!("✅ {} tracks renamed successfully", count);
                                let tx = backend.tx.clone();
                                tx.send(Command::Reload()).unwrap();
                            }
                            Event::RenameError(err) => {
                                println!("❌ Track rename error: {}", err);
                            }
                            Event::DownloadStarted(url) => {
    println!("[UI] DownloadStarted received: '{}'", url);

    download_queue.with_mut(|items| {
        if let Some(index) = items
            .iter()
            .position(|item| item.trim() == url.trim())
        {
            let removed = items.remove(index);
            println!("[UI] Removed from queue: '{}'", removed);
        } else {
            println!("[UI] URL not found in queue: '{}'", url);
            println!("[UI] Current queue: {:?}", items);
        }
    });

    download_progress.with_mut(|p| {
        p.playlist_url = url;
        p.current_track = 0;
        p.total_tracks = 0;
        p.downloaded = 0;
        p.failed = 0;
        p.skipped = 0;
        p.status = "Préparation de la playlist".to_string();
    });
}
                            Event::DownloadProgress(update) => {
                                download_progress.set(update);
                            }
                            Event::LibraryScanFinished(result) => {
                                library_scan_status.set(match result {
                                    Ok(count) => format!("✅ Analyse terminée : {count} élément(s)"),
                                    Err(error) => format!("❌ Échec de l'analyse : {error}"),
                                });
                            }
                            _ => {}
                        }
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            }
        }
    });

    rsx! {
        div {
            Router::<Route> {}
            crate::gui::player::PersistentMusicPlayer {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::startup_commands;
    use crate::threading::command::Command;

    #[test]
    fn startup_commands_load_existing_data_without_scanning() {
        let commands = startup_commands();

        assert_eq!(commands.len(), 3);
        assert!(matches!(commands[0], Command::GetAllMedia()));
        assert!(matches!(commands[1], Command::GetAllPlaylists()));
        assert!(matches!(commands[2], Command::GetPluginHistory));
    }
}
