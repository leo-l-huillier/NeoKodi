use crate::music_download::history;
use crate::constants::LOG_FILE;
use crate::logger::logger::Logger;
use std::collections::HashSet;
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use tokio::process::Command;
use tokio::sync::Semaphore;
use serde::Deserialize;
use lofty::prelude::*;
use lofty::probe::Probe;
use lofty::picture::{Picture, PictureType, MimeType};
use lofty::prelude::AudioFile;
use lofty::file::FileType;
use lofty::picture::PictureInformation;

use crate::constants::{MUSIC_OUTPUT_DIR, MUSIC_FORMAT, MUSIC_MAX_PARALLEL_DOWNLOADS, MAX_SEARCH_RESULTS};


// ─────────────────────────────────────────────
// Public types
// ─────────────────────────────────────────────

pub struct DownloadTask {
    pub url: String,
    pub output: String,
    pub format: String,
    pub album: Option<String>,
}

/// Live, track-level progress for a single playlist download.
#[derive(Debug, Clone, Default)]
pub struct DownloadProgress {
    pub playlist_url: String,
    pub playlist_name: String,
    pub artist_name: String,
    pub current_track_title: String,
    pub current_track: usize,
    pub total_tracks: usize,
    pub downloaded: usize,
    pub failed: usize,
    pub skipped: usize,
    pub status: String,
}

/// A preview of what would be downloaded — returned by `preview_url`
/// so the caller can show it to the user before committing.
#[derive(Debug, Clone)]
pub struct AlbumPreview {
    pub album_name: String,
    pub tracks: Vec<TrackPreview>,
}

#[derive(Debug, Clone)]
pub struct TrackPreview {
    pub title: String,
    pub artist: String,
    pub duration_seconds: Option<u32>,
    pub already_downloaded: bool,
}

// ─────────────────────────────────────────────
// Internal metadata struct (yt-dlp JSON)
// ─────────────────────────────────────────────

#[derive(Deserialize, Debug, Default)]
struct YtDlpInfo {
    pub title:        Option<String>,
    pub artist:       Option<String>,
    pub album:        Option<String>,
    pub track:        Option<String>,
    pub album_artist: Option<String>,
    pub track_number: Option<u32>,
    pub release_year: Option<u32>,
    pub uploader:     Option<String>,
    pub webpage_url:  Option<String>,
    pub thumbnail:    Option<String>,
    pub duration:     Option<f64>, // seconds, as float from yt-dlp
}

#[derive(Default)]
struct FetchedPlaylist {
    name: Option<String>,
    tracks: Vec<YtDlpInfo>,
}

// ─────────────────────────────────────────────
// yt-dlp search result (from --dump-json on ytsearch)
// ─────────────────────────────────────────────

#[derive(Deserialize, Debug, Default)]
struct SearchResult {
    pub title:       Option<String>,
    pub uploader:    Option<String>,
    pub url:         Option<String>,
    pub webpage_url: Option<String>,
    pub duration:    Option<f64>,
    pub album:       Option<String>,
}

// ─────────────────────────────────────────────
// Helpers
// ─────────────────────────────────────────────

fn ytdlp_cmd() -> String {
    if cfg!(target_os = "windows") {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()));

        if let Some(dir) = exe_dir {
            let local = dir.join("yt-dlp.exe");
            if local.exists() {
                return local.to_string_lossy().to_string();
            }
        }

        if Path::new("yt-dlp.exe").exists() {
            return ".\\yt-dlp.exe".to_string();
        }

        "yt-dlp.exe".to_string()
    } else {
        "yt-dlp".to_string()
    }
}

fn format_duration(seconds: Option<u32>) -> String {
    match seconds {
        Some(s) => format!("{}:{:02}", s / 60, s % 60),
        None => "?:??".to_string(),
    }
}

// ─────────────────────────────────────────────
// Preview — check what will be downloaded
// ─────────────────────────────────────────────

