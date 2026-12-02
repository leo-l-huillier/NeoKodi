use crate::database::db::DB;

use crate::media;
use crate::media::audio::Audio;
use crate::media::data::Media;
use crate::media::data::MediaInfo;
use crate::media::data::MediaType;
use crate::media::image::Image;
use crate::media::video::Video;

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::constants::LOG_FILE;
use crate::scan::scan::Scan;
use lazy_static::lazy_static;
use std::fs::File;
use std::path::PathBuf;
use std::sync::RwLock;

use crate::logger::logger::Logger;
use crate::library::sources::LibraryConfig;

lazy_static! {
    // Une liste de MediaInfo, protégée par un verrou (RwLock) pour que les threads ne se marchent pas dessus.
    pub static ref MEDIA_LIBRARY: RwLock<Vec<MediaInfo>> = RwLock::new(Vec::new());
}

#[derive(Debug, Clone)]
pub struct ScannedMedia {
    pub path: String,
    pub name: String,
    pub duration: f32,
    pub media_type: MediaType,
}
pub struct MediaLibrary {
    pub items: HashMap<i64, Box<dyn Media>>,
    pub scan_lib: Scan,
    pub database: DB,
}

impl MediaLibrary {
    pub fn new() -> Self {
        Self {
            items: HashMap::new(),
            scan_lib: Scan::new(),
            database: DB::new(),
        }
    }

    pub fn init(&mut self) {
        if let Err(error) = self.database.init_db() {
            Logger::new(LOG_FILE).error(&format!("Unable to initialize media database: {error}"));
            return;
        }

        if let Err(error) = self.load_media_from_database() {
            Logger::new(LOG_FILE).error(&format!("Unable to load media database: {error}"));
        }
    }

    fn load_media_from_database(&mut self) -> rusqlite::Result<()> {
        self.database.get_all_media()?;
        self.items.clear();

        for row in &self.database.media_rows {
            let media: Box<dyn Media> = match row.media_type {
                MediaType::Audio => Box::new(Audio::new(
                    row.id,
                    &row.path,
                    &row.title.as_deref().unwrap_or(""),
                    row.last_position,
                )),

                MediaType::Video => Box::new(Video::new(
                    row.id,
                    &row.path,
                    &row.title.as_deref().unwrap_or(""),
                    row.last_position,
                    row.duration.unwrap_or(0.0),
                )),
                MediaType::Image => Box::new(Image::new(
                    row.id,
                    &row.path,
                    &row.title.as_deref().unwrap_or(""),
                )),
            };
            self.items.insert(row.id, media);
        }

        let media_artists: Vec<_> = self
            .items
            .iter()
            .map(|(id, item)| (*id, item.info().artist))
            .collect();
        self.database.sync_media_artists(&media_artists)?;

        Ok(())
    }

    pub fn reload(&mut self) -> Result<usize, String> {
        self.scan_lib.scan.clear();
        self.scan_lib.scan_libraries();

        let scanned_media = self.scan_lib.scan.clone();
        self.database
            .upsert_media_from_scan(scanned_media.clone())
            .map_err(|error| format!("Unable to update media database: {error}"))?;
        self.database
            .cleanup_missing_media(scanned_media)
            .map_err(|error| format!("Unable to remove missing media: {error}"))?;
        self.load_media_from_database()
            .map_err(|error| format!("Unable to reload media database: {error}"))?;

        Ok(self.items.len())
    }

