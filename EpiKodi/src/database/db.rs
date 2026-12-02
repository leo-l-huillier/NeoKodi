/*

*/

use rusqlite::{Connection, Result};

use crate::library::media_library::ScannedMedia;
use crate::media::data::MediaType;
use std::fs;
use std::path::Path;

#[derive(Debug)]
pub struct MediaRow {
    pub id: i64,
    pub path: String,
    pub title: Option<String>,
    pub duration: Option<f32>,
    pub media_type: MediaType,
    pub last_position: f32,
}

pub struct DB {
    pub conn: Connection,
    pub media_rows: Vec<MediaRow>,
}

impl DB {
    pub fn new() -> Self {
        if !Path::new("db").exists() {
            println!("📁 Dossier 'db' introuvable, création automatique...");
            fs::create_dir("db").expect("Impossible de créer le dossier 'db'");
        }

        DB {
            conn: Connection::open("db/library.db").unwrap(),
            media_rows: Vec::new(),
        }
    }

    pub fn clear_all_media(&self) -> Result<(), rusqlite::Error> {
        self.conn.execute("DELETE FROM media", [])?;
        println!("🗑️ BASE DE DONNÉES VIDÉE");
        Ok(())
    }

    //TODO: check if this is a corrct/clean way to do this
    pub fn init_db(&mut self) -> Result<()> {
        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS artist_metadata (
                id INTEGER PRIMARY KEY,
                artist_name TEXT UNIQUE NOT NULL,
                info TEXT,
                last_updated DATETIME DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        )?;
        self.conn.execute(
            "DELETE FROM artist_metadata
             WHERE lower(trim(info)) LIKE 'error searching for %'
                OR lower(info) LIKE '%api returned status:%'
                OR lower(trim(info)) = 'artist not found'",
            [],
        )?;
        self.conn.execute(
            "
                CREATE TABLE IF NOT EXISTS media (
                    id INTEGER PRIMARY KEY,
                    path TEXT UNIQUE NOT NULL,
                    title TEXT,
                    duration REAL,
                    media_type TEXT,
                    status INTEGER DEFAULT 0,
                    time_stop FLOAT DEFAULT 0.0
                )
            ",
            [],
        )?;
        self.conn.execute(
            "
                CREATE TABLE IF NOT EXISTS tags (
                    id INTEGER PRIMARY KEY,
                    name TEXT UNIQUE NOT NULL
                );
            ",
            [],
        )?;
        self.conn.execute(
            "
                CREATE TABLE IF NOT EXISTS media_tags (
                    media_id INTEGER NOT NULL,
                    tag_id INTEGER NOT NULL,
                    PRIMARY KEY (media_id, tag_id),
                    FOREIGN KEY (media_id) REFERENCES media(id) ON DELETE CASCADE,
                    FOREIGN KEY (tag_id) REFERENCES tags(id) ON DELETE CASCADE
                );
            ",
            [],
        )?;
        self.conn.execute(
            "
                CREATE TABLE IF NOT EXISTS playlists (
                    id INTEGER PRIMARY KEY,
                    name TEXT NOT NULL UNIQUE COLLATE NOCASE
                );
            ",
            [],
        )?;
        self.conn.execute(
            "
                CREATE TABLE IF NOT EXISTS playlist_items (
                    playlist_id INTEGER NOT NULL,
                    media_id INTEGER NOT NULL,
                    position INTEGER DEFAULT 0,
                    PRIMARY KEY (playlist_id, media_id),
                    FOREIGN KEY (playlist_id) REFERENCES playlists(id) ON DELETE CASCADE,
                    FOREIGN KEY (media_id) REFERENCES media(id) ON DELETE CASCADE
                );
            ",
            [],
        )?;
        self.conn.execute(
            "
                CREATE TABLE IF NOT EXISTS artists (
                    id INTEGER PRIMARY KEY,
                    name TEXT NOT NULL UNIQUE COLLATE NOCASE
                )
            ",
            [],
        )?;
        self.conn.execute(
            "
                CREATE TABLE IF NOT EXISTS media_artists (
                    media_id INTEGER NOT NULL,
                    artist_id INTEGER NOT NULL,
                    PRIMARY KEY (media_id, artist_id),
                    FOREIGN KEY (media_id) REFERENCES media(id) ON DELETE CASCADE,
                    FOREIGN KEY (artist_id) REFERENCES artists(id) ON DELETE CASCADE
                )
            ",
            [],
        )?;
        Ok(())
    }

