use crate::domain::{DomainResult, Error};
use std::path::{Component, Path, PathBuf};
use tokio::fs;
use uuid::Uuid;

const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024; // 5 MB

/// Safe local file storage provider replacing C# `FileProvider` with all upload/delete bugs fixed:
/// - Accepts standard `.jpg` uploads with `Content-Type: image/jpeg`
/// - Rejects path traversal and dangerous Unicode characters
/// - Properly resolves `"pertanyaan_img/<file>"` and `"jawaban_img/<file>"` on deletion without
///   doubling the subdirectory name
#[derive(Debug, Clone)]
pub struct FileProvider {
    uploads_root: PathBuf,
}

impl FileProvider {
    pub fn new(uploads_root: PathBuf) -> Self {
        Self { uploads_root }
    }

    pub fn uploads_root(&self) -> &Path {
        &self.uploads_root
    }

    pub fn safe_extension(file_name: &str) -> String {
        let raw_ext = Path::new(file_name)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .trim_start_matches('.')
            .to_ascii_lowercase();

        let filtered: String = raw_ext
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();

        if filtered.is_empty() {
            "unknown".to_string()
        } else {
            filtered
        }
    }

    pub fn is_allowed_image_extension(ext: &str) -> bool {
        matches!(ext.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg")
    }

    pub fn is_safe_image_mime_type(mime: &str) -> bool {
        matches!(
            mime.trim().to_ascii_lowercase().as_str(),
            "image/jpg" | "image/jpeg" | "image/png"
        )
    }

    /// Fixed C# bug: `image/jpeg` legitimately corresponds to both `.jpg` and `.jpeg`.
    pub fn is_valid_mime_extension_pair(mime: &str, ext: &str) -> bool {
        let m = mime.trim().to_ascii_lowercase();
        let e = ext.trim().to_ascii_lowercase();
        match m.as_str() {
            "image/jpeg" | "image/jpg" => matches!(e.as_str(), "jpg" | "jpeg"),
            "image/png" => e == "png",
            _ => false,
        }
    }

    fn generate_safe_filename(original_name: &str, safe_ext: &str) -> String {
        let stem = Path::new(original_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("file");

        let clean_stem: String = stem
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
            .take(50)
            .collect();

        let final_stem = if clean_stem.is_empty() {
            "upload".to_string()
        } else {
            clean_stem
        };

        format!("{}_{}.{}", Uuid::new_v4(), final_stem, safe_ext)
    }

    /// Validates image size (<= 5 MB), extension (`png`, `jpg`, `jpeg`), MIME type, and saves
    /// to `{uploads_root}/{subdir}/{generated_name}`. Returns DB-relative path `"{subdir}/{file}"`.
    pub async fn save_image(
        &self,
        subdir: &str,
        original_filename: &str,
        content_type: Option<&str>,
        bytes: &[u8],
    ) -> DomainResult<String> {
        if bytes.is_empty() {
            return Err(Error::problem("Request.Invalid", "File is empty"));
        }
        if bytes.len() > MAX_IMAGE_BYTES {
            return Err(Error::problem("Request.Invalid", "File size is too large"));
        }

        let ext = Self::safe_extension(original_filename);
        if !Self::is_allowed_image_extension(&ext) {
            return Err(Error::problem("Request.Invalid", "Invalid file type"));
        }

        let mime = content_type.unwrap_or("");
        if !Self::is_safe_image_mime_type(mime) {
            return Err(Error::problem("Request.Invalid", "Invalid mime type"));
        }

        if !Self::is_valid_mime_extension_pair(mime, &ext) {
            return Err(Error::problem(
                "Request.Invalid",
                "Invalid allowed extension in mime type",
            ));
        }

        let target_dir = self.uploads_root.join(subdir);
        fs::create_dir_all(&target_dir).await.map_err(|err| {
            tracing::error!(error = %err, dir = ?target_dir, "Failed to create upload directory");
            Error::failure(
                "FileManager.CreateDir",
                "Failed to prepare upload directory",
            )
        })?;

        let safe_name = Self::generate_safe_filename(original_filename, &ext);
        let full_path = target_dir.join(&safe_name);

        fs::write(&full_path, bytes).await.map_err(|err| {
            tracing::error!(error = %err, path = ?full_path, "Failed to write uploaded file");
            Error::failure("FileManager.Write", "Failed to save uploaded file")
        })?;

        Ok(format!("{subdir}/{safe_name}"))
    }

    /// Safely resolves a DB-stored relative path (e.g. `"pertanyaan_img/abc.png"`,
    /// `"jawaban_img/abc.png"`, or legacy `"uploads/abc.png"`) under `uploads_root` and deletes it.
    pub async fn delete_relative_file(&self, relative_path: &str) {
        let trimmed = relative_path.trim().trim_start_matches('/');
        if trimmed.is_empty() {
            return;
        }
        let normalized = trimmed.strip_prefix("uploads/").unwrap_or(trimmed);

        // Guard against directory traversal (`..` or root prefixes).
        let rel = Path::new(normalized);
        if rel.components().any(|c| !matches!(c, Component::Normal(_))) {
            tracing::warn!(path = relative_path, "Blocked unsafe file deletion path");
            return;
        }

        let full_path = self.uploads_root.join(rel);
        if fs::try_exists(&full_path).await.unwrap_or(false)
            && let Err(err) = fs::remove_file(&full_path).await
        {
            tracing::warn!(path = ?full_path, error = %err, "Failed to delete file from disk");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jpg_with_image_jpeg_mime_is_accepted() {
        assert!(FileProvider::is_valid_mime_extension_pair(
            "image/jpeg",
            "jpg"
        ));
        assert!(FileProvider::is_valid_mime_extension_pair(
            "image/jpeg",
            "jpeg"
        ));
        assert!(FileProvider::is_valid_mime_extension_pair(
            "image/png",
            "png"
        ));
        assert!(!FileProvider::is_valid_mime_extension_pair(
            "image/png",
            "jpg"
        ));
    }

    #[tokio::test]
    async fn save_and_delete_image_roundtrip() {
        let temp_dir = std::env::temp_dir().join(format!("unpak_cbt_fp_{}", Uuid::new_v4()));
        let fp = FileProvider::new(temp_dir.clone());
        let saved = fp
            .save_image(
                "pertanyaan_img",
                "soal (1).jpg",
                Some("image/jpeg"),
                b"fakejpg",
            )
            .await;
        assert!(saved.is_ok());
        if let Ok(rel) = saved {
            assert!(rel.starts_with("pertanyaan_img/"));
            assert!(temp_dir.join(&rel).exists());
            fp.delete_relative_file(&rel).await;
            assert!(!temp_dir.join(&rel).exists());
        }
        let _ = fs::remove_dir_all(&temp_dir).await;
    }
}
