/*
This file contains constant values used throughout the application
TODO: check the if there is a correct way to do that and good practices
*/

pub const SOURCE_FILE: &str = "db/sources.json";
pub const MEDIA_DB_FILE: &str = "db/library.db";

pub const DEBUG: bool = true;
pub const LOG_FILE: &str = "epikodi.log";
pub const LOG_FILE_MEDIA_ITEMS: &str = "media_items.log";
pub const LOG_IN_CONSOLE: bool = false;

pub const AUDIO_EXTS: [&str; 5] = ["mp3", "wav", "flac", "ogg", "mp4"];
pub const VIDEO_EXTS: [&str; 4] = ["mp4", "mkv", "avi", "mov"];
pub const IMAGE_EXTS: [&str; 4] = ["jpg", "png", "bmp", "gif"];

pub const PLUGIN_DIR: &str = "./plugins/";
pub const PLUGIN_EXT: &str = if cfg!(target_os = "windows") {
    "dll"
} else if cfg!(target_os = "macos") {
    "dylib"
} else {
    "so"
};

pub const MUSIC_ALBUMS_DIR: &str = "./media/music/album";

pub const MUSIC_OUTPUT_DIR: &str = "./media/music/album";

// Media status constants
pub const NOT_STARTED: i32 = 0;
pub const PLAYING: i32 = 1;
pub const FINISHED: i32 = 2;


pub const MUSIC_FORMAT: &str = "flac"; //mp3, flac
pub const MUSIC_MAX_PARALLEL_DOWNLOADS: usize = 3;
pub const MAX_SEARCH_RESULTS: u32 = 10;


pub const LIDARR_URL: &str = "http://localhost:8686";
pub const LIDARR_API_KEY: &str = "48d1e3fd086548cc826ee55ee722e37c";
pub const QBIT_URL: &str = "http://localhost:8075";


pub const LIDARR_ROOT_FOLDER: &str = "C:\\Users\\Public\\Downloads";
pub const LIDARR_QUALITY_PROFILE_ID: u32 = 2;  // Lossless
pub const LIDARR_METADATA_PROFILE_ID: u32 = 1; // Standard