    pub fn sync_media_artists(
        &mut self,
        media_artists: &[(i64, Option<String>)],
    ) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut upsert_artist = tx.prepare(
                "INSERT INTO artists (name) VALUES (?1) ON CONFLICT(name) DO NOTHING",
            )?;
            let mut find_artist =
                tx.prepare("SELECT id FROM artists WHERE name = ?1 COLLATE NOCASE")?;
            let mut link_artist = tx.prepare(
                "INSERT OR IGNORE INTO media_artists (media_id, artist_id) VALUES (?1, ?2)",
            )?;

            for (media_id, artist_name) in media_artists {
                tx.execute(
                    "DELETE FROM media_artists WHERE media_id = ?1",
                    [media_id],
                )?;

                let Some(name) = artist_name.as_deref().map(str::trim).filter(|n| !n.is_empty())
                else {
                    continue;
                };
                upsert_artist.execute([name])?;
                let artist_id: i64 = find_artist.query_row([name], |row| row.get(0))?;
                link_artist.execute((media_id, artist_id))?;
            }
        }
        tx.execute(
            "DELETE FROM artists WHERE NOT EXISTS (
                SELECT 1 FROM media_artists WHERE media_artists.artist_id = artists.id
            )",
            [],
        )?;
        tx.commit()
    }

    pub fn get_all_artists(&self) -> rusqlite::Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "
                SELECT DISTINCT artists.name
                FROM artists
                INNER JOIN media_artists ON media_artists.artist_id = artists.id
                INNER JOIN media ON media.id = media_artists.media_id
                WHERE lower(media.media_type) = 'audio'
                ORDER BY artists.name COLLATE NOCASE
            ",
        )?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        rows.collect()
    }

    //status : 0 = not started, 1 = playing, 2 = finished
    pub fn update_media_status_and_time(
        &mut self,
        media_id: i64,
        status: i32,
        time_stop: f64,
        duration: f32,
    ) -> Result<()> {
        self.conn.execute(
            "
                UPDATE media
                SET status = ?1, time_stop = ?2, duration = ?3
                WHERE id = ?4
            ",
            (status, time_stop, duration, media_id),
        )?;
        Ok(())
    }
    //========MEDIA TABLE METHODS========

    pub fn insert_media(
        &mut self,
        path: &str,
        title: &str,
        duration: f32,
        media_type: &str,
    ) -> Result<()> {
        self.conn.execute(
            "
                INSERT OR IGNORE INTO media (path, title, duration, media_type)
                VALUES (?1, ?2, ?3, ?4)
            ",
            (path, title, duration, media_type),
        )?;
        Ok(())
    }

    pub fn get_all_media(&mut self) -> Result<&Vec<MediaRow>> {
        self.media_rows.clear();
        let mut stmt = self
            .conn
            .prepare("SELECT id, path, title, duration, media_type, time_stop FROM media")?;

        let rows = stmt.query_map([], |row| {
            Ok(MediaRow {
                id: row.get(0)?,
                path: row.get(1)?,
                title: row.get(2)?,
                duration: row.get(3)?,
                media_type: MediaType::from_db(&row.get::<_, String>(4)?).unwrap(),
                last_position: row.get(5)?,
            })
        })?;

        for r in rows {
            //println!("id: {}", r.as_ref().unwrap().id);
            self.media_rows.push(r?);
        }
        Ok(&self.media_rows)
    }

    pub fn print_media_rows(&mut self) {
        //println!("{:#?}", self.media_rows);

        for media in &self.media_rows {
            println!(
                "ID: {}, Path: {}, Title: {:?}, Duration: {:?}, Type: {:?}, Last Position: {}",
                media.id,
                media.path,
                media.title,
                media.duration,
                media.media_type,
                media.last_position
            );
        }
    }

    pub fn upsert_media(&mut self, media: &ScannedMedia) -> rusqlite::Result<()> {
        self.conn.execute(
            "
            INSERT INTO media (path, title, duration, media_type)
            VALUES (?1, ?2, ?3, ?4)
            ON CONFLICT(path) DO UPDATE SET
                title = excluded.title,
                duration = CASE WHEN excluded.duration > 0 THEN excluded.duration ELSE media.duration END,
                media_type = excluded.media_type
            ",
            (
                &media.path,
                &media.name,
                media.duration,
                &media.media_type.to_string(),
            ),
        )?;
        Ok(())
    }

    pub fn upsert_media_from_scan(
        &mut self,
        scanned_media: Vec<ScannedMedia>,
    ) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "
                INSERT INTO media (path, title, duration, media_type)
                VALUES (?1, ?2, ?3, ?4)
                ON CONFLICT(path) DO UPDATE SET
                    title = excluded.title,
                    duration = CASE WHEN excluded.duration > 0 THEN excluded.duration ELSE media.duration END,
                    media_type = excluded.media_type
                ",
            )?;

            for media in scanned_media {
                stmt.execute((
                    &media.path,
                    &media.name,
                    media.duration,
                    &media.media_type.to_string(),
                ))?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn cleanup_missing_media(
        &mut self,
        scanned_media: Vec<ScannedMedia>,
    ) -> rusqlite::Result<()> {
        let scanned_paths: Vec<String> = scanned_media.iter().map(|m| m.path.clone()).collect();
        let placeholders = scanned_paths
            .iter()
            .map(|_| "?")
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!("DELETE FROM media WHERE path NOT IN ({})", placeholders);

        let mut stmt = self.conn.prepare(&sql)?;
        let params: Vec<&dyn rusqlite::ToSql> = scanned_paths
            .iter()
            .map(|p| p as &dyn rusqlite::ToSql)
            .collect();
        stmt.execute(rusqlite::params_from_iter(params))?;
        Ok(())
    }

    //========= TAGS TABLE METHODS========

    pub fn get_or_create_tag(&mut self, name: &str) -> rusqlite::Result<i64> {
        self.conn
            .execute("INSERT OR IGNORE INTO tags (name) VALUES (?1)", [name])?;

        self.conn
            .query_row("SELECT id FROM tags WHERE name = ?1", [name], |row| {
                row.get(0)
            })
    }

    //TODO: y a pas de gestion d'erreur ici c'est important à corriger
    pub fn get_tag_id(&mut self, name: &str) -> rusqlite::Result<i64> {
        self.conn
            .query_row("SELECT id FROM tags WHERE name = ?1", [name], |row| {
                row.get(0)
            })
    }

    pub fn get_all_tags(&mut self) -> rusqlite::Result<Vec<(i64, String)>> {
        let mut stmt = self.conn.prepare(
            "
                SELECT id, name
                FROM tags
                ORDER BY name COLLATE NOCASE ASC
            ",
        )?;

        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;

        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn add_tag_to_media(&mut self, media_id: i64, tag_id: i64) -> rusqlite::Result<()> {
        self.conn.execute(
            "
                INSERT OR IGNORE INTO media_tags (media_id, tag_id)
                VALUES (?1, ?2)
            ",
            (media_id, tag_id),
        )?;
        Ok(())
    }

    pub fn remove_tag_from_media(&mut self, media_id: i64, tag_id: i64) -> rusqlite::Result<()> {
        self.conn.execute(
            "
                DELETE FROM media_tags
                WHERE media_id = ?1 AND tag_id = ?2
            ",
            (media_id, tag_id),
        )?;
        Ok(())
    }

    pub fn remove_tag(&mut self, tag_id: i64) -> rusqlite::Result<()> {
        self.conn.execute(
            "
                DELETE FROM media_tags
                WHERE tag_id = ?1
            ",
            [tag_id],
        )?;
        self.conn.execute(
            "
                DELETE FROM tags
                WHERE id = ?1
            ",
            [tag_id],
        )?;
        Ok(())
    }

    pub fn get_media_by_tag(&mut self, tag_name: &str) -> rusqlite::Result<Vec<i64>> {
        let mut stmt = self.conn.prepare(
            "
                SELECT media.id
                FROM media
                JOIN media_tags ON media.id = media_tags.media_id
                JOIN tags ON tags.id = media_tags.tag_id
                WHERE tags.name = ?1
            ",
        )?;

        let rows = stmt.query_map([tag_name], |row| row.get(0))?;

        Ok(rows.filter_map(Result::ok).collect())
    }

    //========= PLAYLIST TABLE METHODS========

    pub fn create_playlist(&mut self, name: &str) -> rusqlite::Result<i64> {
        self.conn
            .execute("INSERT OR IGNORE INTO playlists (name) VALUES (?1)", [name])?;

        self.conn
            .query_row("SELECT id FROM playlists WHERE name = ?1", [name], |row| {
                row.get(0)
            })
    }

    pub fn delete_playlist(&mut self, playlist_id: i64) -> rusqlite::Result<()> {
        self.conn.execute(
            "DELETE FROM playlist_items WHERE playlist_id = ?1",
            [playlist_id],
        )?;
        self.conn
            .execute("DELETE FROM playlists WHERE id = ?1", [playlist_id])?;
        Ok(())
    }

    pub fn add_media_to_playlist(
        &mut self,
        media_id: i64,
        playlist_id: i64,
    ) -> rusqlite::Result<()> {
        self.conn.execute(
            "
            INSERT OR REPLACE INTO playlist_items
            (playlist_id, media_id)
            VALUES (?1, ?2)
            ",
            (playlist_id, media_id),
        )?;
        Ok(())
    }

    pub fn remove_media_from_playlist(
        &mut self,
        media_id: i64,
        playlist_id: i64,
    ) -> rusqlite::Result<()> {
        self.conn.execute(
            "
            DELETE FROM playlist_items
            WHERE playlist_id = ?1 AND media_id = ?2
            ",
            (playlist_id, media_id),
        )?;
        Ok(())
    }

    pub fn get_media_from_playlist(&mut self, playlist_id: i64) -> rusqlite::Result<Vec<i64>> {
        let mut stmt = self.conn.prepare(
            "
                SELECT media_id
                FROM playlist_items
                WHERE playlist_id = ?1
                ORDER BY position ASC
            ",
        )?;

        let rows = stmt.query_map([playlist_id], |row| row.get(0))?;

        Ok(rows.filter_map(Result::ok).collect())
    }

    //ORDER BY position ASC
    pub fn get_playlist_id(&mut self, name: &str) -> rusqlite::Result<i64> {
        self.conn
            .query_row("SELECT id FROM playlists WHERE name = ?1", [name], |row| {
                row.get(0)
            })
    }

    pub fn get_all_playlists(&mut self) -> rusqlite::Result<Vec<(i64, String)>> {
        let mut stmt = self.conn.prepare(
            "
                SELECT id, name
                FROM playlists
                ORDER BY name COLLATE NOCASE ASC
            ",
        )?;

        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;

        Ok(rows.filter_map(Result::ok).collect())
    }

    //========= PLAYLIST TABLE METHODS========

    pub fn save_artist_metadata(&self, name: &str, info: &str) -> Result<()> {
        if is_failed_artist_metadata(info) {
            return Ok(());
        }

        self.conn.execute(
            "INSERT OR REPLACE INTO artist_metadata (artist_name, info, last_updated) VALUES (?1, ?2, CURRENT_TIMESTAMP)",
            (name, info),
        )?;
        Ok(())
    }

    pub fn get_all_artist_metadata(&self) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT info FROM artist_metadata ORDER BY last_updated ASC")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        Ok(rows
            .filter_map(|row| row.ok())
            .filter(|info| !is_failed_artist_metadata(info))
            .collect())
    }

    //========TESTING PURPOSES ONLY========

    pub fn clear_media_table(&mut self) -> Result<()> {
        self.conn.execute("DELETE FROM media", [])?;
        Ok(())
    }

    pub fn add_sample_data(&mut self) -> Result<()> {
        self.insert_media("path/to/media1.mp4", "Sample Media 1", 300.0, "video")?;
        self.insert_media("path/to/media2.mp3", "Sample Media 2", 200.0, "audio")?;
        self.insert_media("path/to/media3.jpg", "Sample Media 3", 0.0, "image")?;
        Ok(())
    }
}

