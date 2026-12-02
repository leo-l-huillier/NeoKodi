pub mod downloader;
pub mod history;
pub mod lidarr;
pub mod rename;
pub mod album_resolver;

use crate::music_download::downloader::{download_all, download_all_with_progress, DownloadProgress, DownloadTask, search_album_with_preview, preview_url, search_albums, AlbumPreview};
use crate::constants::{MUSIC_OUTPUT_DIR, MUSIC_FORMAT, MUSIC_MAX_PARALLEL_DOWNLOADS, MAX_SEARCH_RESULTS};
use crate::constants::LOG_FILE;
use crate::logger::logger::Logger;

pub struct MusicDownloader {
}

impl MusicDownloader {
    pub fn new() -> Self {
        Self {
        }
    }

    /// Download one or more URLs, grouped into an optional album folder
    pub async fn download(&self, urls: Vec<String>, album: Option<String>) {
        let logger = Logger::new(LOG_FILE);
        logger.debug(&format!(
            "MusicDownloader: starting {} download(s)", urls.len()
        ));

        let tasks: Vec<DownloadTask> = urls
            .into_iter()
            .map(|url| DownloadTask {
                url,
                output: MUSIC_OUTPUT_DIR.to_string(),
                format: MUSIC_FORMAT.to_string(),
                album: album.clone(),
            })
            .collect();

        download_all(tasks, MUSIC_MAX_PARALLEL_DOWNLOADS).await;
    }

    /// Download URLs one after another and report track-level progress.
    pub async fn download_with_progress<F>(
        &self,
        urls: Vec<String>,
        album: Option<String>,
        on_progress: F,
    ) -> Vec<String>
    where
        F: FnMut(DownloadProgress),
    {
        let tasks: Vec<DownloadTask> = urls
            .into_iter()
            .map(|url| DownloadTask {
                url,
                output: MUSIC_OUTPUT_DIR.to_string(),
                format: MUSIC_FORMAT.to_string(),
                album: album.clone(),
            })
            .collect();

        download_all_with_progress(tasks, on_progress).await
    }

    /// Search YouTube and download top N results
    pub async fn search_and_download(
        &self,
        query: &str,
        count: u32,
        album: Option<String>,
    ) {
        let logger = Logger::new(LOG_FILE);
        logger.debug(&format!("MusicDownloader: searching '{}'", query));

        let target = format!("ytsearch{}:{}", count, query);

        let tasks = vec![DownloadTask {
            url: target,
            output: MUSIC_OUTPUT_DIR.to_string(),
            format: MUSIC_FORMAT.to_string(),
            album,
        }];

        download_all(tasks, MUSIC_MAX_PARALLEL_DOWNLOADS).await;

    }

    pub async fn search_albums(&self, query: &str) -> Vec<(String, String)> {
        search_albums(query, MAX_SEARCH_RESULTS).await
    }

    pub async fn search_album_with_preview(&self, query: &str) -> Option<String>  {
        search_album_with_preview(query).await

    }

    pub async fn preview_url(&self, url: &str) -> Option<AlbumPreview>{
        preview_url(url, None).await
    }


    /// Check if a URL was already downloaded
    pub fn already_downloaded(&self, url: &str) -> bool {
        history::contains(url)
    }

    /// Get full download history
    pub fn get_history(&self) -> Vec<String> {
        history::load().into_iter().collect()
    }

    /// Clear download history
    pub fn clear_history(&self) {
        history::clear();
    }

}