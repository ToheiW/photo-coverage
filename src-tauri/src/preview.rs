//! Serves photos to the webview. JPEG, PNG and the rest go out as they are;
//! HEIC is converted once through macOS's platform decoder into a small JPEG,
//! because WebKit cannot render the raw container.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use tauri::http::{header, Request, Response, StatusCode};
use tauri::{AppHandle, Manager};

/// Longest side of a display-sized JPEG. Only HEIC goes through this, and only
/// once per file: the result is cached beside the database. Decoding dominates
/// the cost, so a smaller JPEG mainly saves transfer and webview work.
const PREVIEW_SIDE: u32 = 1000;

static STAGING: AtomicU64 = AtomicU64::new(0);

pub fn serve(app: &AppHandle, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let Some(path) = requested_path(request) else {
        return error(StatusCode::BAD_REQUEST, "No photo was requested.");
    };
    let vault_root = app
        .try_state::<crate::commands::Db>()
        .and_then(|db| db.vault_root());
    let resolved = match crate::vault::resolve_preview_path(vault_root.as_deref(), &path) {
        Ok(resolved) => resolved,
        Err(message) => return error(StatusCode::BAD_REQUEST, &message),
    };
    let Some(cache) = app.path().app_data_dir().ok().map(|dir| dir.join("previews")) else {
        return error(StatusCode::INTERNAL_SERVER_ERROR, "The app data folder is unavailable.");
    };
    match load(&resolved, &cache) {
        Ok((bytes, mime)) => Response::builder()
            .header(header::CONTENT_TYPE, mime)
            .header(header::CONTENT_LENGTH, bytes.len())
            .header(header::CACHE_CONTROL, "max-age=86400")
            .body(bytes)
            .unwrap_or_else(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "The photo could not be sent.")),
        Err(message) => error(StatusCode::NOT_FOUND, &message),
    }
}

fn requested_path(request: &Request<Vec<u8>>) -> Option<String> {
    let raw = request
        .uri()
        .query()?
        .split('&')
        .find_map(|pair| pair.strip_prefix("p="))?;
    percent_decode(raw)
}

pub(crate) fn load(path: &Path, cache: &Path) -> Result<(Vec<u8>, &'static str), String> {
    let extension = extension_of(path);
    let (file, mime) = if extension == "heic" || extension == "heif" {
        (preview_jpeg(path, cache)?, "image/jpeg")
    } else {
        (path.to_path_buf(), content_type(&extension))
    };
    let bytes = std::fs::read(&file).map_err(|error| format!("Could not read the photo: {error}"))?;
    Ok((bytes, mime))
}

/// Converts HEIC to a cached JPEG, writing through a staging name so a second
/// request never reads a half-written file.
fn preview_jpeg(path: &Path, cache: &Path) -> Result<PathBuf, String> {
    let metadata =
        std::fs::metadata(path).map_err(|error| format!("Could not read the photo file: {error}"))?;
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|age| age.as_secs())
        .unwrap_or(0);
    let stem = format!("{}-{}-{}", crate::photo_cache::fingerprint(path), modified, PREVIEW_SIDE);
    let target = cache.join(format!("{stem}.jpg"));
    if target.is_file() {
        return Ok(target);
    }
    std::fs::create_dir_all(cache)
        .map_err(|error| format!("Could not create the photo cache: {error}"))?;
    let staged = cache.join(format!(
        "{stem}-{}-{}.jpg",
        std::process::id(),
        STAGING.fetch_add(1, Ordering::Relaxed)
    ));
    let side = PREVIEW_SIDE.to_string();
    let status = Command::new("sips")
        .args(["-s", "format", "jpeg", "-Z", &side])
        .arg(path)
        .arg("--out")
        .arg(&staged)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| format!("HEIC photos cannot be decoded on this system: {error}"))?;
    if !status.success() || !staged.is_file() {
        let _ = std::fs::remove_file(&staged);
        return Err("This HEIC photo could not be decoded on this Mac.".to_string());
    }
    std::fs::rename(&staged, &target)
        .map_err(|error| format!("Could not cache the photo preview: {error}"))?;
    Ok(target)
}

fn extension_of(path: &Path) -> String {
    path.extension()
        .map(|value| value.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn content_type(extension: &str) -> &'static str {
    match extension {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "avif" => "image/avif",
        "tif" | "tiff" => "image/tiff",
        _ => "application/octet-stream",
    }
}

fn percent_decode(value: &str) -> Option<String> {
    let source = value.as_bytes();
    let mut out = Vec::with_capacity(source.len());
    let mut index = 0;
    while index < source.len() {
        if source[index] == b'%' {
            let hex = source.get(index + 1..index + 3)?;
            out.push(u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?);
            index += 3;
        } else {
            out.push(source[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn error(status: StatusCode, message: &str) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(message.as_bytes().to_vec())
        .expect("a text response is always valid")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_with_spaces_and_slashes_round_trip() {
        assert_eq!(
            percent_decode("%2FUsers%2Fteach%20er%2FIMG%201.HEIC").as_deref(),
            Some("/Users/teach er/IMG 1.HEIC")
        );
        assert_eq!(percent_decode("plain").as_deref(), Some("plain"));
        assert_eq!(percent_decode("bad%2"), None);
        assert_eq!(percent_decode("%zz"), None);
    }

    #[test]
    fn photos_get_their_own_content_type() {
        assert_eq!(extension_of(Path::new("/tmp/A.PNG")), "png");
        assert_eq!(content_type("png"), "image/png");
        assert_eq!(content_type("jpg"), "image/jpeg");
    }
}
