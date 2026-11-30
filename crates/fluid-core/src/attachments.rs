//! Files outside the project attached to a chat message by reference (ADR-0049). The reference keeps
//! the absolute path and metadata; the file is never copied. This module is pure: it decides media
//! types and support from a name. Filesystem checks live in `fluid-index`.

use serde::{Deserialize, Serialize};

/// Most attachments one message may carry; a longer list is refused before any file is read.
pub const MAX_ATTACHMENTS: usize = 10;

/// One external file a message refers to. `status` is filled by the server before the run starts.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentRef {
    pub id: String,
    pub name: String,
    pub absolute_path: String,
    pub media_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<AttachmentStatus>,
}

/// What the server found for one reference. Only `Ready` files reach the agent's content.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentStatus {
    /// The file exists and its type is one the agent reads (image or PDF).
    Ready,
    /// The file exists but its type is not read by the agent (video, audio, other).
    Unsupported,
    /// No file at the recorded path any more: it was moved or deleted after it was attached.
    Missing,
    /// The file exists but cannot be read, or a PDF is not a valid PDF.
    Unreadable,
}

/// Media type from a file name's extension, case-insensitive. Unknown extensions map to
/// `application/octet-stream`, which is never supported.
pub fn media_type_for_name(name: &str) -> &'static str {
    let extension = name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "pdf" => "application/pdf",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        _ => "application/octet-stream",
    }
}

/// Whether the agent reads this media type. Images are read by vision and PDFs by text extraction.
pub fn is_supported_media_type(media_type: &str) -> bool {
    matches!(
        media_type,
        "image/png" | "image/jpeg" | "image/webp" | "image/gif" | "application/pdf"
    )
}

/// ISO-8601 UTC timestamp (`2026-11-20T09:12:00Z`) for a count of seconds since the Unix epoch. Pure
/// arithmetic, so the core can stamp an attachment's metadata without a date library.
pub fn utc_timestamp(unix_seconds: i64) -> String {
    const SECONDS_PER_DAY: i64 = 86_400;
    let days = unix_seconds.div_euclid(SECONDS_PER_DAY);
    let within_day = unix_seconds.rem_euclid(SECONDS_PER_DAY);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        within_day / 3_600,
        (within_day % 3_600) / 60,
        within_day % 60
    )
}

/// Howard Hinnant's civil-from-days algorithm; `days` is the count since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    (year + i64::from(month <= 2), month, day)
}

/// The attachment must name a file by its absolute path; relative paths would depend on the cwd.
pub fn is_absolute_attachment_path(path: &str) -> bool {
    std::path::Path::new(path).is_absolute()
}

/// One instruction line for the agent's prompt, built from the status the server gave the reference.
pub fn prompt_line(attachment: &AttachmentRef) -> String {
    let location = format!(
        "{} ({}) at {}",
        attachment.name, attachment.media_type, attachment.absolute_path
    );
    match attachment.status {
        Some(AttachmentStatus::Ready) => {
            format!("- {location}: read it with your own tools and use its content in your answer.")
        }
        Some(AttachmentStatus::Unsupported) => {
            format!("- {location}: this file type is not supported; say so in your reply.")
        }
        Some(AttachmentStatus::Missing) => {
            format!("- {location}: the file is missing; say so in your reply.")
        }
        Some(AttachmentStatus::Unreadable) => {
            format!("- {location}: the file cannot be read; say so in your reply.")
        }
        None => format!("- {location}: status unknown; say so in your reply."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_type_comes_from_the_extension_case_insensitively() {
        assert_eq!(media_type_for_name("spec.PDF"), "application/pdf");
        assert_eq!(media_type_for_name("shot.jpeg"), "image/jpeg");
        assert_eq!(media_type_for_name("demo.MOV"), "video/quicktime");
        assert_eq!(media_type_for_name("notes"), "application/octet-stream");
        assert_eq!(
            media_type_for_name("archive.zip"),
            "application/octet-stream"
        );
    }

    #[test]
    fn only_images_and_pdfs_are_supported() {
        assert!(is_supported_media_type("image/png"));
        assert!(is_supported_media_type("application/pdf"));
        assert!(!is_supported_media_type("video/mp4"));
        assert!(!is_supported_media_type("application/octet-stream"));
    }

    #[test]
    fn utc_timestamp_formats_epoch_seconds() {
        assert_eq!(utc_timestamp(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc_timestamp(1_763_629_920), "2025-11-20T09:12:00Z");
    }

    #[test]
    fn relative_paths_are_not_attachments() {
        assert!(is_absolute_attachment_path("/Users/me/spec.pdf"));
        assert!(!is_absolute_attachment_path("docs/spec.pdf"));
    }

    #[test]
    fn prompt_line_names_the_status_in_the_reply_instruction() {
        let mut attachment = AttachmentRef {
            id: "a1".into(),
            name: "clip.mp4".into(),
            absolute_path: "/tmp/clip.mp4".into(),
            media_type: "video/mp4".into(),
            size_bytes: Some(10),
            modified_at: None,
            status: Some(AttachmentStatus::Unsupported),
        };
        assert!(prompt_line(&attachment).contains("not supported; say so in your reply"));
        attachment.status = Some(AttachmentStatus::Missing);
        assert!(prompt_line(&attachment).contains("missing; say so in your reply"));
        attachment.status = Some(AttachmentStatus::Ready);
        assert!(prompt_line(&attachment).contains("use its content in your answer"));
    }

    const FIXTURE: &str = include_str!("../../../fixtures/contracts/attachments.json");

    #[test]
    fn the_shared_fixture_round_trips_through_the_agent_request() {
        let fixture: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
        let request: crate::AgentRequest =
            serde_json::from_value(fixture["request"].clone()).unwrap();
        assert_eq!(request.attachments.len(), 3);
        assert_eq!(
            request.attachments[0].absolute_path,
            "/Users/me/Documents/spec.pdf"
        );
        assert_eq!(request.attachments[0].status, None);
        let back = serde_json::to_value(&request).unwrap();
        assert_eq!(back, fixture["request"]);
    }
}
