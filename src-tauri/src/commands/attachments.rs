//! Attachment files of servers that need custom headers, which neither an `<img>` nor the
//! browser can send.

use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD, Engine};
use tauri::{AppHandle, Manager, State};
use tokio::fs::{self, File, OpenOptions};
use tokio::io::AsyncWriteExt;

use crate::db::Database;
use crate::error::AppError;
use crate::models::ServerConfig;
use crate::services::image_cache;
use crate::services::ntfy_client::client_builder;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Longest wait between two chunks; a big file may take as long as it needs.
const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// Loads an image attachment as a `data:` URL, for when the webview couldn't load it itself.
/// Only files on a configured server: a message can't make us fetch anything else.
#[tauri::command]
pub async fn load_attachment_image(
    db: State<'_, Database>,
    url: String,
) -> Result<String, AppError> {
    if db.get_file_server(&url)?.is_none() {
        return Err(AppError::NotFound(
            "Not a file on a known server".to_string(),
        ));
    }
    let failed = || AppError::Connection("Couldn't load the image".to_string());
    let image = image_cache::download_and_cache_image(&db, &url)
        .await
        .ok_or_else(failed)?;
    let bytes = fs::read(&image.path).await.map_err(|_| failed())?;
    // The webview looks at the content, so any raster type displays
    Ok(format!("data:image/png;base64,{}", STANDARD.encode(bytes)))
}

/// Saves an attachment to the Downloads folder and returns its path. `None` when its server
/// has no custom headers: then the browser can download it.
#[tauri::command]
pub async fn download_attachment(
    app_handle: AppHandle,
    db: State<'_, Database>,
    url: String,
    name: String,
) -> Result<Option<String>, AppError> {
    let Some(server) = db.get_file_server(&url)?.filter(|s| !s.headers.is_empty()) else {
        return Ok(None);
    };
    let dir = app_handle
        .path()
        .download_dir()
        .map_err(|e| save_error(&e))?;
    let path = save_file(&server, &url, &dir, &name).await?;
    Ok(Some(path.display().to_string()))
}

fn save_error(e: &dyn std::fmt::Display) -> AppError {
    AppError::Connection(format!("Couldn't save the file: {e}"))
}

async fn save_file(
    server: &ServerConfig,
    url: &str,
    dir: &Path,
    name: &str,
) -> Result<PathBuf, AppError> {
    let mut response = client_builder(server.header_map())
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT)
        .build()
        .map_err(|e| save_error(&e))?
        .get(url)
        .send()
        .await
        .map_err(|e| save_error(&e))?;
    if !response.status().is_success() {
        return Err(save_error(&format!(
            "server returned {}",
            response.status()
        )));
    }

    let (mut file, path) = create_unique(dir, &safe_file_name(name))
        .await
        .map_err(|e| save_error(&e))?;
    let written: Result<(), AppError> = async {
        while let Some(chunk) = response.chunk().await.map_err(|e| save_error(&e))? {
            file.write_all(&chunk).await.map_err(|e| save_error(&e))?;
        }
        file.flush().await.map_err(|e| save_error(&e))
    }
    .await;
    drop(file);
    if let Err(e) = written {
        let _ = fs::remove_file(&path).await;
        return Err(e);
    }

    // Mark it as downloaded from the internet, as a browser would, so Windows warns
    // before running it
    #[cfg(windows)]
    {
        let mut stream = path.clone().into_os_string();
        stream.push(":Zone.Identifier");
        if let Err(e) = fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n").await {
            log::warn!("Couldn't mark the download as coming from the internet: {e}");
        }
    }
    Ok(path)
}

/// The publisher picks the name, so it must not leave the folder or hide what the file is.
fn safe_file_name(name: &str) -> String {
    const DEVICES: [&str; 6] = ["CON", "PRN", "AUX", "NUL", "COM", "LPT"];

    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            // Text direction overrides can make `gpj.exe` read as `exe.jpg`
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    // From the end, so a long name keeps its extension
    let skip = cleaned.chars().count().saturating_sub(120);
    let cleaned: String = cleaned.chars().skip(skip).collect();
    let cleaned = cleaned.trim_matches(['.', ' ']);

    let stem = cleaned.split('.').next().unwrap_or_default().trim_end();
    let is_device = DEVICES.contains(
        &stem
            .trim_end_matches(|c: char| c.is_ascii_digit())
            .to_uppercase()
            .as_str(),
    );
    if cleaned.is_empty() {
        "attachment".to_string()
    } else if is_device {
        format!("_{cleaned}")
    } else {
        cleaned.to_string()
    }
}

/// Creates the file, numbering it when the name is taken. Never overwrites.
async fn create_unique(dir: &Path, name: &str) -> std::io::Result<(File, PathBuf)> {
    let (stem, extension) = name
        .rsplit_once('.')
        .map_or((name, String::new()), |(s, e)| (s, format!(".{e}")));
    let mut n = 0;
    loop {
        let path = dir.join(if n == 0 {
            name.to_string()
        } else {
            format!("{stem} ({n}){extension}")
        });
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .await
        {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
            result => return result.map(|file| (file, path)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_stay_in_the_folder() {
        for (name, safe) in [
            ("report.pdf", "report.pdf"),
            ("../../x.bat", "_.._x.bat"),
            ("C:\\a\\b.txt", "C__a_b.txt"),
            ("a.txt:stream", "a.txt_stream"),
            ("nul.txt", "_nul.txt"),
            ("COM1", "_COM1"),
            ("photo\u{202e}gpj.exe", "photo_gpj.exe"),
            ("..", "attachment"),
            ("", "attachment"),
        ] {
            assert_eq!(safe_file_name(name), safe, "{name:?}");
        }
        assert!(safe_file_name(&format!("{}.pdf", "x".repeat(500))).ends_with("x.pdf"));
    }

    #[tokio::test]
    async fn saving_twice_keeps_both_files() {
        let dir = std::env::temp_dir().join(format!("ntfier-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&dir).await.unwrap();
        let (_, first) = create_unique(&dir, "a.txt").await.unwrap();
        let (_, second) = create_unique(&dir, "a.txt").await.unwrap();
        assert_eq!(first, dir.join("a.txt"));
        assert_eq!(second, dir.join("a (1).txt"));
        fs::remove_dir_all(&dir).await.unwrap();
    }
}