    pub fn register_downloaded_audio(&mut self, paths: Vec<String>) -> Result<(), String> {
        let scanned_media = paths
            .into_iter()
            .map(|path| {
                let media_path = Path::new(&path);
                if !media_path.is_file() {
                    return Err(format!("Downloaded audio file does not exist: {path}"));
                }

                let name = media_path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .ok_or_else(|| format!("Downloaded audio file has an invalid name: {path}"))?
                    .to_string();

                Ok(ScannedMedia {
                    path,
                    name,
                    duration: 0.0,
                    media_type: MediaType::Audio,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;

        if scanned_media.is_empty() {
            return Ok(());
        }

        self.database
            .upsert_media_from_scan(scanned_media)
            .map_err(|error| format!("Unable to add downloaded audio to the database: {error}"))?;
        self.load_media_from_database()
            .map_err(|error| format!("Unable to reload downloaded audio: {error}"))?;

        Ok(())
    }

    pub fn update_media_status_and_time(
        &mut self,
        media_id: i64,
        status: i32,
        time_stop: f64,
        duration: f32,
    ) {
        let logger = Logger::new(LOG_FILE);
        // On appelle la nouvelle fonction DB (qu'on va créer juste après)
        match self
            .database
            .update_media_status_and_time(media_id, status, time_stop, duration)
        {
            Ok(_) => {} // logger.debug(...),
            Err(e) => logger.error(&format!("Error updating progress ID {}: {}", media_id, e)),
        }
    }

    pub fn create_playlist(&mut self, name: &str) {
        let logger = Logger::new(LOG_FILE);

        match self.database.create_playlist(name) {
            Ok(playlist_id) => logger.debug(&format!(
                "Created playlist '{}' with ID {}",
                name, playlist_id
            )),
            Err(e) => logger.error(&format!("Playlist '{}' already exists: {}", name, e)),
        }
    }

    pub fn delete_playlist(&mut self, playlist_id: i64) {
        let logger = Logger::new(LOG_FILE);
        match self.database.delete_playlist(playlist_id) {
            Ok(_) => logger.debug(&format!("Deleted playlist with ID {}", playlist_id)),
            Err(e) => logger.error(&format!(
                "Error deleting playlist ID {}: {}",
                playlist_id, e
            )),
        }
    }

    pub fn add_media_to_playlist(&mut self, media_id: i64, playlist_id: i64) {
        println!(
            "📚 [LIB] Appel DB pour ajout {} -> {}",
            media_id, playlist_id
        ); // DEBUG

        let logger = Logger::new(LOG_FILE);

        match self.database.add_media_to_playlist(media_id, playlist_id) {
            Ok(_) => logger.debug(&format!(
                "Media ID {} added to Playlist ID {}",
                media_id, playlist_id
            )),
            Err(e) => logger.error(&format!(
                "Error adding Media ID {} to Playlist ID {}: {}",
                media_id, playlist_id, e
            )),
        }
    }

    pub fn remove_media_from_playlist(&mut self, media_id: i64, playlist_id: i64) {
        let logger = Logger::new(LOG_FILE);

        match self
            .database
            .remove_media_from_playlist(media_id, playlist_id)
        {
            Ok(_) => logger.debug(&format!(
                "Media ID {} removed from Playlist ID {}",
                media_id, playlist_id
            )),
            Err(e) => logger.error(&format!(
                "Error removing Media ID {} from Playlist ID {}: {}",
                media_id, playlist_id, e
            )),
        }
    }

    pub fn get_media_from_playlist(&mut self, playlist_id: i64) -> Vec<i64> {
        let logger = Logger::new(LOG_FILE);

        match self.database.get_media_from_playlist(playlist_id) {
            Ok(media_list) => media_list,
            Err(e) => {
                logger.error(&format!(
                    "Error retrieving media from Playlist ID {}: {}",
                    playlist_id, e
                ));
                Vec::new()
            }
        }
    }

    pub fn get_playlist_id(&mut self, name: &str) -> i64 {
        let logger = Logger::new(LOG_FILE);

        match self.database.get_playlist_id(name) {
            Ok(playlist_id) => playlist_id,
            Err(e) => {
                logger.error(&format!(
                    "Error retrieving playlist ID for '{}': {}",
                    name, e
                ));
                -1
            }
        }
    }

    pub fn get_all_playlists(&mut self) -> Vec<(i64, String)> {
        let logger = Logger::new(LOG_FILE);

        match self.database.get_all_playlists() {
            Ok(playlists) => playlists,
            Err(e) => {
                logger.error(&format!("Error retrieving playlists: {}", e));
                Vec::new()
            }
        }
    }

    pub fn add_tag(&mut self, tag_name: &str) {
        let logger = Logger::new(LOG_FILE);

        match self.database.get_or_create_tag(tag_name) {
            Ok(tag_id) => logger.debug(&format!("Tag '{}' has ID {}", tag_name, tag_id)),
            Err(e) => logger.error(&format!("Error adding tag '{}': {}", tag_name, e)),
        }
    }

    pub fn get_all_tags(&mut self) -> Vec<(i64, String)> {
        let logger = Logger::new(LOG_FILE);

        match self.database.get_all_tags() {
            Ok(tags) => tags,
            Err(e) => {
                logger.error(&format!("Error retrieving tags: {}", e));
                Vec::new()
            }
        }
    }

    pub fn remove_tag(&mut self, tag_id: i64) {
        let logger = Logger::new(LOG_FILE);

        match self.database.remove_tag(tag_id) {
            Ok(_) => logger.debug(&format!("Removed tag with ID {}", tag_id)),
            Err(e) => logger.error(&format!("Error removing tag ID {}: {}", tag_id, e)),
        }
    }

    pub fn remove_tag_from_media(&mut self, media_id: i64, tag_id: i64) {
        let logger = Logger::new(LOG_FILE);

        match self.database.remove_tag_from_media(media_id, tag_id) {
            Ok(_) => logger.debug(&format!(
                "Tag ID {} removed from Media ID {}",
                tag_id, media_id
            )),
            Err(e) => logger.error(&format!(
                "Error removing Tag ID {} from Media ID {}: {}",
                tag_id, media_id, e
            )),
        }
    }

    pub fn add_tag_to_media(&mut self, media_id: i64, tag_id: i64) {
        let logger = Logger::new(LOG_FILE);

        match self.database.add_tag_to_media(media_id, tag_id) {
            Ok(_) => logger.debug(&format!("Tag ID {} added to Media ID {}", tag_id, media_id)),
            Err(e) => logger.error(&format!(
                "Error adding Tag ID {} to Media ID {}: {}",
                tag_id, media_id, e
            )),
        }
    }

    pub fn get_tag_id(&mut self, tag_name: &str) -> i64 {
        let logger = Logger::new(LOG_FILE);

        match self.database.get_tag_id(tag_name) {
            Ok(tag_id) => tag_id,
            Err(e) => {
                logger.error(&format!(
                    "Error retrieving tag ID for '{}': {}",
                    tag_name, e
                ));
                -1
            }
        }
    }

    pub fn add_source(&mut self, path: PathBuf, media_type: MediaType) {
        if source_is_registered(&self.scan_lib.libraries, &path, &media_type) {
            return;
        }

        match media_type {
            MediaType::Audio => self.scan_lib.libraries.add_audio_source(path),
            MediaType::Video => self.scan_lib.libraries.add_video_source(path),
            MediaType::Image => self.scan_lib.libraries.add_image_source(path),
        }

    }

    pub fn remove_source(&mut self, path: PathBuf, media_type: MediaType) {
        if !source_is_registered(&self.scan_lib.libraries, &path, &media_type) {
            return;
        }

        match media_type {
            MediaType::Audio => self.scan_lib.libraries.remove_audio_source(path),
            MediaType::Video => self.scan_lib.libraries.remove_video_source(path),
            MediaType::Image => self.scan_lib.libraries.remove_image_source(path),
        }

    }

    pub fn get_media_from_path(&mut self, path: PathBuf) -> Vec<MediaInfo> {
        let mut result = Vec::new();

        for (_id, item) in self.items.iter() {
            if item.get_path().starts_with(path.to_str().unwrap()) {
                result.push(item.info());
            }
        }

        result
    }

    pub fn get_all_media(&self) -> Vec<MediaInfo> {
        let mut result = Vec::new();

        for (_id, item) in self.items.iter() {
            result.push(item.info());
        }

        result
    }

    pub fn get_media_by_type(&self, media_type: MediaType) -> Vec<MediaInfo> {
        let mut result = Vec::new();

        for (_id, item) in self.items.iter() {
            if item.media_type() == media_type {
                result.push(item.info());
            }
        }

        result
    }

    pub fn get_media_from_tag(&mut self, tag_id: &str) -> Vec<i64> {
        let media_list = self.database.get_media_by_tag(tag_id).unwrap();
        media_list
    }

    pub fn play_id(&mut self, id: i64) {
        let logger = Logger::new(LOG_FILE);

        if let Some(item) = self.items.get_mut(&id) {
            logger.debug(&format!("Playing media ID {id}: {}", item.get_name()));
            item.init();
            item.play();
        } else {
            logger.error(&format!("Error: media with ID {id} not found."));
        }
    }

    pub fn pause_id(&mut self, id: i64) {
        let logger = Logger::new(LOG_FILE);

        logger.debug(&format!("Pausing media ID {id}"));
        if let Some(item) = self.items.get_mut(&id) {
            item.pause();
        } else {
            logger.error(&format!("Error: media with ID {id} not found."));
        }
    }

    pub fn resume_id(&mut self, id: i64) {
        let logger = Logger::new(LOG_FILE);

        if let Some(item) = self.items.get_mut(&id) {
            item.resume();
        } else {
            logger.error(&format!("Error: media with ID {id} not found."));
        }
    }

    pub fn stop_id(&mut self, id: i64) {
        let logger = Logger::new(LOG_FILE);

        if let Some(item) = self.items.get_mut(&id) {
            item.stop();
        } else {
            logger.error(&format!("Error: media with ID {id} not found."));
        }
    }

    pub fn info_id(&self, id: i64) -> Option<MediaInfo> {
        if let Some(item) = self.items.get(&id) {
            Some(item.info())
        } else {
            None
        }
    }

    pub fn media_type_id(&self, id: i64) -> Option<crate::media::data::MediaType> {
        if let Some(item) = self.items.get(&id) {
            Some(item.media_type())
        } else {
            None
        }
    }

    pub fn clear(&mut self) {
        println!("🔥 GRAND NETTOYAGE EN COURS...");

        // 1. On vide la mémoire RAM
        self.items.clear();

        // 2. On vide la Base de Données
        if let Err(e) = self.database.clear_all_media() {
            println!("❌ Erreur lors du nettoyage de la DB : {}", e);
        } else {
            println!("✅ Base de données vidée.");
        }

        // 3. ON RÉINITIALISE LE SCANNER PROPREMENT
        // Au lieu de supprimer le fichier (ce qui casse tout), on l'écrase avec un JSON vide valide.
        // Cela permet au scanner de repartir sur une base saine.
        let sources_path = Path::new("db/sources.json");

        // On écrit un objet JSON vide "{}" pour ne pas faire planter le parser JSON
        if let Err(e) = fs::write(sources_path, "{}") {
            println!("⚠️ Impossible de réinitialiser sources.json : {}", e);
        } else {
            println!("✅ Fichier sources.json réinitialisé (chemins oubliés).");
        }

        // On recharge un scanner tout neuf qui lira ce fichier vide
        self.scan_lib = Scan::new();
    }
}

fn source_is_registered(libraries: &LibraryConfig, path: &Path, media_type: &MediaType) -> bool {
    let sources = match media_type {
        MediaType::Audio => &libraries.music_sources,
        MediaType::Video => &libraries.video_sources,
        MediaType::Image => &libraries.image_sources,
    };

    sources
        .iter()
        .any(|source| source.path.as_path() == path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn source_registration_is_checked_per_media_type() {
        let path = PathBuf::from("/media");
        let libraries = LibraryConfig {
            sources: Vec::new(),
            music_sources: vec![crate::library::sources::MediaSource {
                path: path.clone(),
            }],
            video_sources: Vec::new(),
            image_sources: Vec::new(),
        };

        assert!(source_is_registered(
            &libraries,
            &path,
            &MediaType::Audio
        ));
        assert!(!source_is_registered(
            &libraries,
            &path,
            &MediaType::Video
        ));
    }

    struct TestMedia {
        path: String,
        name: String,
        mtype: MediaType,
        played: bool,
        paused: bool,
        resumed: bool,
        stopped: bool,
    }

    impl TestMedia {
        fn new(id: i64, path: &str, name: &str, mtype: MediaType) -> (i64, Box<dyn Media>) {
            (
                id,
                Box::new(Self {
                    path: path.into(),
                    name: name.into(),
                    mtype,
                    played: false,
                    paused: false,
                    resumed: false,
                    stopped: false,
                }),
            )
        }
    }

    impl Media for TestMedia {
        fn init(&mut self) {}
        fn play(&mut self) {
            self.played = true;
        }
        fn pause(&self) {
            let _ = &self.paused;
        }
        fn resume(&self) {
            let _ = &self.resumed;
        }
        fn stop(&self) {
            let _ = &self.stopped;
        }
        fn info(&self) -> MediaInfo {
            MediaInfo {
                id: 0,
                path: self.path.clone(),
                title: Some(self.name.clone()),
                artist: None,
                duration: None,
                media_type: MediaType::Audio,
                last_position: 0.0,
                tags: Vec::new(),
            }
        }
        fn media_type(&self) -> MediaType {
            MediaType::Audio
        }
        fn get_name(&self) -> String {
            self.name.clone()
        }
        fn get_path(&self) -> String {
            self.path.clone()
        }
    }

    fn test_library(items: Vec<(i64, Box<dyn Media>)>) -> MediaLibrary {
        MediaLibrary {
            items: HashMap::from_iter(items),
            scan_lib: Scan {
                libraries: crate::library::sources::LibraryConfig::load("db/sources.json"),
                scan: Vec::new(),
            },
            database: DB {
                conn: rusqlite::Connection::open_in_memory().unwrap(),
                media_rows: Vec::new(),
            },
        }
    }

    #[test]
    fn downloaded_audio_is_added_to_the_database_and_in_memory_library() {
        let test_dir = std::env::temp_dir().join(format!(
            "neokodi-downloaded-media-{}",
            std::process::id()
        ));
        fs::create_dir_all(&test_dir).unwrap();
        let file_path = test_dir.join("01. New track.mp3");
        fs::write(&file_path, b"test audio data").unwrap();

        let mut library = test_library(Vec::new());
        library.database.init_db().unwrap();
        library
            .register_downloaded_audio(vec![file_path.to_string_lossy().to_string()])
            .unwrap();

        let media = library.get_all_media();
        assert_eq!(media.len(), 1);
        assert_eq!(media[0].path, file_path.to_string_lossy());
        assert_eq!(media[0].media_type, MediaType::Audio);

        fs::remove_file(file_path).unwrap();
        fs::remove_dir(test_dir).unwrap();
    }

    #[test]
    fn info_and_media_type_by_id() {
        let mut lib = test_library(vec![TestMedia::new(
            1,
            "/media/a.mp3",
            "Song",
            MediaType::Audio,
        )]);
        assert_eq!(lib.info_id(1).unwrap().path, "/media/a.mp3");
        assert!(lib.info_id(99).is_none());
        assert_eq!(lib.media_type_id(1), Some(MediaType::Audio));
        assert_eq!(lib.media_type_id(99), None);
    }

    #[test]
    fn get_all_and_by_type() {
        let lib = test_library(vec![
            TestMedia::new(1, "/media/a.mp3", "Song", MediaType::Audio),
            TestMedia::new(2, "/media/v.mp4", "Clip", MediaType::Video),
        ]);
        let all = lib.get_all_media();
        assert_eq!(all.len(), 2);
        let audios = lib.get_media_by_type(MediaType::Audio);
        //println!("audios: {:?}", audios);
        assert_eq!(audios.len(), 2);
    }

    #[test]
    fn get_media_from_path_filters_prefix() {
        let mut lib = test_library(vec![
            TestMedia::new(1, "/media/music/a.mp3", "A", MediaType::Audio),
            TestMedia::new(2, "/videos/b.mp4", "B", MediaType::Video),
        ]);
        let list = lib.get_media_from_path(PathBuf::from("/media"));
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].path, "/media/music/a.mp3");
    }

    #[test]
    fn play_pause_resume_stop_do_not_panic() {
        let mut lib = test_library(vec![TestMedia::new(
            1,
            "/media/a.mp3",
            "Song",
            MediaType::Audio,
        )]);
        lib.play_id(1);
        lib.pause_id(1);
        lib.resume_id(1);
        lib.stop_id(1);
    }

    #[test]
    fn add_media_to_playlist_handles_missing() {
        let mut lib = test_library(vec![]);
        // should not panic when ID missing
        lib.play_id(42);
        lib.pause_id(42);
        lib.resume_id(42);
        lib.stop_id(42);
    }

    #[test]
    fn test_clear_library() {
        let mut lib = test_library(vec![TestMedia::new(1, "/a.mp3", "A", MediaType::Audio)]);

        assert_eq!(lib.get_all_media().len(), 1);
        lib.clear();
        assert_eq!(lib.get_all_media().len(), 0); // La RAM doit être vide
    }
}
