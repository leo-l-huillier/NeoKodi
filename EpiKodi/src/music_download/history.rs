use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DownloadHistoryEntry {
    pub url: String,
    #[serde(default)]
    pub track_title: String,
    #[serde(default)]
    pub playlist_name: String,
    #[serde(default)]
    pub artist_name: String,
    #[serde(default)]
    pub thumbnail_url: String,
    #[serde(default)]
    pub track_urls: Vec<String>,
}

fn history_path() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("EpiKodi")
        .join("music_download_history.txt")
}

fn parse_entry(line: &str) -> Option<DownloadHistoryEntry> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }

    Some(
        serde_json::from_str(line).unwrap_or_else(|_| DownloadHistoryEntry {
            url: line.to_string(),
            ..Default::default()
        }),
    )
}

pub fn load_entries() -> Vec<DownloadHistoryEntry> {
    let path = history_path();
    if !path.exists() {
        return Vec::new();
    }

    let mut seen = HashSet::new();
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(parse_entry)
        .filter(|entry| !entry.track_urls.is_empty() || seen.insert(entry.url.clone()))
        .collect()
}

pub fn load() -> HashSet<String> {
    let mut urls = HashSet::new();
    for entry in load_entries() {
        if !entry.url.is_empty() {
            urls.insert(entry.url);
        }
        urls.extend(entry.track_urls);
    }
    urls
}

pub fn add_playlist(
    playlist_url: &str,
    track_urls: &[String],
    playlist_name: &str,
    artist_name: &str,
    thumbnail_url: Option<&str>,
) -> io::Result<()> {
    let path = history_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let entry = DownloadHistoryEntry {
        url: playlist_url.to_string(),
        track_title: String::new(),
        playlist_name: playlist_name.to_string(),
        artist_name: artist_name.to_string(),
        thumbnail_url: thumbnail_url.unwrap_or_default().to_string(),
        track_urls: track_urls.to_vec(),
    };
    let serialized = serde_json::to_string(&entry)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{serialized}")
}

pub fn contains(url: &str) -> bool {
    load().contains(url)
}

pub fn clear() {
    let path = history_path();
    fs::write(path, "").ok();
}

#[cfg(test)]
mod tests {
    use super::{parse_entry, DownloadHistoryEntry};

    #[test]
    fn history_parser_reads_old_urls_and_named_entries() {
        let legacy = parse_entry("https://www.youtube.com/watch?v=old").unwrap();
        assert_eq!(legacy.url, "https://www.youtube.com/watch?v=old");
        assert!(legacy.playlist_name.is_empty());

        let named = DownloadHistoryEntry {
            url: "https://www.youtube.com/watch?v=new".to_string(),
            track_title: String::new(),
            playlist_name: "Album".to_string(),
            artist_name: "Artist".to_string(),
            thumbnail_url: "https://i.ytimg.com/vi/new/hqdefault.jpg".to_string(),
            track_urls: vec!["https://www.youtube.com/watch?v=new".to_string()],
        };
        let serialized = serde_json::to_string(&named).unwrap();

        assert_eq!(parse_entry(&serialized), Some(named));

        let older_named_json = r#"{"url":"watch-url","track_title":"Song","playlist_name":"Album","artist_name":"Artist"}"#;
        let older_named = parse_entry(older_named_json).unwrap();
        assert!(older_named.thumbnail_url.is_empty());
        assert!(older_named.track_urls.is_empty());
    }
}