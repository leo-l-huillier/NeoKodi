use plugin_api::Plugin;
use serde::{Deserialize, Serialize};
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic;
use std::time::Duration;

// --- STRUCTURES FOR ARTIST SEARCH ---
#[derive(Deserialize, Debug)]
struct ArtistSearchResult {
    artists: Vec<Artist>,
}

#[derive(Deserialize, Debug)]
struct Artist {
    name: String,
    #[serde(rename = "type")]
    artist_type: Option<String>,
    country: Option<String>,
    #[serde(rename = "life-span")]
    life_span: Option<LifeSpan>,
}

#[derive(Deserialize, Debug)]
struct LifeSpan {
    begin: Option<String>,
    end: Option<String>,
}

// --- STRUCTURES FOR ALBUM/RELEASE SEARCH ---
#[derive(Deserialize, Debug)]
struct ReleaseSearchResult {
    releases: Vec<Release>,
}

#[derive(Deserialize, Debug)]
struct Release {
    id: String,
    title: String,
    #[serde(rename = "track-count")]
    track_count: Option<u32>,
    #[serde(rename = "release-group")]
    release_group: Option<ReleaseGroup>,
}

#[derive(Deserialize, Debug)]
struct ReleaseGroup {
    id: String,
}

// --- STRUCTURES FOR RELEASE WITH RECORDINGS ---
#[derive(Deserialize, Debug)]
struct ReleaseWithRecordings {
    id: String,
    title: String,
    media: Option<Vec<Medium>>,
}

#[derive(Deserialize, Debug)]
struct Medium {
    tracks: Option<Vec<Track>>,
}

#[derive(Deserialize, Debug)]
struct Track {
    position: Option<u32>,
    title: Option<String>,
    #[serde(rename = "recording")]
    recording: Option<Recording>,
}

#[derive(Deserialize, Debug)]
struct Recording {
    title: Option<String>,
}

// --- RESPONSE STRUCTURE FOR FRONTEND ---
#[derive(Serialize, Debug)]
struct AlbumTracksResponse {
    release_id: String,
    album_name: String,
    track_count: u32,
    tracks: Vec<TrackInfo>,
}

#[derive(Serialize, Debug)]
struct TrackInfo {
    number: u32,
    title: String,
}

// --- CORE PLUGIN ---
struct MusicBrainzMetadata;

impl Plugin for MusicBrainzMetadata {
    fn name(&self) -> String {
        "MusicBrainz".to_string()
    }
    fn version(&self) -> String {
        "1.0.0".to_string()
    }
    fn plugin_type(&self) -> String {
        "metadata".to_string()
    }

    fn metadata(&self, artist_name: &str) -> String {
        println!(
            "DLL [INTERNAL]: Appel metadata() reçu pour '{}'",
            artist_name
        );

        match search_artist(artist_name) {
            Ok(info) => {
                println!("DLL [INTERNAL]: Succès ! Données récupérées.");
                info
            }
            Err(e) => {
                println!("DLL [INTERNAL]: Erreur -> {}", e);
                format!("Erreur plugin : {}", e)
            }
        }
    }
}

// --- HTTP SEARCH FUNCTIONS (Stable version with UREQ) ---
fn search_artist(name: &str) -> Result<String, Box<dyn std::error::Error>> {
    println!("DLL [INTERNAL]: Préparation requête...");

    let url = format!(
        "https://musicbrainz.org/ws/2/artist/?query=artist:{}&fmt=json&limit=1",
        urlencoding::encode(name)
    );

    // Timeout de 5s for preventing app freeze
    let agent = ureq::AgentBuilder::new()
        .timeout_read(Duration::from_secs(5))
        .timeout_write(Duration::from_secs(5))
        .build();

    let response = agent
        .get(&url)
        .set("User-Agent", "NeoKodiPlugin/1.0 (educational-purpose)")
        .call();

    match response {
        Ok(resp) => {
            println!("DLL [INTERNAL]: Réponse reçue ! Traitement JSON...");
            let result: ArtistSearchResult = resp.into_json()?;

            if let Some(artist) = result.artists.first() {
                let mut info = format!("🎵 Artiste : {}", artist.name);
                if let Some(t) = &artist.artist_type {
                    info.push_str(&format!("\nType : {}", t));
                }
                if let Some(c) = &artist.country {
                    info.push_str(&format!("\nPays : {}", c));
                }

                if let Some(ls) = &artist.life_span {
                    if let Some(b) = &ls.begin {
                        info.push_str(&format!("\nDébut : {}", b));
                    }
                    if let Some(e) = &ls.end {
                        info.push_str(&format!(" - Fin : {}", e));
                    }
                }

                Ok(info)
            } else {
                Ok("Aucun artiste trouvé sur MusicBrainz.".to_string())
            }
        }
        Err(e) => {
            println!("DLL [INTERNAL]: Echec HTTP -> {:?}", e);
            Err(Box::new(e))
        }
    }
}

