use serde::{Deserialize, Serialize};
use crate::plugin::plugin_manager::PluginManager;
use crate::constants::LOG_FILE;
use crate::logger::logger::Logger;

#[derive(Deserialize, Debug, Serialize)]
pub struct AlbumTracksResponse {
    pub release_id: String,
    pub album_name: String,
    pub track_count: u32,
    pub tracks: Vec<TrackInfo>,
}

#[derive(Deserialize, Debug, Serialize, Clone)]
pub struct TrackInfo {
    pub number: u32,
    pub title: String,
}

pub fn parse_album_tracks_json(json: &str) -> Result<Vec<(u32, String)>, String> {
    match serde_json::from_str::<AlbumTracksResponse>(json) {
        Ok(response) => {
            if response.tracks.is_empty() {
                return Err("No tracks found in MusicBrainz response".to_string());
            }
            Ok(response
                .tracks
                .iter()
                .map(|t| (t.number, t.title.clone()))
                .collect())
        }
        Err(e) => Err(format!("Failed to parse album tracks JSON: {}", e)),
    }
}

pub fn fetch_album_tracks(
    album_name: &str,
    plugin_manager: &mut PluginManager,
) -> Result<Vec<(u32, String)>, String> {
    let logger = Logger::new(LOG_FILE);
    logger.debug(&format!("🔍 Fetching album tracks from MusicBrainz: {}", album_name));

    let json_response = plugin_manager.get_album_metadata(album_name);

    logger.debug(&format!("📊 Response received: {} bytes", json_response.len()));

    parse_album_tracks_json(&json_response)
}

pub fn get_tracks_by_file_count(
    all_tracks: Vec<(u32, String)>,
    file_count: usize,
) -> Vec<(u32, String)> {
    if all_tracks.len() >= file_count {
        all_tracks.into_iter().take(file_count).collect()
    } else {
        all_tracks
    }
}