fn is_failed_artist_metadata(info: &str) -> bool {
    let normalized = info.trim().to_ascii_lowercase();
    normalized.starts_with("error searching for ")
        || normalized.contains("api returned status:")
        || normalized == "artist not found"
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    fn create_test_db() -> DB {
        let conn = Connection::open_in_memory().unwrap();
        let mut db = DB {
            conn,
            media_rows: Vec::new(),
        };
        db.init_db().unwrap();
        db
    }

    #[test]
    fn test_init_db() {
        let mut db = create_test_db();

        assert!(db.init_db().is_ok());
    }

    #[test]
    fn test_insert_media() {
        let mut db = create_test_db();

        assert!(db
            .insert_media("path/to/video.mp4", "Test Video", 120.5, "video")
            .is_ok());
    }

    #[test]
    fn test_get_all_media() {
        let mut db = create_test_db();
        db.insert_media("path/to/video.mp4", "Test Video", 120.5, "video")
            .unwrap();

        let media = db.get_all_media().unwrap();

        assert_eq!(media.len(), 1);
        assert_eq!(media[0].path, "path/to/video.mp4");

        assert_eq!(db.get_all_media().unwrap().len(), 1);
    }

    #[test]
    fn artists_are_persisted_and_deduplicated_case_insensitively() {
        let mut db = create_test_db();
        db.insert_media("one.mp3", "One", 0.0, "Audio").unwrap();
        db.insert_media("two.mp3", "Two", 0.0, "Audio").unwrap();
        db.sync_media_artists(&[
            (1, Some("Artist".to_string())),
            (2, Some("artist".to_string())),
        ])
        .unwrap();

        assert_eq!(db.get_all_artists().unwrap(), vec!["Artist".to_string()]);

        db.sync_media_artists(&[(1, None), (2, None)]).unwrap();
        assert!(db.get_all_artists().unwrap().is_empty());
    }

    #[test]
    fn artist_metadata_history_omits_failed_responses() {
        let mut db = create_test_db();
        let failed_response =
            "Error searching for 'NMIXX': API returned status: 503 Service Unavailable";

        db.conn
            .execute(
                "INSERT INTO artist_metadata (artist_name, info) VALUES (?1, ?2)",
                ("NMIXX", failed_response),
            )
            .unwrap();
        db.save_artist_metadata("Successful artist", "Artist metadata")
            .unwrap();
        db.save_artist_metadata("Failed artist", failed_response)
            .unwrap();
        db.init_db().unwrap();

        assert_eq!(
            db.get_all_artist_metadata().unwrap(),
            vec!["Artist metadata".to_string()]
        );
        let failed_rows: i64 = db
            .conn
            .query_row(
                "SELECT COUNT(*) FROM artist_metadata WHERE artist_name = 'NMIXX'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(failed_rows, 0);
    }

    #[test]
    fn test_get_or_create_tag() {
        let mut db = create_test_db();
        let tag_id1 = db.get_or_create_tag("action").unwrap();
        let tag_id2 = db.get_or_create_tag("action").unwrap();

        assert_eq!(tag_id1, tag_id2);
    }

    #[test]
    fn test_get_tag_id() {
        let mut db = create_test_db();
        db.get_or_create_tag("comedy").unwrap();

        let tag_id = db.get_tag_id("comedy").unwrap();

        assert!(tag_id > 0);
    }

    #[test]
    fn test_add_tag_to_media() {
        let mut db = create_test_db();
        db.insert_media("path/to/video.mp4", "Test Video", 120.5, "video")
            .unwrap();

        let tag_id = db.get_or_create_tag("action").unwrap();

        assert!(db.add_tag_to_media(1, tag_id).is_ok());
    }

    #[test]
    fn test_get_media_by_tag() {
        let mut db = create_test_db();
        db.insert_media("path/to/video1.mp4", "Video 1", 120.0, "video")
            .unwrap();
        db.insert_media("path/to/video2.mp4", "Video 2", 150.0, "video")
            .unwrap();

        let tag_id = db.get_or_create_tag("action").unwrap();
        db.add_tag_to_media(1, tag_id).unwrap();

        let media = db.get_media_by_tag("action").unwrap();

        assert_eq!(media.len(), 1);
        assert_eq!(media[0], 1);
    }

    #[test]
    fn test_create_playlist() {
        let mut db = create_test_db();
        let playlist_id = db.create_playlist("My Playlist").unwrap();

        assert!(playlist_id > 0);
    }

    #[test]
    fn test_add_media_to_playlist() {
        let mut db = create_test_db();
        db.insert_media("path/to/video.mp4", "Test Video", 120.5, "video")
            .unwrap();
        let playlist_id = db.create_playlist("My Playlist").unwrap();

        db.add_media_to_playlist(1, playlist_id).unwrap();
        assert_eq!(db.get_media_from_playlist(playlist_id).unwrap(), vec![1]);
    }

    /*#[test]
    #[ignore]
    fn test_get_media_from_playlist() {
        let mut db = create_test_db();
        db.insert_media("path/to/video1.mp4", "Video 1", 120.0, "video")
            .unwrap();
        db.insert_media("path/to/video2.mp4", "Video 2", 150.0, "video")
            .unwrap();

        let playlist_id = db.create_playlist("My Playlist").unwrap();
        db.add_media_to_playlist(1, playlist_id).unwrap();
        db.add_media_to_playlist(2, playlist_id).unwrap();

        let media = db.get_media_from_playlist(playlist_id).unwrap();

        assert_eq!(media.len(), 2);
    }*/

    #[test]
    fn test_get_playlist_id() {
        let mut db = create_test_db();
        db.create_playlist("Test Playlist").unwrap();
        let id = db.get_playlist_id("Test Playlist").unwrap();

        assert!(id > 0);
    }

    #[test]
    fn test_clear_media_table() {
        let mut db = create_test_db();
        db.insert_media("path/to/video.mp4", "Test Video", 120.5, "video")
            .unwrap();

        assert!(db.clear_media_table().is_ok());
        let media = db.get_all_media().unwrap();

        assert_eq!(media.len(), 0);
    }

    #[test]
    fn test_update_media_status_and_time() {
        let mut db = create_test_db();
        db.insert_media("path/to/video.mp4", "Test Video", 0.0, "video")
            .unwrap();

        // On simule qu'on a regardé 1h (3600 sec) sur un film de 2h (7200 sec)
        let res = db.update_media_status_and_time(1, 1, 3600.0, 7200.0);
        assert!(res.is_ok());

        let media_list = db.get_all_media().unwrap();
        assert_eq!(media_list.len(), 1);
        assert_eq!(media_list[0].last_position, 3600.0);
        assert_eq!(media_list[0].duration, Some(7200.0));
    }

    #[test]
    fn test_remove_tag_from_media() {
        let mut db = create_test_db();
        db.insert_media("/path.mp4", "Vid", 0.0, "video").unwrap();
        let tag_id = db.get_or_create_tag("sci-fi").unwrap();

        db.add_tag_to_media(1, tag_id).unwrap();
        assert!(db.remove_tag_from_media(1, tag_id).is_ok());

        let media = db.get_media_by_tag("sci-fi").unwrap();
        assert_eq!(media.len(), 0); // Le tag a bien été retiré
    }

    #[test]
    fn test_delete_playlist_cascade() {
        let mut db = create_test_db();
        let pid = db.create_playlist("Soirée").unwrap();
        db.insert_media("/audio.mp3", "Zik", 0.0, "audio").unwrap();
        db.add_media_to_playlist(1, pid).unwrap();

        assert!(db.delete_playlist(pid).is_ok());

        let media = db.get_media_from_playlist(pid).unwrap();
        assert_eq!(media.len(), 0); // La playlist a disparu
    }
}