/// Fetch metadata for a URL and return a preview without downloading anything.
/// Works for single tracks, playlists, and album URLs.
pub async fn preview_url(url: &str, forced_album: Option<&str>) -> Option<AlbumPreview> {
    println!("🔍 Fetching preview for: {}", url);

    let tracks = fetch_all_tracks(url).await.tracks;

    if tracks.is_empty() {
        println!("❌ No tracks found for this URL");
        return None;
    }

    let album_name = forced_album
        .map(|s| s.to_string())
        .or_else(|| tracks.first().and_then(|t| t.album.clone()))
        .unwrap_or_else(|| "Unknown Album".to_string());

    let track_previews: Vec<TrackPreview> = tracks.iter().map(|t| {
        let url = t.webpage_url.as_deref().unwrap_or("");
        let title = t.track.as_deref()
            .or(t.title.as_deref())
            .unwrap_or("Unknown")
            .to_string();
        let artist = t.artist.as_deref()
            .or(t.album_artist.as_deref())
            .or(t.uploader.as_deref())
            .unwrap_or("Unknown Artist")
            .to_string();

        TrackPreview {
            title,
            artist,
            duration_seconds: t.duration.map(|d| d as u32),
            already_downloaded: history::contains(url),
        }
    }).collect();

    // let track_previews: Vec<TrackPreview> = tracks.iter()
    //     .filter(|t| {
    //         let title = t.track.as_deref().or(t.title.as_deref()).unwrap_or("");
    //         let artist = t.uploader.as_deref().unwrap_or("");
            
    //         // Skip lyric videos, fan-made content, and non-music noise
    //         let skip_keywords = [
    //             "lyric video", "lyrics", "color coded", "fan made",
    //             "live", "concert", "world tour", "setlist", "reaction",
    //             "cover", "instrumental", "karaoke",
    //         ];
    //         let title_lower = title.to_lowercase();
    //         let artist_lower = artist.to_lowercase();
            
    //         !skip_keywords.iter().any(|kw| title_lower.contains(kw))
    //     })
    //     .map(|t| {
    //         // ... same as before
    //     })
    //     .collect();

    let preview = AlbumPreview {
        album_name: album_name.clone(),
        tracks: track_previews,
    };

    // Print a human-readable summary
    println!();
    println!("📀 Album:  {}", preview.album_name);
    println!("🎵 Tracks: {}", preview.tracks.len());
    println!();
    for (i, t) in preview.tracks.iter().enumerate() {
        let status = if t.already_downloaded { "✅ already downloaded" } else { "⬇  will download" };
        println!(
            "  {:>2}. {} — {} [{}]  {}",
            i + 1,
            t.title,
            t.artist,
            format_duration(t.duration_seconds),
            status,
        );
    }

    let new_count = preview.tracks.iter().filter(|t| !t.already_downloaded).count();
    println!();
    println!("  {} new track(s) to download, {} already in history",
        new_count,
        preview.tracks.len() - new_count
    );
    println!();

    Some(preview)
}

// ─────────────────────────────────────────────
// Album search
// ─────────────────────────────────────────────

