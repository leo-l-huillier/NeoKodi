/*
This file manages the media thread, which handles media playback commands
*/

use super::command::Command;
use super::command::Event;
use crate::library::media_library::MediaLibrary;
use crate::media::data::MediaType;

use crate::music_download::lidarr::LidarrClient;
use crate::music_download::MusicDownloader;
use crate::constants::{LIDARR_URL, LIDARR_API_KEY, LIDARR_ROOT_FOLDER, LIDARR_QUALITY_PROFILE_ID, LIDARR_METADATA_PROFILE_ID};



use crate::plugin::plugin_manager::PluginManager;

use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

pub fn launch_media_thread(cmd_rx: mpsc::Receiver<Command>, evt_tx: mpsc::Sender<Event>) {
    let library = Arc::new(Mutex::new(MediaLibrary::new()));
    let lib_thread = Arc::clone(&library);
    let mut plugin_manager = PluginManager::new();
    plugin_manager.load_plugins();
    let plugin_manager = Arc::new(Mutex::new(plugin_manager));

    // let media_thread =
    thread::spawn(move || {
        let mut library = lib_thread.lock().unwrap();
        library.init();

        // ----TESTS----
        //         let mut downloader = MusicDownloader::new();
        //                 thread::spawn(move || {
        //     // Create a tokio runtime for this thread
        //     let rt = tokio::runtime::Runtime::new().unwrap();
            
        //     rt.block_on(async move {


        //         // let lidarr = LidarrClient::new(LIDARR_URL, LIDARR_API_KEY);

        //         // lidarr.add_artist("nujabes", LIDARR_ROOT_FOLDER).await;

        //         // // Or just trigger missing downloads
        //         // lidarr.download_all_missing().await;

        //         // let downloader = MusicDownloader::new();


        //     //  downloader.clear_history();

        //         let to_download = vec![
        //         "https://music.youtube.com/playlist?list=OLAK5uy_kz-1gUDe06jW7WEaa40gcTz38rihMuAzA".to_string(),
        //         "https://music.youtube.com/playlist?list=OLAK5uy_nIJwD3RQ_TE5__OHi38nKMAzqiQO0kMbc".to_string(),
        //         "https://music.youtube.com/playlist?list=OLAK5uy_kuK1ARRMlYf4cu68la2kIUz8Ji2KIoT0c".to_string(),
        //         "".to_string(),
        //         "".to_string(),
        //         "".to_string(),
        //         "".to_string(),
        //         "".to_string(),
        //         "".to_string(),
        //         ];
        //         for url in to_download {
        //             downloader.download(vec![url], None).await;
        //         }

               

        //         // Just preview before downloading
        //        // let preview = downloader.preview_url("https://music.youtube.com/playlist?list=OLAK5uy_lpGxcgf0Q_650pmmyBiGQgG9nZ6DuzdJQ").await;

        //         // Search for an album
        //         // let results = downloader.search_albums("this is for").await;

        //         // //for title, url in results
        //         // for (title, url) in results {
        //         //      downloader.preview_url(url.as_str()).await;
        //         // }
 
                

        //         // Search + auto-preview + get URL back
        //         /*if let Some(url) = downloader.search_album_with_preview("Daft Punk").await {
        //             downloader.download(vec![url], None).await;
        //         }*/
                
               
                
        //     });
        // });

        //library.play_id(3);
        //library.update_media_status_and_time(1, PLAYING, 100.0);

        drop(library);

        let (download_queue_tx, download_queue_rx) = mpsc::channel::<String>();
        let download_events = evt_tx.clone();
        let download_library = Arc::clone(&lib_thread);
        thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async move {
                let downloader = MusicDownloader::new();
                while let Ok(url) = download_queue_rx.recv() {
                    let url_cloned = url.clone();
                     println!("[QUEUE] Starting playlist: {}", url);
                    let _ = download_events.send(Event::DownloadStarted(url.clone()));
                    let events = download_events.clone();
                    let downloaded_paths = downloader
                        .download_with_progress(vec![url], None, move |progress| {
                            let _ = events.send(Event::DownloadProgress(progress));
                        })
                        .await;

                    if !downloaded_paths.is_empty() {
                        let mut library = download_library.lock().unwrap();
                        match library.register_downloaded_audio(downloaded_paths) {
                            Ok(()) => {
                                let media_list = library.get_all_media();
                                if download_events.send(Event::MediaList(media_list)).is_err() {
                                    eprintln!("Unable to send updated media library to the UI");
                                }
                            }
                            Err(error) => {
                                eprintln!("Unable to index downloaded playlist tracks: {error}");
                            }
                        }
                    }
                     println!("[QUEUE] Finished playlist: {}", url_cloned);
                }
            });
        });

        loop {
            // TODO handle errors
            match cmd_rx.recv() {
                // le mutex se drop en sortant du scope

// ========== MUSIC DOWNLOAD COMMANDS ==========


                Ok(Command::QueueDownloadPlaylist(playlist_url)) => {
                    if download_queue_tx.send(playlist_url).is_err() {
                        eprintln!("Playlist download worker is no longer available");
                    }
                }
                

                Ok(Command::DownloadSong(song_link)) => {
                    thread::spawn(move || {
                        // Create a tokio runtime for this thread
                        let rt = tokio::runtime::Runtime::new().unwrap();
                        
                        rt.block_on(async move {
                            let downloader = MusicDownloader::new();
                            
                            downloader.download(
                                vec![song_link],
                                None
                            ).await;

                        });
                    });

                }

                Ok(Command::SearchSong(song_name)) => {
                    thread::spawn(move || {
                        // Create a tokio runtime for this thread
                        let rt = tokio::runtime::Runtime::new().unwrap();
                        
                        rt.block_on(async move {
                            let downloader = MusicDownloader::new();
                            
                            let results = downloader.search_and_download(song_name.as_str(), 1, None).await;
                            
                        });
                    });
                }

                Ok(Command::DownloadAlbum(album_name)) => {
                    thread::spawn(move || {
                        // Create a tokio runtime for this thread
                        let rt = tokio::runtime::Runtime::new().unwrap();

                        rt.block_on(async move {
                            let downloader = MusicDownloader::new();

                            let _ = downloader.search_and_download(album_name.as_str(), 2, None);

                        });
                    });
                }

                Ok(Command::RenameAlbumTracks(album_path)) => {
                    let evt_tx = evt_tx.clone();
                    let pm = Arc::clone(&plugin_manager);
                    thread::spawn(move || {
                        let mut plugin_manager_lock = pm.lock().unwrap();
                        match crate::music_download::rename::rename_album_tracks(&album_path, &mut *plugin_manager_lock) {
                            Ok((count, renamed_files)) => {
                                evt_tx.send(Event::TracksRenamed(count, renamed_files)).unwrap();
                            }
                            Err(e) => {
                                evt_tx.send(Event::RenameError(format!("Rename failed: {}", e))).unwrap();
                            }
                        }
                    });
                }

                Ok(Command::AddSource(path, media_type)) => {
                    let mut library = lib_thread.lock().unwrap();

                    library.add_source(path, media_type);
                }

                Ok(Command::RemoveSource(path, media_type)) => {
                    let mut library = lib_thread.lock().unwrap();

                    library.remove_source(path, media_type);
                }

                Ok(Command::GetAllMedia()) => {
                    let library = lib_thread.lock().unwrap();
                    let media_list = library.get_all_media();
                    // eprintln!("Media List: {:?}", media_list);
                    evt_tx.send(Event::MediaList(media_list)).unwrap();

                    //print the media list for debugging
                    
                }

                Ok(Command::GetMediaFromPath(path)) => {
                    let mut library = lib_thread.lock().unwrap();
                    let media_list = library.get_media_from_path(path);
                    evt_tx.send(Event::MediaList(media_list)).unwrap();
                }

                Ok(Command::GetMediaFromType(media_type)) => {
                    let library = lib_thread.lock().unwrap();
                    let media_list = library.get_media_by_type(media_type);
                    evt_tx.send(Event::MediaList(media_list)).unwrap();
                }

                Ok(Command::GetMediaFromTag(tag_name)) => {
                    let mut library = lib_thread.lock().unwrap();
                    let media_list = library.get_media_from_tag(&tag_name);
                    // For simplicity, we just send the count of media items found
                    evt_tx.send(Event::IDList(media_list)).unwrap();
                }

                Ok(Command::UpdateMediaState(media_id, status, time_stop)) => {
                    let mut library = lib_thread.lock().unwrap();
                    library.update_media_status_and_time(media_id, status, time_stop, 0.0);
                }

                Ok(Command::Reload()) => {
                    let mut library = lib_thread.lock().unwrap();
                    match library.reload() {
                        Ok(count) => {
                            let media_list = library.get_all_media();
                            evt_tx.send(Event::MediaList(media_list)).unwrap();
                            evt_tx
                                .send(Event::LibraryScanFinished(Ok(count)))
                                .unwrap();
                        }
                        Err(error) => {
                            evt_tx
                                .send(Event::LibraryScanFinished(Err(error)))
                                .unwrap();
                        }
                    }
                }

                Ok(Command::Play(id)) => {
                    let mut library = lib_thread.lock().unwrap();
                    library.play_id(id);
                    evt_tx.send(Event::NowPlaying(id)).unwrap();
                }

                Ok(Command::Pause(id)) => {
                    let mut library = lib_thread.lock().unwrap();
                    library.pause_id(id);
                }

                Ok(Command::Resume(id)) => {
                    let mut library = lib_thread.lock().unwrap();
                    library.resume_id(id);
                    evt_tx.send(Event::NowPlaying(id)).unwrap();
                }

                Ok(Command::Stop(id)) => {
                    let mut library = lib_thread.lock().unwrap();
                    library.stop_id(id);
                }

                Ok(Command::Info(id)) => {
                    let library = lib_thread.lock().unwrap();
                    let info = library.info_id(id).unwrap();
                    evt_tx.send(Event::Info(info)).unwrap();
                }

                Ok(Command::AddTag(tag_name)) => {
                    let mut library = lib_thread.lock().unwrap();
                    library.add_tag(&tag_name);
                }

                Ok(Command::GetTagId(tag_name)) => {
                    let mut library = lib_thread.lock().unwrap();
                    let tag_id = library.get_tag_id(&tag_name);
                    evt_tx.send(Event::Data(tag_id.to_string())).unwrap();
                }

                Ok(Command::AddTagToMedia(media_id, tag_id)) => {
                    let mut library = lib_thread.lock().unwrap();
                    library.add_tag_to_media(media_id, tag_id);
                }

                Ok(Command::RemoveTagFromMedia(media_id, tag_id)) => {
                    let mut library = lib_thread.lock().unwrap();
                    library.remove_tag_from_media(media_id, tag_id);
                }

                Ok(Command::DeleteTag(tag_id)) => {
                    let mut library = lib_thread.lock().unwrap();
                    library.remove_tag(tag_id);
                }

                Ok(Command::GetAllTags()) => {
                    let mut library = lib_thread.lock().unwrap();
                    let tags = library.get_all_tags();
                    // For simplicity, we just send the count of tags found
                    evt_tx
                        .send(Event::IDList(tags.into_iter().map(|(id, _)| id).collect()))
                        .unwrap();
                }

                Ok(Command::AddPlaylist(name)) => {
                    let mut library = lib_thread.lock().unwrap();
                    library.create_playlist(&name);
                }

                Ok(Command::AddMediaToPlaylist(media_id, playlist_id)) => {
                    println!(
                        "🔥 [THREAD] AJOUT: Media {} -> Playlist {}",
                        media_id, playlist_id
                    );
                    let mut library = lib_thread.lock().unwrap();
                    library.add_media_to_playlist(media_id, playlist_id);
                }

                Ok(Command::GetPlaylistId(_)) => {
                    // On ne fait rien pour l'instant, mais il faut le gérer
                }

                Ok(Command::DeletePlaylist(playlist_id)) => {
                    let mut library = lib_thread.lock().unwrap();
                    library.delete_playlist(playlist_id);
                }

                Ok(Command::RemoveMediaFromPlaylist(media_id, playlist_id)) => {
                    let mut library = lib_thread.lock().unwrap();
                    library.remove_media_from_playlist(media_id, playlist_id);
                }

                Ok(Command::GetMediaFromPlaylist(playlist_id)) => {
                    println!("🔥 [THREAD] LECTURE: Contenu Playlist {}", playlist_id);

                    let mut library = lib_thread.lock().unwrap();
                    let ids = library.get_media_from_playlist(playlist_id);

                    println!("🔥 [THREAD] IDs trouvés: {:?}", ids);

                    evt_tx.send(Event::IDList(ids)).unwrap();
                }

                Ok(Command::GetAllPlaylists()) => {
                    let mut library = lib_thread.lock().unwrap();
                    let playlists = library.get_all_playlists();
                    evt_tx.send(Event::PlaylistList(playlists)).unwrap();
                }

                Ok(Command::GetAllArtists()) => {
                    let library = lib_thread.lock().unwrap();
                    match library.database.get_all_artists() {
                        Ok(artists) => {
                            if evt_tx.send(Event::ArtistList(artists)).is_err() {
                                eprintln!("Unable to send artist list to the UI");
                            }
                        }
                        Err(error) => {
                            eprintln!("Unable to load artists from the media database: {error}");
                        }
                    }
                }

                Ok(Command::GetPluginHistory) => {
                    let lib = lib_thread.lock().unwrap();
                    if let Ok(history) = lib.database.get_all_artist_metadata() {
                        for entry in history {
                            evt_tx.send(Event::PluginDataReceived(entry)).unwrap();
                        }
                    }
                }

                Ok(Command::GetArtistMetadataFromPlugin(name)) => {
                    let mut lib = lib_thread.lock().unwrap();
                    let history = lib.database.get_all_artist_metadata().unwrap_or_default();

                    if let Some(cached) = history.iter().find(|h| h.contains(&name)) {
                        evt_tx
                            .send(Event::PluginDataReceived(cached.clone()))
                            .unwrap();
                    } else {
                        drop(lib);
                        let mut pm = plugin_manager.lock().unwrap();
                        let response = pm.get_metadata(name.as_str());

                        let mut lib = lib_thread.lock().unwrap();
                        // let _ = lib.database.save_artist_metadata(&name, &response);
                        evt_tx.send(Event::PluginDataReceived(response)).unwrap();
                    }
                }

                Ok(Command::GetfilmMetadataFromPlugin(name)) => {
                    let mut pm = plugin_manager.lock().unwrap();
                    let response = pm.get_film_metadata(name.as_str());
                    evt_tx.send(Event::PluginDataReceived(response)).unwrap();
                }

                Ok(Command::UpdateProgress(id, pos, total_duration)) => {
                    if let Ok(mut lib) = crate::library::media_library::MEDIA_LIBRARY.write() {
                        if let Some(media) = lib.iter_mut().find(|m| m.id == id) {
                            media.last_position = pos;
                            if total_duration > 0.0 {
                                media.duration = Some(total_duration);
                            }
                        }
                    }

                    let mut library = lib_thread.lock().unwrap();
                    library.update_media_status_and_time(id, 1, pos as f64, total_duration);
                }

                Err(_) => break,
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    fn setup_thread() -> (mpsc::Sender<Command>, mpsc::Receiver<Event>) {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (evt_tx, evt_rx) = mpsc::channel();

        launch_media_thread(cmd_rx, evt_tx);

        thread::sleep(Duration::from_millis(100));

        (cmd_tx, evt_rx)
    }

    #[test]
    fn test_add_source_command() {
        let (cmd_tx, _evt_rx) = setup_thread();
        let path = PathBuf::from("/test/music");

        cmd_tx
            .send(Command::AddSource(
                path,
                crate::media::data::MediaType::Audio,
            ))
            .unwrap();
        thread::sleep(Duration::from_millis(50));
        // Command processed without panic
    }

    #[test]
    fn test_get_all_media_command() {
        let (cmd_tx, evt_rx) = setup_thread();

        cmd_tx.send(Command::GetAllMedia()).unwrap();

        match evt_rx.recv_timeout(Duration::from_secs(1)) {
            Ok(Event::MediaList(_)) => {}
            _ => panic!("Expected MediaList event"),
        }
    }

    #[test]
    fn test_get_media_from_path_command() {
        let (cmd_tx, evt_rx) = setup_thread();
        let path = PathBuf::from("/test");

        cmd_tx.send(Command::GetMediaFromPath(path)).unwrap();

        match evt_rx.recv_timeout(Duration::from_secs(1)) {
            Ok(Event::MediaList(_)) => {}
            _ => panic!("Expected MediaList event"),
        }
    }

    #[test]
    fn test_get_media_from_type_command() {
        let (cmd_tx, evt_rx) = setup_thread();

        cmd_tx
            .send(Command::GetMediaFromType(
                crate::media::data::MediaType::Audio,
            ))
            .unwrap();

        match evt_rx.recv_timeout(Duration::from_secs(1)) {
            Ok(Event::MediaList(_)) => {}
            _ => panic!("Expected MediaList event"),
        }
    }

    #[test]
    fn test_get_media_from_tag_command() {
        let (cmd_tx, evt_rx) = setup_thread();

        cmd_tx
            .send(Command::GetMediaFromTag("action".to_string()))
            .unwrap();

        match evt_rx.recv_timeout(Duration::from_secs(1)) {
            Ok(Event::IDList(_)) => {}
            _ => panic!("Expected IDList event"),
        }
    }

    #[test]
    fn test_get_media_from_playlist_command() {
        let (cmd_tx, evt_rx) = setup_thread();

        cmd_tx.send(Command::GetMediaFromPlaylist(1)).unwrap();

        match evt_rx.recv_timeout(Duration::from_secs(1)) {
            Ok(Event::IDList(_)) => {}
            _ => panic!("Expected IDList event"),
        }
    }

    #[test]
    fn test_play_command() {
        let (cmd_tx, evt_rx) = setup_thread();

        cmd_tx.send(Command::Play(1)).unwrap();

        match evt_rx.recv_timeout(Duration::from_secs(1)) {
            Ok(Event::NowPlaying(id)) => assert_eq!(id, 1),
            _ => panic!("Expected NowPlaying event"),
        }
    }

    #[test]
    fn test_pause_command() {
        let (cmd_tx, _evt_rx) = setup_thread();

        cmd_tx.send(Command::Pause(1)).unwrap();
        thread::sleep(Duration::from_millis(50));
        // Command processed without panic
    }

    #[test]
    fn test_resume_command() {
        let (cmd_tx, evt_rx) = setup_thread();

        cmd_tx.send(Command::Resume(1)).unwrap();

        match evt_rx.recv_timeout(Duration::from_secs(1)) {
            Ok(Event::NowPlaying(id)) => assert_eq!(id, 1),
            _ => panic!("Expected NowPlaying event"),
        }
    }

    #[test]
    fn test_stop_command() {
        let (cmd_tx, _evt_rx) = setup_thread();

        cmd_tx.send(Command::Stop(1)).unwrap();
        thread::sleep(Duration::from_millis(50));
        // Command processed without panic
    }

    /*#[test]
    #[ignore]
    fn test_info_command() {
        let (cmd_tx, evt_rx) = setup_thread();

        cmd_tx.send(Command::Info(1)).unwrap();

        match evt_rx.recv_timeout(Duration::from_secs(1)) {
            Ok(Event::Info(_)) => {}
            _ => panic!("Expected Info event"),
        }
    }*/

    #[test]
    fn test_add_tag_command() {
        let (cmd_tx, _evt_rx) = setup_thread();

        cmd_tx
            .send(Command::AddTag("favorite".to_string()))
            .unwrap();
        thread::sleep(Duration::from_millis(50));
        // Command processed without panic
    }

    #[test]
    fn test_get_tag_id_command() {
        let (cmd_tx, evt_rx) = setup_thread();

        cmd_tx
            .send(Command::GetTagId("action".to_string()))
            .unwrap();

        match evt_rx.recv_timeout(Duration::from_secs(1)) {
            Ok(Event::Data(_)) => {}
            _ => panic!("Expected Data event"),
        }
    }

    #[test]
    fn test_add_tag_to_media_command() {
        let (cmd_tx, _evt_rx) = setup_thread();

        cmd_tx.send(Command::AddTagToMedia(1, 1)).unwrap();
        thread::sleep(Duration::from_millis(50));
        // Command processed without panic
    }

    #[test]
    fn test_add_playlist_command() {
        let (cmd_tx, _evt_rx) = setup_thread();

        cmd_tx
            .send(Command::AddPlaylist("My Playlist".to_string()))
            .unwrap();
        thread::sleep(Duration::from_millis(50));
        // Command processed without panic
    }

    #[test]
    fn test_add_media_to_playlist_command() {
        let (cmd_tx, _evt_rx) = setup_thread();

        cmd_tx.send(Command::AddMediaToPlaylist(1, 1)).unwrap();
        thread::sleep(Duration::from_millis(50));
        // Command processed without panic
    }

    /*#[test]
    #[ignore]
    fn test_get_playlist_id_command() {
        let (cmd_tx, evt_rx) = setup_thread();

        cmd_tx
            .send(Command::GetPlaylistId("My Playlist".to_string()))
            .unwrap();

        match evt_rx.recv_timeout(Duration::from_secs(1)) {
            Ok(Event::Data(_)) => {}
            _ => panic!("Expected Data event"),
        }
    }*/

    #[test]
    fn test_thread_exits_on_channel_close() {
        let (cmd_tx, _evt_rx) = setup_thread();
        drop(cmd_tx);
        thread::sleep(Duration::from_millis(100));
        // Thread should exit gracefully
    }

    #[test]
    fn test_multiple_sequential_commands() {
        let (cmd_tx, evt_rx) = setup_thread();

        cmd_tx.send(Command::AddTag("action".to_string())).unwrap();
        cmd_tx
            .send(Command::GetTagId("action".to_string()))
            .unwrap();

        match evt_rx.recv_timeout(Duration::from_secs(1)) {
            Ok(Event::Data(_)) => {}
            _ => panic!("Expected Data event"),
        }
    }
}
