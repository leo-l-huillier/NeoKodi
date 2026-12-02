use serde::Deserialize;
use crate::constants::{LIDARR_URL, LIDARR_API_KEY, LIDARR_ROOT_FOLDER, LIDARR_QUALITY_PROFILE_ID, LIDARR_METADATA_PROFILE_ID};


#[derive(Deserialize, Debug, Clone)]
pub struct LidarrAlbum {
    pub id: i64,
    pub title: String,
    pub artist: LidarrArtist,
    pub monitored: bool,
}

#[derive(Deserialize, Debug, Clone)]
pub struct LidarrArtist {
    #[serde(rename = "artistName")]
    pub artist_name: String,
}

#[derive(Deserialize, Debug, Clone)]
pub struct LidarrTrack {
    pub title: String,
    #[serde(rename = "trackNumber")]
    pub track_number: String,
    #[serde(rename = "hasFile")]
    pub has_file: bool,
}

pub struct LidarrClient {
    pub base_url: String,
    pub api_key: String,
    client: reqwest::Client,
}

impl LidarrClient {
    pub fn new(base_url: &str, api_key: &str) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key: api_key.to_string(),
            client: reqwest::Client::new(),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}/api/v1{}?apikey={}", self.base_url, path, self.api_key)
    }

    /// Get all albums Lidarr is tracking
    pub async fn get_albums(&self) -> Vec<LidarrAlbum> {
        match self.client.get(self.url("/album")).send().await {
            Ok(r) => r.json().await.unwrap_or_default(),
            Err(e) => { println!("❌ Lidarr error: {}", e); vec![] }
        }
    }

    /// Get missing (wanted but not downloaded) albums
    pub async fn get_missing(&self) -> Vec<LidarrAlbum> {
        let url = format!("{}&pageSize=50", self.url("/wanted/missing"));
        #[derive(Deserialize)]
        struct Page { records: Vec<LidarrAlbum> }
        match self.client.get(&url).send().await {
            Ok(r) => r.json::<Page>().await.map(|p| p.records).unwrap_or_default(),
            Err(e) => { println!("❌ Lidarr error: {}", e); vec![] }
        }
    }

    /// Tell Lidarr to search and download a specific album
    pub async fn download_album(&self, album_id: i64) -> bool {
        let body = serde_json::json!({
            "name": "AlbumSearch",
            "albumIds": [album_id]
        });
        match self.client.post(self.url("/command")).json(&body).send().await {
            Ok(r) if r.status().is_success() => {
                println!("✅ Lidarr is downloading album {}", album_id);
                true
            }
            Ok(r) => { println!("❌ Lidarr returned: {}", r.status()); false }
            Err(e) => { println!("❌ Lidarr error: {}", e); false }
        }
    }

    /// Tell Lidarr to download ALL missing albums
    pub async fn download_all_missing(&self) -> bool {
        let body = serde_json::json!({ "name": "MissingAlbumSearch" });
        match self.client.post(self.url("/command")).json(&body).send().await {
            Ok(r) if r.status().is_success() => {
                println!("✅ Lidarr searching for all missing albums");
                true
            }
            Ok(r) => { println!("❌ Lidarr returned: {}", r.status()); false }
            Err(e) => { println!("❌ Lidarr error: {}", e); false }
        }
    }

    /// Search for an artist by name and add them to Lidarr
    pub async fn add_artist(&self, name: &str, root_folder: &str) -> bool {
       let lookup = format!("{}&term={}", self.url("/artist/lookup"), name.replace(' ', "+"));
        let candidates: Vec<serde_json::Value> = match self.client.get(&lookup).send().await {
            Ok(r) => r.json().await.unwrap_or_default(),
            Err(e) => { println!("❌ Lookup failed: {}", e); return false; }
        };

        let mut artist = match candidates.into_iter().next() {
            Some(a) => a,
            None => { println!("❌ Artist not found: {}", name); return false; }
        };

        println!("  Found: {}", artist["artistName"].as_str().unwrap_or("?"));

        // Lidarr requires these fields to be injected into the full lookup object
        // rather than building a new body from scratch — it needs all the nested
        // images, links, genres etc that came back from the lookup
        artist["qualityProfileId"] = serde_json::json!(LIDARR_QUALITY_PROFILE_ID);
        artist["metadataProfileId"] = serde_json::json!(LIDARR_METADATA_PROFILE_ID);
        artist["rootFolderPath"] = serde_json::json!(root_folder);
        artist["monitored"] = serde_json::json!(true);
        artist["addOptions"] = serde_json::json!({
            "searchForMissingAlbums": true,
            "monitored": true,
            "monitor": "all"
        });

        // Print what we're sending for debug
        println!("  Sending to Lidarr: foreignArtistId={}", 
            artist["foreignArtistId"].as_str().unwrap_or("?"));

        match self.client.post(self.url("/artist")).json(&artist).send().await {
            Ok(r) if r.status().is_success() => {
                println!("✅ Added {} — Lidarr will start downloading", name);
              true
            }
            Ok(r) => {
                let status = r.status();
                let body = r.text().await.unwrap_or_default();
                
                // 400 with ArtistExistsValidator means already added — not a real error
                if body.contains("ArtistExistsValidator") {
                    println!("✅ {} is already in Lidarr", name);
                    return true;
                }
                
                println!("❌ Could not add: {} — {}", status, body);
                false
            }
            Err(e) => { println!("❌ Error: {}", e); false }
        }

    }
}