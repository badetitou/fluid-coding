//! Filesystem checks for attachments by reference (ADR-0049). The file is read only to decide its
//! status: nothing is copied, cached or written.

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::time::UNIX_EPOCH;

use fluid_core::{
    AttachmentRef, AttachmentStatus, is_supported_media_type, media_type_for_name, utc_timestamp,
};

/// Bytes read to confirm a PDF header. A PDF starts with `%PDF-` within its first bytes.
const PDF_MAGIC: &[u8] = b"%PDF-";

/// Decides the status of one reference from the file at its recorded path. A missing file is
/// `Missing`; a file that cannot be opened, is not a regular file, or is not the PDF its extension
/// names is `Unreadable`; an existing file of an unsupported type is `Unsupported`.
pub fn inspect(attachment: &AttachmentRef) -> AttachmentStatus {
    let path = Path::new(&attachment.absolute_path);
    match fs::metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return AttachmentStatus::Missing;
        }
        Err(_) => return AttachmentStatus::Unreadable,
        Ok(metadata) if !metadata.is_file() => return AttachmentStatus::Unreadable,
        Ok(_) => {}
    }
    if !is_supported_media_type(&attachment.media_type) {
        return AttachmentStatus::Unsupported;
    }
    if attachment.media_type == "application/pdf" && !has_pdf_header(path) {
        return AttachmentStatus::Unreadable;
    }
    match File::open(path) {
        Ok(_) => AttachmentStatus::Ready,
        Err(_) => AttachmentStatus::Unreadable,
    }
}

/// Builds the reference for a file the user picked: its name, media type, size and modification time
/// are read now, and its status is decided. The path is the reference's id; nothing is copied.
pub fn describe(absolute_path: &str) -> AttachmentRef {
    let path = Path::new(absolute_path);
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| absolute_path.to_string());
    let metadata = fs::metadata(path)
        .ok()
        .filter(|metadata| metadata.is_file());
    let size_bytes = metadata.as_ref().map(|metadata| metadata.len());
    let modified_at = metadata
        .as_ref()
        .and_then(|metadata| metadata.modified().ok())
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map(|elapsed| utc_timestamp(elapsed.as_secs() as i64));
    let mut attachment = AttachmentRef {
        id: absolute_path.to_string(),
        media_type: media_type_for_name(&name).to_string(),
        name,
        absolute_path: absolute_path.to_string(),
        size_bytes,
        modified_at,
        status: None,
    };
    attachment.status = Some(inspect(&attachment));
    attachment
}

/// Sets `status` on every reference in place, so the run and its prompt see the same decision.
pub fn check_all(attachments: &mut [AttachmentRef]) {
    for attachment in attachments.iter_mut() {
        attachment.status = Some(inspect(attachment));
    }
}

fn has_pdf_header(path: &Path) -> bool {
    let mut header = [0u8; 5];
    match File::open(path).and_then(|mut file| file.read_exact(&mut header).map(|()| header)) {
        Ok(bytes) => bytes == *PDF_MAGIC,
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluid_core::media_type_for_name;
    use std::path::PathBuf;

    /// A fresh directory per test, removed on drop.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default();
            let dir = std::env::temp_dir().join(format!("fluid-attach-{tag}-{nanos}"));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn reference(path: &Path) -> AttachmentRef {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        AttachmentRef {
            id: name.clone(),
            media_type: media_type_for_name(&name).into(),
            name,
            absolute_path: path.to_string_lossy().into_owned(),
            size_bytes: None,
            modified_at: None,
            status: None,
        }
    }

    #[test]
    fn a_missing_file_is_reported_not_silently_dropped() {
        let dir = TempDir::new("missing");
        let attachment = reference(&dir.path().join("moved.png"));
        assert_eq!(inspect(&attachment), AttachmentStatus::Missing);
    }

    #[test]
    fn an_image_and_a_valid_pdf_are_ready() {
        let dir = TempDir::new("ready");
        let png = dir.path().join("shot.png");
        fs::write(&png, b"\x89PNG\r\n\x1a\n").unwrap();
        let pdf = dir.path().join("spec.pdf");
        fs::write(&pdf, b"%PDF-1.7\n%%EOF").unwrap();
        assert_eq!(inspect(&reference(&png)), AttachmentStatus::Ready);
        assert_eq!(inspect(&reference(&pdf)), AttachmentStatus::Ready);
    }

    #[test]
    fn a_pdf_without_a_pdf_header_is_unreadable() {
        let dir = TempDir::new("pdf");
        let broken = dir.path().join("broken.pdf");
        fs::write(&broken, b"not a pdf").unwrap();
        assert_eq!(inspect(&reference(&broken)), AttachmentStatus::Unreadable);
    }

    #[test]
    fn a_video_that_exists_is_unsupported_and_a_directory_is_unreadable() {
        let dir = TempDir::new("unsupported");
        let video = dir.path().join("demo.mp4");
        fs::write(&video, b"video").unwrap();
        assert_eq!(inspect(&reference(&video)), AttachmentStatus::Unsupported);
        assert_eq!(
            inspect(&reference(dir.path())),
            AttachmentStatus::Unreadable
        );
    }

    #[test]
    fn describe_reads_metadata_and_decides_the_status() {
        let dir = TempDir::new("describe");
        let pdf = dir.path().join("spec.pdf");
        fs::write(&pdf, b"%PDF-1.7\n%%EOF").unwrap();
        let described = describe(&pdf.to_string_lossy());
        assert_eq!(described.name, "spec.pdf");
        assert_eq!(described.media_type, "application/pdf");
        assert_eq!(described.size_bytes, Some(14));
        assert!(described.modified_at.is_some());
        assert_eq!(described.status, Some(AttachmentStatus::Ready));
        let gone = describe(&dir.path().join("gone.pdf").to_string_lossy());
        assert_eq!(gone.size_bytes, None);
        assert_eq!(gone.status, Some(AttachmentStatus::Missing));
    }

    #[test]
    fn check_all_sets_every_status_in_place() {
        let dir = TempDir::new("all");
        let mut refs = vec![reference(&dir.path().join("gone.pdf"))];
        check_all(&mut refs);
        assert_eq!(refs[0].status, Some(AttachmentStatus::Missing));
    }
}