/// Search YouTube Music for albums matching a query.
/// Returns a list of (album_title, playlist_url) pairs.
pub async fn search_albums(query: &str, max_results: u32) -> Vec<(String, String)> {
    println!("🔍 Searching YouTube Music for: \"{}\"", query);
    println!("💡 Tip: For best results, paste the album URL directly from YouTube Music");

    let encoded_query = query.replace(' ', "+");
    let search_url = format!(
        "https://music.youtube.com/search?q={}&filter=albums",
        encoded_query
    );

    let out = Command::new(ytdlp_cmd())
        .args([
            "--flat-playlist",
            "--dump-json",
            &search_url,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await;

    let output = match out {
        Ok(o) if o.status.success() => o,
        _ => { println!("❌ Search failed"); return Vec::new(); }
    };

    let json = String::from_utf8_lossy(&output.stdout);
    let mut results: Vec<(String, String)> = Vec::new();

    for line in json.lines().filter(|l| !l.trim().is_empty()) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(line) {
            let id = value["id"].as_str().unwrap_or("");
            let url = value["webpage_url"].as_str().unwrap_or("");
            let title = value["title"].as_str().unwrap_or(id);

            // VLPL = user playlist (works but may have extras)
            // MPREb_ = official album page (yt-dlp bug, doesn't work yet)
            // Skip everything else (videos, channels, etc)
            // if !id.starts_with("VLPL") && !id.starts_with("MPSPL") {
            //     continue;
            // }
            // if url.is_empty() { continue; }

            if id.starts_with("OLAK") 
                || id.starts_with("MPSPL")
                || id.starts_with("RDCLAK5uy_")  // official YTM album
                || id.starts_with("VLRDCLAK5uy_") // official YTM album (VL-prefixed)
            {
                results.push((title.to_string(), url.to_string()));
            }

            //results.push((title.to_string(), url.to_string()));

            if results.len() >= max_results as usize {
                break;
            }
        }
    }

    if results.is_empty() {
        println!("⚠️  No results — try pasting the YouTube Music album URL directly");
        println!("    Example: https://music.youtube.com/playlist?list=OLAK5uy_...");
    } else {
        println!();
        println!("🎵 Results (these are user playlists, quality varies):");
        for (i, (title, url)) in results.iter().enumerate() {
            println!("  {}. {}", i + 1, title);
            println!("     {}", url);
        }
        println!();
        println!("💡 For the official album, open YouTube Music, find the album,");
        println!("   copy the URL and paste it directly into the download field.");
    }

    results
}

/// Search for an album AND show a preview of the first result before downloading.
/// Returns the URL of the first result so the caller can pass it to download_all.
pub async fn search_album_with_preview(query: &str) -> Option<String> {
    println!("🔍 Searching YouTube Music albums for: \"{}\"", query);

    // Search YouTube Music directly for album playlists
    // The /browse/ URLs are YouTube Music album playlists with full metadata
    let out = Command::new(ytdlp_cmd())
        .args([
            "--flat-playlist",
            "--dump-json",
            "--playlist-end", "5",
            &format!("https://music.youtube.com/search?q={}&filter=albums",
                query.replace(' ', "+")),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await;

    let output = match out {
        Ok(o) if o.status.success() => o,
        _ => {
            println!("❌ Album search failed, falling back to track search...");
            // Fallback: use ytmsearch and hope the first result links to an album
            let results = search_albums(query, 5).await;
            if results.is_empty() { return None; }
            println!("👁  Previewing: {}", results[0].0);
            preview_url(&results[0].1, None).await;
            return Some(results[0].1.clone());
        }
    };

    let json = String::from_utf8_lossy(&output.stdout);
    let mut album_urls: Vec<(String, String)> = Vec::new();

    for line in json.lines().filter(|l| !l.trim().is_empty()) {
        if let Ok(result) = serde_json::from_str::<SearchResult>(line) {
            let url = result.webpage_url.or(result.url).unwrap_or_default();
            let title = result.title.unwrap_or_else(|| "Unknown".to_string());
            if !url.is_empty() {
                album_urls.push((title, url));
            }
        }
    }

    if album_urls.is_empty() {
        println!("❌ No album results found");
        return None;
    }

    println!();
    println!("🎵 Album results for \"{}\":", query);
    for (i, (title, url)) in album_urls.iter().enumerate() {
        println!("  {}. {}", i + 1, title);
        println!("     {}", url);
    }
    println!();

    println!("👁  Previewing top result: {}", album_urls[0].0);
    preview_url(&album_urls[0].1, None).await;

    Some(album_urls[0].1.clone())
}

// ─────────────────────────────────────────────
// Download
// ─────────────────────────────────────────────

pub async fn download_all(tasks: Vec<DownloadTask>, max_parallel: usize) {
    let semaphore = Arc::new(Semaphore::new(max_parallel));
    let mut handles = vec![];
    let total = tasks.len();

    for (i, task) in tasks.into_iter().enumerate() {
        let sem = Arc::clone(&semaphore);
        let index = i + 1;

        let handle = tokio::spawn(async move {
            let _permit = sem.acquire().await.unwrap();
            download_one(task, index, total).await;
        });

        handles.push(handle);
    }

    for handle in handles {
        handle.await.unwrap();
    }
}

/// Download tasks sequentially and report progress after each track.
/// Unlike `download_all`, this deliberately does not spawn parallel playlist jobs.
pub async fn download_all_with_progress<F>(
    tasks: Vec<DownloadTask>,
    mut on_progress: F,
) -> Vec<String>
where
    F: FnMut(DownloadProgress),
{
    let total = tasks.len();
    let mut downloaded_paths = Vec::new();
    for (index, task) in tasks.into_iter().enumerate() {
        downloaded_paths.extend(
            download_one_with_progress(task, index + 1, total, &mut on_progress).await,
        );
    }
    downloaded_paths
}

async fn download_one_with_progress<F>(
    task: DownloadTask,
    playlist_index: usize,
    playlist_count: usize,
    on_progress: &mut F,
) -> Vec<String>
where
    F: FnMut(DownloadProgress),
{
    let logger = Logger::new(LOG_FILE);
    let mut progress = DownloadProgress {
        playlist_url: task.url.clone(),
        status: "Préparation de la playlist".to_string(),
        ..Default::default()
    };
    on_progress(progress.clone());

    if history::contains(&task.url) {
        logger.debug(&format!("[{}/{}] Skipping already downloaded: {}", playlist_index, playlist_count, task.url));
        progress.status = "Playlist déjà présente dans l'historique".to_string();
        progress.skipped = 1;
        on_progress(progress);
        return Vec::new();
    }

    logger.debug(&format!("[{}/{}] Expanding URL: {}", playlist_index, playlist_count, task.url));
    let fetched = fetch_all_tracks(&task.url).await;
    let playlist_name = resolve_playlist_name(task.album.as_deref(), fetched.name, &fetched.tracks);
    let artist_name = resolve_artist_name(&fetched.tracks);
    let tracks = fetched.tracks;
    progress.total_tracks = tracks.len();
    progress.playlist_name = playlist_name.clone();
    progress.artist_name = artist_name.clone();

    if tracks.is_empty() {
        logger.error(&format!("[{}/{}] No tracks found for: {}", playlist_index, playlist_count, task.url));
        progress.failed = 1;
        progress.status = "Aucun titre trouvé — échec de la playlist".to_string();
        on_progress(progress);
        return Vec::new();
    }

    logger.debug(&format!("[{}/{}] Found {} track(s)", playlist_index, playlist_count, tracks.len()));
    progress.status = format!("{} titre(s) trouvé(s)", tracks.len());
    on_progress(progress.clone());

    let album_folder = task.album.clone()
        .or_else(|| tracks.first().and_then(|t| t.album.clone()))
        .unwrap_or_else(|| "Unknown Album".to_string());
    let album_dir = format!("{}/{}", task.output, album_folder);

    let thumbnail_url = tracks.iter().find_map(|track| track.thumbnail.clone());
    let jpeg_thumbnail: Option<Vec<u8>> = {
        match thumbnail_url.as_deref() {
            Some(url) => match download_image(url).await {
                Some(data) => {
                    let (jpeg, _) = ensure_jpeg(data);
                    if let Some(first) = tracks.first() {
                        save_thumbnail_debug(&jpeg, &album_dir, first);
                    }
                    Some(jpeg)
                }
                None => None,
            },
            None => None,
        }
    };

    let mut downloaded_track_urls = Vec::new();
    let mut downloaded_file_paths = Vec::new();
    let mut seen_track_urls = HashSet::new();
    for (track_index, track_info) in tracks.iter().enumerate() {
        progress.current_track = track_index + 1;
        progress.current_track_title = track_info.title.clone().unwrap_or_else(|| "Titre inconnu".to_string());
        progress.status = format!("Téléchargement du titre {}/{}", progress.current_track, progress.total_tracks);

        let track_url = match &track_info.webpage_url {
            Some(url) => url.clone(),
            None => {
                logger.error(&format!("Track {} has no URL", track_index + 1));
                progress.failed += 1;
                progress.status = "Titre ignoré : URL manquante".to_string();
                on_progress(progress.clone());
                continue;
            }
        };

        if history::contains(&track_url) || !seen_track_urls.insert(track_url.clone()) {
            logger.debug(&format!("Track {} already downloaded, skipping", track_index + 1));
            progress.skipped += 1;
            progress.status = "Titre déjà téléchargé — ignoré".to_string();
            on_progress(progress.clone());
            continue;
        }

        let output_template = format!("{}/{}/%(title)s.%(ext)s", task.output, album_folder);
        let output = Command::new(ytdlp_cmd())
            .args([
                "-x",
                "--audio-format", &task.format,
                "--audio-quality", "0",
                "--print", "after_move:filepath",
                "-o", &output_template,
                &track_url,
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .output()
            .await;

        match output {
            Ok(output) if output.status.success() => {
                let stdout = String::from_utf8_lossy(&output.stdout);
                let mut file_path = stdout.lines().last().unwrap_or("").trim().to_string();
                if let Some(parent) = Path::new(&file_path).parent() {
                    if let Some(file_name) = Path::new(&file_path).file_name() {
                        if let Some(name_str) = file_name.to_str() {
                            if let Some(dot_idx) = name_str.rfind('.') {
                                let (title_part, ext_part) = name_str.split_at(dot_idx);
                                let new_name = format!("{:02}. {}{}", track_index + 1, title_part, ext_part);
                                let new_path = parent.join(&new_name);
                                if std::fs::rename(&file_path, &new_path).is_ok() {
                                    file_path = new_path.to_string_lossy().to_string();
                                }
                            }
                        }
                    }
                }
                tag_file(&file_path, track_info, task.album.as_deref(), jpeg_thumbnail.as_deref());
                downloaded_track_urls.push(track_url);
                if Path::new(&file_path).is_file() {
                    downloaded_file_paths.push(file_path.clone());
                } else {
                    logger.error(&format!(
                        "Downloaded track output could not be found: {}",
                        file_path
                    ));
                }
                progress.downloaded += 1;
                progress.status = "Titre téléchargé".to_string();
                logger.debug(&format!("Track {}/{} done: {}", track_index + 1, tracks.len(), file_path));
            }
            Ok(_) => {
                progress.failed += 1;
                progress.status = "Échec du téléchargement du titre".to_string();
                logger.error(&format!("Track {}/{} failed", track_index + 1, tracks.len()));
            }
            Err(error) => {
                progress.failed += 1;
                progress.status = format!("Impossible de lancer yt-dlp : {}", error);
                logger.error(&progress.status);
            }
        }
        on_progress(progress.clone());
    }

    if !downloaded_track_urls.is_empty() {
        if let Err(error) = history::add_playlist(
            &task.url,
            &downloaded_track_urls,
            &playlist_name,
            &artist_name,
            thumbnail_url.as_deref(),
        ) {
            logger.error(&format!("Unable to save download history: {error}"));
        }
    }

    progress.status = if progress.failed > 0 {
        "Playlist terminée avec des erreurs".to_string()
    } else {
        "Playlist terminée".to_string()
    };
    on_progress(progress);
    downloaded_file_paths
}

async fn download_one(task: DownloadTask, index: usize, total: usize) {
    let logger = Logger::new(LOG_FILE);

    if history::contains(&task.url) {
        logger.debug(&format!(
            "[{}/{}] Skipping already downloaded: {}", index, total, task.url
        ));
        return;
    }

    logger.debug(&format!("[{}/{}] Expanding URL: {}", index, total, task.url));

    let fetched = fetch_all_tracks(&task.url).await;
    let playlist_name = resolve_playlist_name(task.album.as_deref(), fetched.name, &fetched.tracks);
    let artist_name = resolve_artist_name(&fetched.tracks);
    let tracks = fetched.tracks;

    if tracks.is_empty() {
        logger.error(&format!("[{}/{}] No tracks found for: {}", index, total, task.url));
        return;
    }

    logger.debug(&format!("[{}/{}] Found {} track(s)", index, total, tracks.len()));

    // Resolve album folder name once before the loop
    let album_folder = task.album.clone()
        .or_else(|| tracks.first().and_then(|t| t.album.clone()))
        .unwrap_or_else(|| "Unknown Album".to_string());

    let album_dir = format!("{}/{}", task.output, album_folder);

    // Download thumbnail once, convert once, reuse for every track
    let thumbnail_url = tracks.iter().find_map(|track| track.thumbnail.clone());
    let jpeg_thumbnail: Option<Vec<u8>> = {
        match thumbnail_url.as_deref() {
            Some(url) => {
                println!("  🖼  Downloading album thumbnail once...");
                match download_image(url).await {
                    Some(data) => {
                        println!("  ✅ Downloaded ({} bytes), converting...", data.len());
                        let (jpeg, _) = ensure_jpeg(data);
                        save_thumbnail_debug(&jpeg, &album_dir, tracks.first().unwrap());
                        println!("  ✅ Ready to embed in all {} tracks", tracks.len());
                        Some(jpeg)
                    }
                    None => {
                        println!("  ❌ Thumbnail download failed");
                        None
                    }
                }
            }
            None => {
                println!("  ⚠️  No thumbnail in metadata");
                None
            }
        }
    };

    let mut downloaded_track_urls = Vec::new();
    let mut seen_track_urls = HashSet::new();
    for (track_index, track_info) in tracks.iter().enumerate() {
        let track_url = match &track_info.webpage_url {
            Some(u) => u.clone(),
            None => {
                logger.error(&format!("Track {} has no URL, skipping", track_index + 1));
                continue;
            }
        };

        if history::contains(&track_url) || !seen_track_urls.insert(track_url.clone()) {
            logger.debug(&format!("  Track {}: already downloaded, skipping", track_index + 1));
            continue;
        }

        let output_template = format!("{}/{}/%(title)s.%(ext)s", task.output, album_folder);

        logger.debug(&format!(
            "  [{}/{}] Downloading: {}",
            track_index + 1, tracks.len(),
            track_info.title.as_deref().unwrap_or(&track_url)
        ));

        let output = Command::new(ytdlp_cmd())
            .args([
                "-x",
                "--audio-format", &task.format,
                "--audio-quality", "0",
                "--print", "after_move:filepath",
                "-o", &output_template,
                &track_url,
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .output()
            .await
            .expect("Failed to run yt-dlp — is it installed?");

        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let mut file_path = stdout.lines().last().unwrap_or("").trim().to_string();

            // Rename file to include track number: "01. Song Title.mp3"

            if let Some(parent) = Path::new(&file_path).parent() {
                if let Some(file_name) = Path::new(&file_path).file_name() {
                    if let Some(name_str) = file_name.to_str() {
                        if let Some(dot_idx) = name_str.rfind('.') {
                            let (title_part, ext_part) = name_str.split_at(dot_idx);
                            let new_name = format!("{:02}. {}{}", track_index + 1, title_part, ext_part);
                            let new_path = parent.join(&new_name);

                            if let Ok(_) = std::fs::rename(&file_path, &new_path) {
                                file_path = new_path.to_string_lossy().to_string();
                                logger.debug(&format!("  Renamed to: {}", new_name));
                            }
                        }
                    }
                }
            }

            // Pass a reference — no clone, no re-download
            tag_file(&file_path, track_info, task.album.as_deref(), jpeg_thumbnail.as_deref());
            downloaded_track_urls.push(track_url);

            logger.debug(&format!("  [{}/{}] Done: {}", track_index + 1, tracks.len(), file_path));
        } else {
            logger.error(&format!("  [{}/{}] Failed", track_index + 1, tracks.len()));
        }
    }

    if !downloaded_track_urls.is_empty() {
        if let Err(error) = history::add_playlist(
            &task.url,
            &downloaded_track_urls,
            &playlist_name,
            &artist_name,
            thumbnail_url.as_deref(),
        ) {
            logger.error(&format!("Unable to save download history: {error}"));
        }
    }

    println!("✅ [{}/{}] All tracks downloaded!", index, total);
}

// ─────────────────────────────────────────────
// Metadata fetching
// ─────────────────────────────────────────────

fn resolve_playlist_name(
    task_album: Option<&str>,
    fetched_name: Option<String>,
    tracks: &[YtDlpInfo],
) -> String {
    task_album
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .or(fetched_name)
        .or_else(|| {
            tracks
                .first()
                .and_then(|track| track.album.as_deref())
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_string)
        })
        .unwrap_or_else(|| "Playlist inconnue".to_string())
}

fn resolve_artist_name(tracks: &[YtDlpInfo]) -> String {
    tracks
        .first()
        .and_then(|track| {
            [
                track.artist.as_deref(),
                track.album_artist.as_deref(),
                track.uploader.as_deref(),
            ]
            .into_iter()
            .flatten()
            .map(str::trim)
            .find(|artist| !artist.is_empty())
            .map(str::to_string)
        })
        .unwrap_or_else(|| "Artiste inconnu".to_string())
}

async fn fetch_all_tracks(url: &str) -> FetchedPlaylist {
    let logger = Logger::new(LOG_FILE);

    // Step 1: get the playlist title and individual track URLs.
    let output = Command::new(ytdlp_cmd())
        .args([
            "--flat-playlist",
            "--print", "%(playlist_title)s\t%(webpage_url)s",
            url,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await;

    let (name, track_urls): (Option<String>, Vec<String>) = match output {
        Ok(out) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            parse_playlist_entries(&stdout)
        }
        _ => {
            logger.error("Could not fetch playlist entries from yt-dlp");
            return FetchedPlaylist::default();
        }
    };

    logger.debug(&format!("Found {} track URL(s), fetching full metadata...", track_urls.len()));

    // Step 2: fetch full metadata for each track concurrently
    let semaphore = Arc::new(Semaphore::new(3));
    let mut handles = vec![];

    for track_url in track_urls {
        let sem = Arc::clone(&semaphore);
        let url_clone = track_url.clone();

        let handle = tokio::spawn(async move {
            let _permit = sem.acquire().await.unwrap();

            let out = Command::new(ytdlp_cmd())
                .args(["--dump-json", "--no-playlist", &url_clone])
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .output()
                .await;

            match out {
                Ok(o) if o.status.success() => {
                    let json = String::from_utf8_lossy(&o.stdout);
                    let first_line = json.lines().next().unwrap_or("{}");
                    let mut info: YtDlpInfo = serde_json::from_str(first_line).unwrap_or_default();
                    if info.webpage_url.is_none() {
                        info.webpage_url = Some(url_clone);
                    }
                    Some(info)
                }
                _ => None,
            }
        });

        handles.push(handle);
    }

    let mut results = vec![];
    for handle in handles {
        if let Ok(Some(info)) = handle.await {
            results.push(info);
        }
    }

    FetchedPlaylist {
        name,
        tracks: results,
    }
}

fn parse_playlist_entries(output: &str) -> (Option<String>, Vec<String>) {
    let mut playlist_name = None;
    let track_urls = output
        .lines()
        .filter_map(|line| {
            let (name, url) = line.split_once('\t').unwrap_or(("", line));
            let name = name.trim();
            if playlist_name.is_none()
                && !name.is_empty()
                && !name.eq_ignore_ascii_case("NA")
            {
                playlist_name = Some(name.to_string());
            }
            let url = url.trim();
            (!url.is_empty()).then(|| url.to_string())
        })
        .collect();

    (playlist_name, track_urls)
}

#[cfg(test)]
mod tests {
    use super::{parse_playlist_entries, resolve_artist_name, resolve_playlist_name, YtDlpInfo};

    #[test]
    fn playlist_entries_include_playlist_title_and_track_urls() {
        assert_eq!(
            parse_playlist_entries(
                "Album Name\t https://music.youtube.com/watch?v=one \nAlbum Name\thttps://music.youtube.com/watch?v=two\n"
            ),
            (
                Some("Album Name".to_string()),
                vec![
                    "https://music.youtube.com/watch?v=one".to_string(),
                    "https://music.youtube.com/watch?v=two".to_string()
                ]
            )
        );
    }

    #[test]
    fn playlist_display_metadata_uses_album_and_artist_fallbacks() {
        let tracks = vec![YtDlpInfo {
            album: Some("Album title".to_string()),
            artist: Some("Artist name".to_string()),
            ..Default::default()
        }];

        assert_eq!(
            resolve_playlist_name(None, None, &tracks),
            "Album title"
        );
        assert_eq!(resolve_artist_name(&tracks), "Artist name");
    }
}

// ─────────────────────────────────────────────
// Image handling
// ─────────────────────────────────────────────

async fn download_image(url: &str) -> Option<Vec<u8>> {
    let logger = Logger::new(LOG_FILE);

    match reqwest::get(url).await {
        Ok(response) => {
            let content_type = response
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("unknown")
                .to_string();
            println!("  🖼  Thumbnail content-type: {}", content_type);

            match response.bytes().await {
                Ok(bytes) => Some(bytes.to_vec()),
                Err(e) => {
                    logger.error(&format!("Could not read thumbnail bytes: {}", e));
                    None
                }
            }
        }
        Err(e) => {
            logger.error(&format!("Could not download thumbnail: {}", e));
            None
        }
    }
}

// Convert any image format to JPEG (required for cover art compatibility)
fn ensure_jpeg(data: Vec<u8>) -> (Vec<u8>, MimeType) {
    let magic: Vec<String> = data.iter().take(12).map(|b| format!("{:02X}", b)).collect();
    println!("  🔍 Image magic bytes: {}", magic.join(" "));

    if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        println!("  ✅ Image is already JPEG");
        return (data, MimeType::Jpeg);
    }

    if data.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        println!("  ✅ Image is PNG, using as-is");
        return (data, MimeType::Png);
    }

    let is_webp = data.starts_with(b"RIFF") && data.len() > 12 && &data[8..12] == b"WEBP";
    println!("  🔄 Image is {} — converting to JPEG...", if is_webp { "WebP" } else { "unknown format" });

    match image::load_from_memory(&data) {
        Ok(img) => {
            let width = img.width();
            let height = img.height();
            println!("  ✅ Decoded image: {}x{}", width, height);

            let processed_img = if width != height {
                println!("  🔄 Image is not square, cropping to square...");
                let size = width.min(height);
                let x = (width - size) / 2;
                let y = (height - size) / 2;
                img.crop_imm(x, y, size, size)
            } else {
                img
            };

            let final_width = processed_img.width();
            let final_height = processed_img.height();
            println!("  ✅ Final image: {}x{}", final_width, final_height);

            let mut jpeg_bytes: Vec<u8> = Vec::new();
            let mut cursor = std::io::Cursor::new(&mut jpeg_bytes);
            match processed_img.write_to(&mut cursor, image::ImageFormat::Jpeg) {
                Ok(_) => {
                    println!("  ✅ Converted to JPEG ({} bytes)", jpeg_bytes.len());
                    (jpeg_bytes, MimeType::Jpeg)
                }
                Err(e) => {
                    println!("  ❌ JPEG write failed: {}", e);
                    (data, MimeType::Jpeg)
                }
            }
        }
        Err(e) => {
            println!("  ❌ image::load_from_memory failed: {}", e);
            (data, MimeType::Jpeg)
        }
    }
}

fn detect_image_ext(data: &[u8]) -> &'static str {
    if data.starts_with(&[0xFF, 0xD8, 0xFF]) { "jpg" }
    else if data.starts_with(&[0x89, 0x50, 0x4E, 0x47]) { "png" }
    else if data.starts_with(b"RIFF") && data.len() > 12 && &data[8..12] == b"WEBP" { "webp" }
    else if data.starts_with(b"GIF8") { "gif" }
    else { "bin" }
}

fn save_thumbnail_debug(data: &[u8], album_dir: &str, info: &YtDlpInfo) {
    let logger = Logger::new(LOG_FILE);
    let ext = detect_image_ext(data);
    let track_name = info.track.as_deref().or(info.title.as_deref()).unwrap_or("thumbnail");
    let safe_name: String = track_name.chars()
        .map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' })
        .collect();
    let debug_path = format!("{}/cover.{}", album_dir, ext);
    match std::fs::write(&debug_path, data) {
        Ok(_) => println!("  💾 Cover saved to: {}", debug_path),
        Err(e) => logger.error(&format!("Could not save cover: {}", e)),
    }
}

// ─────────────────────────────────────────────
// Tagging
// ─────────────────────────────────────────────

fn tag_file(
    file_path: &str,
    info: &YtDlpInfo,
    forced_album: Option<&str>,
    // Already-converted JPEG bytes, shared across all tracks
    jpeg_thumbnail: Option<&[u8]>,
) {
    let logger = Logger::new(LOG_FILE);
    let path = Path::new(file_path);
    if !path.exists() { return; }

    let mut tagged_file = match Probe::open(path).and_then(|p| p.read()) {
        Ok(f) => f,
        Err(e) => {
            logger.error(&format!("Could not open file for tagging: {}", e));
            return;
        }
    };

    // FLAC needs to be handled separately — pictures go into dedicated FLAC blocks
    if tagged_file.file_type() == FileType::Flac {
        match lofty::read_from_path(path) {
            Ok(mut flac_tagged) => {
                let tag = match flac_tagged.primary_tag_mut() {
                    Some(t) => t,
                    None => {
                        let tag_type = flac_tagged.primary_tag_type();
                        flac_tagged.insert_tag(lofty::tag::Tag::new(tag_type));
                        flac_tagged.primary_tag_mut().unwrap()
                    }
                };

                set_common_tags(tag, info, forced_album);

                if let Some(data) = jpeg_thumbnail {
                    let picture = Picture::new_unchecked(
                        PictureType::CoverFront,
                        Some(MimeType::Jpeg),
                        None,
                        data.to_vec(),
                    );
                    tag.push_picture(picture);
                    println!("  🖼  Embedded cover into FLAC");
                }

                if let Err(e) = flac_tagged.save_to_path(path, lofty::config::WriteOptions::default()) {
                    logger.error(&format!("Could not write FLAC tags: {}", e));
                }
            }
            Err(e) => logger.error(&format!("Could not re-open FLAC: {}", e)),
        }
        return;
    }

    // MP3 and everything else
    let tag = match tagged_file.primary_tag_mut() {
        Some(tag) => tag,
        None => {
            let tag_type = tagged_file.primary_tag_type();
            tagged_file.insert_tag(lofty::tag::Tag::new(tag_type));
            tagged_file.primary_tag_mut().unwrap()
        }
    };

    set_common_tags(tag, info, forced_album);

    if let Some(data) = jpeg_thumbnail {
        let picture = Picture::new_unchecked(
            PictureType::CoverFront,
            Some(MimeType::Jpeg),
            None,
            data.to_vec(),
        );
        tag.push_picture(picture);
        println!("  🖼  Embedded cover into {}", file_path);
    }

    if let Err(e) = tagged_file.save_to_path(path, lofty::config::WriteOptions::default()) {
        logger.error(&format!("Could not write tags to {}: {}", file_path, e));
    }
}

// Shared tag writing logic extracted to avoid duplication between FLAC and MP3 paths
fn set_common_tags(tag: &mut lofty::tag::Tag, info: &YtDlpInfo, forced_album: Option<&str>) {
    let title = info.track.as_deref().or(info.title.as_deref()).unwrap_or("Unknown");
    tag.set_title(title.to_string());

    let artist = info.artist.as_deref()
        .or(info.album_artist.as_deref())
        .or(info.uploader.as_deref())
        .unwrap_or("Unknown Artist");
    tag.set_artist(artist.to_string());

    let album = forced_album.or(info.album.as_deref()).unwrap_or("Unknown Album");
    tag.set_album(album.to_string());

    if let Some(n) = info.track_number { tag.set_track(n); }
    if let Some(y) = info.release_year { tag.set_year(y); }
}




