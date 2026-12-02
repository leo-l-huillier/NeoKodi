// ui/utils.rs
// Shared utility functions used across components

/// Builds a local HTTP URL for a given file path, suitable for the embedded Warp server.
///
/// - Normalises backslashes to forward slashes (Windows compatibility)
/// - Handles Windows drive letters (e.g. "C:/Films/video.mp4" → "http://127.0.0.1:3030/drives/c/Films/video.mp4")
/// - Each path segment is URL-encoded individually so slashes are preserved
pub fn make_url(full_path: &str, _root_path: &str) -> String {
    let clean_path = full_path.replace('\\', "/");

    // Handle Windows drive letters (e.g. "C:/...")
    if let Some(colon_idx) = clean_path.find(':') {
        if colon_idx == 1 {
            let drive_letter = clean_path[0..1].to_lowercase();

            let path_after_drive = if clean_path.len() > 3 {
                &clean_path[3..]
            } else {
                ""
            };

            // Encode each segment separately so '/' delimiters survive
            let encoded_parts: Vec<String> = path_after_drive
                .split('/')
                .map(|part| urlencoding::encode(part).to_string())
                .collect();

            let url = format!(
                "http://127.0.0.1:3030/drives/{}/{}",
                drive_letter,
                encoded_parts.join("/")
            );

            println!("🔗 URL: {} -> {}", full_path, url);
            return url;
        }
    }

    // Fallback for paths without a drive letter
    let encoded_path = urlencoding::encode(&clean_path).to_string();
    format!("http://127.0.0.1:3030/media/{}", encoded_path)
}
