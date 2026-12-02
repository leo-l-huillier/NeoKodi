use std::path::{Path, PathBuf};
use crate::constants::LOG_FILE;
use crate::logger::logger::Logger;
use crate::music_download::album_resolver;
use crate::plugin::plugin_manager::PluginManager;

fn is_audio_file(filename: &str) -> bool {
    let ext = filename.to_lowercase();
    ext.ends_with(".mp3") || ext.ends_with(".flac") || ext.ends_with(".wav")
        || ext.ends_with(".m4a") || ext.ends_with(".ogg") || ext.ends_with(".aac")
}

pub fn rename_album_tracks(
    album_path: &str,
    plugin_manager: &mut PluginManager,
) -> Result<(usize, Vec<String>), String> {
    let logger = Logger::new(LOG_FILE);
    let path = Path::new(album_path);

    logger.info(&format!("🎵 Starting album track rename process from MusicBrainz: {}", album_path));

    if !path.exists() {
        let err = format!("Album directory not found: {}", album_path);
        logger.error(&err);
        return Err(err);
    }

    if !path.is_dir() {
        let err = format!("Path is not a directory: {}", album_path);
        logger.error(&err);
        return Err(err);
    }

    // Extract album name from path (last segment)
    let album_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Unknown")
        .to_string();

    logger.info(&format!("🔍 Searching MusicBrainz for album: {}", album_name));

    // Fetch tracks from MusicBrainz
    let tracks_result = album_resolver::fetch_album_tracks(&album_name, plugin_manager);

    let tracks = match tracks_result {
        Ok(t) => {
            logger.info(&format!("📊 Found {} tracks in MusicBrainz database", t.len()));
            t
        }
        Err(e) => {
            logger.warning(&format!("⚠️ Failed to fetch album tracks: {}. Skipping rename.", e));
            return Err(e);
        }
    };

    // Collect audio files
    let mut entries: Vec<PathBuf> = std::fs::read_dir(path)
        .map_err(|e| format!("Could not read directory: {}", e))?
        .filter_map(|e| e.ok().map(|entry| entry.path()))
        .filter(|p| p.is_file())
        .filter(|p| {
            if let Some(filename) = p.file_name().and_then(|n| n.to_str()) {
                is_audio_file(filename)
            } else {
                false
            }
        })
        .collect();

    entries.sort();

    logger.debug(&format!("🎵 Found {} audio files to process", entries.len()));

    if entries.len() != tracks.len() {
        logger.warning(&format!(
            "⚠️ Warning: {} audio files, {} tracks in DB. Using first {}",
            entries.len(),
            tracks.len(),
            entries.len().min(tracks.len())
        ));
    }

    let mut renamed_count = 0;
    let mut renamed_files = Vec::new();

    // Rename files based on MusicBrainz data
    for (file_idx, entry) in entries.iter().enumerate() {
        if file_idx >= tracks.len() {
            break;
        }

        if let Some(filename) = entry.file_name().and_then(|n| n.to_str()) {
            let (track_number, track_title) = &tracks[file_idx];

            if let Some(ext_idx) = filename.rfind('.') {
                let ext = &filename[ext_idx..];
                let new_filename = format!("{:02} - {}{}", track_number, track_title, ext);
                let new_path = entry.parent().unwrap().join(&new_filename);

                match std::fs::rename(entry, &new_path) {
                    Ok(_) => {
                        renamed_count += 1;
                        renamed_files.push(new_filename.clone());
                        logger.info(&format!("✅ Renamed: {} → {}", filename, new_filename));
                    }
                    Err(e) => {
                        logger.warning(&format!("❌ Failed to rename {}: {}", filename, e));
                    }
                }
            }
        }
    }

    logger.info(&format!(
        "✨ Album rename complete: {} tracks renamed from MusicBrainz",
        renamed_count
    ));
    Ok((renamed_count, renamed_files))
}