fn search_album_tracks(album_name: &str) -> Result<String, Box<dyn std::error::Error>> {
    println!("DLL [INTERNAL]: Recherche d'album : {}", album_name);

    let agent = ureq::AgentBuilder::new()
        .timeout_read(Duration::from_secs(5))
        .timeout_write(Duration::from_secs(5))
        .build();

    // Step 1: Search for release
    let search_url = format!(
        "https://musicbrainz.org/ws/2/release/?query=release:{}&fmt=json&limit=1",
        urlencoding::encode(album_name)
    );

    let search_response = agent
        .get(&search_url)
        .set("User-Agent", "NeoKodiPlugin/1.0 (educational-purpose)")
        .call()?;

    let search_result: ReleaseSearchResult = search_response.into_json()?;

    if let Some(release) = search_result.releases.first() {
        println!("DLL [INTERNAL]: Album trouvé : {} (ID: {})", release.title, release.id);

        // Step 2: Fetch full release with recordings
        let detail_url = format!(
            "https://musicbrainz.org/ws/2/release/{}?fmt=json&inc=recordings",
            release.id
        );

        let detail_response = agent
            .get(&detail_url)
            .set("User-Agent", "NeoKodiPlugin/1.0 (educational-purpose)")
            .call()?;

        let release_detail: ReleaseWithRecordings = detail_response.into_json()?;

        let mut tracks = Vec::new();

        if let Some(media_list) = release_detail.media {
            for medium in media_list {
                if let Some(track_list) = medium.tracks {
                    for track in track_list {
                        if let Some(pos) = track.position {
                            let title = track.title
                                .or_else(|| track.recording.and_then(|r| r.title))
                                .unwrap_or_else(|| format!("Track {}", pos));
                            tracks.push(TrackInfo {
                                number: pos,
                                title,
                            });
                        }
                    }
                }
            }
        }

        let response = AlbumTracksResponse {
            release_id: release_detail.id,
            album_name: release_detail.title,
            track_count: tracks.len() as u32,
            tracks,
        };

        Ok(serde_json::to_string(&response)?)
    } else {
        Ok(serde_json::to_string(&AlbumTracksResponse {
            release_id: String::new(),
            album_name: album_name.to_string(),
            track_count: 0,
            tracks: vec![],
        })?)
    }
}

// --- EXPORTED FUNCTIONS (The bridge to the application) ---

fn to_c_string(s: String) -> *mut c_char {
    CString::new(s).unwrap_or_default().into_raw()
}

#[unsafe(no_mangle)]
pub extern "C" fn name() -> *mut c_char {
    to_c_string("MusicBrainz".to_string())
}

#[unsafe(no_mangle)]
pub extern "C" fn version() -> *mut c_char {
    to_c_string("1.0.0".to_string())
}

#[unsafe(no_mangle)]
pub extern "C" fn plugin_type() -> *mut c_char {
    let result = panic::catch_unwind(|| {
        let p = MusicBrainzMetadata;
        p.plugin_type()
    });
    match result {
        Ok(s) => to_c_string(s),
        Err(_) => to_c_string("error".to_string()),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn metadata(name_ptr: *const c_char) -> *mut c_char {
    let result = panic::catch_unwind(|| {
        let artist_name = unsafe {
            if name_ptr.is_null() {
                "Inconnu"
            } else {
                CStr::from_ptr(name_ptr).to_str().unwrap_or("Inconnu")
            }
        };

        let plugin = MusicBrainzMetadata;
        plugin.metadata(artist_name)
    });

    match result {
        Ok(s) => to_c_string(s),
        Err(_) => to_c_string("💥 ERREUR INTERNE DU PLUGIN".to_string()),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn album_tracks(album_name_ptr: *const c_char) -> *mut c_char {
    let result = panic::catch_unwind(|| {
        let album_name = unsafe {
            if album_name_ptr.is_null() {
                "Unknown"
            } else {
                CStr::from_ptr(album_name_ptr).to_str().unwrap_or("Unknown")
            }
        };

        match search_album_tracks(album_name) {
            Ok(json) => json,
            Err(e) => {
                let response = AlbumTracksResponse {
                    release_id: String::new(),
                    album_name: album_name.to_string(),
                    track_count: 0,
                    tracks: vec![],
                };
                println!("DLL [INTERNAL]: Album search error: {}", e);
                serde_json::to_string(&response).unwrap_or_default()
            }
        }
    });

    match result {
        Ok(s) => to_c_string(s),
        Err(_) => to_c_string(
            serde_json::json!({
                "release_id": "",
                "album_name": "",
                "track_count": 0,
                "tracks": []
            })
            .to_string(),
        ),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn free_string(s: *mut c_char) {
    unsafe {
        if !s.is_null() {
            let _ = CString::from_raw(s);
        }
    }
}
