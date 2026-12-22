//! Why a download failed.

use cef::DownloadInterruptReason as Reason;
use meow_core::{DownloadFailure as Cause, DownloadStatus};

/// Chromium's name for each reason and whether it can continue the download afterwards.
const REASONS: [(Reason, Cause, &str, bool); 27] = [
    (Reason::FILE_FAILED, Cause::Disk, "FILE_FAILED", true),
    (
        Reason::FILE_ACCESS_DENIED,
        Cause::Disk,
        "FILE_ACCESS_DENIED",
        true,
    ),
    (
        Reason::FILE_NO_SPACE,
        Cause::DiskFull,
        "FILE_NO_SPACE",
        true,
    ),
    (
        Reason::FILE_NAME_TOO_LONG,
        Cause::Disk,
        "FILE_NAME_TOO_LONG",
        true,
    ),
    (Reason::FILE_TOO_LARGE, Cause::Disk, "FILE_TOO_LARGE", true),
    (
        Reason::FILE_VIRUS_INFECTED,
        Cause::Blocked,
        "FILE_VIRUS_INFECTED",
        false,
    ),
    (
        Reason::FILE_TRANSIENT_ERROR,
        Cause::Disk,
        "FILE_TRANSIENT_ERROR",
        true,
    ),
    (Reason::FILE_BLOCKED, Cause::Blocked, "FILE_BLOCKED", false),
    (
        Reason::FILE_SECURITY_CHECK_FAILED,
        Cause::Blocked,
        "FILE_SECURITY_CHECK_FAILED",
        false,
    ),
    (Reason::FILE_TOO_SHORT, Cause::Disk, "FILE_TOO_SHORT", true),
    (
        Reason::FILE_HASH_MISMATCH,
        Cause::Disk,
        "FILE_HASH_MISMATCH",
        true,
    ),
    (
        Reason::FILE_SAME_AS_SOURCE,
        Cause::Disk,
        "FILE_SAME_AS_SOURCE",
        false,
    ),
    (
        Reason::NETWORK_FAILED,
        Cause::Network,
        "NETWORK_FAILED",
        true,
    ),
    (
        Reason::NETWORK_TIMEOUT,
        Cause::Network,
        "NETWORK_TIMEOUT",
        true,
    ),
    (
        Reason::NETWORK_DISCONNECTED,
        Cause::Network,
        "NETWORK_DISCONNECTED",
        true,
    ),
    (
        Reason::NETWORK_SERVER_DOWN,
        Cause::Network,
        "NETWORK_SERVER_DOWN",
        true,
    ),
    (
        Reason::NETWORK_INVALID_REQUEST,
        Cause::Website,
        "NETWORK_INVALID_REQUEST",
        false,
    ),
    (Reason::SERVER_FAILED, Cause::Website, "SERVER_FAILED", true),
    (
        Reason::SERVER_NO_RANGE,
        Cause::Website,
        "SERVER_NO_RANGE",
        true,
    ),
    (
        Reason::SERVER_BAD_CONTENT,
        Cause::Website,
        "SERVER_BAD_CONTENT",
        false,
    ),
    (
        Reason::SERVER_UNAUTHORIZED,
        Cause::Website,
        "SERVER_UNAUTHORIZED",
        false,
    ),
    (
        Reason::SERVER_CERT_PROBLEM,
        Cause::Website,
        "SERVER_CERT_PROBLEM",
        false,
    ),
    (
        Reason::SERVER_FORBIDDEN,
        Cause::Website,
        "SERVER_FORBIDDEN",
        false,
    ),
    (
        Reason::SERVER_UNREACHABLE,
        Cause::Website,
        "SERVER_UNREACHABLE",
        true,
    ),
    (
        Reason::SERVER_CONTENT_LENGTH_MISMATCH,
        Cause::Network,
        "SERVER_CONTENT_LENGTH_MISMATCH",
        true,
    ),
    (
        Reason::SERVER_CROSS_ORIGIN_REDIRECT,
        Cause::Website,
        "SERVER_CROSS_ORIGIN_REDIRECT",
        false,
    ),
    (Reason::CRASH, Cause::Unknown, "CRASH", true),
];

pub(super) fn describe(reason: Reason) -> DownloadStatus {
    let mut reasons = REASONS.iter();
    let known = reasons.find(|(known, ..)| *known == reason);
    let (cause, error, is_resumable) = known.map_or(
        (Cause::Unknown, "NONE", false),
        |(_, cause, error, is_resumable)| (*cause, *error, *is_resumable),
    );
    DownloadStatus::Failed {
        cause,
        error,
        is_resumable,
    }
}

/// What becomes of a download whose browser is gone.
pub(super) fn without_browser(status: DownloadStatus) -> DownloadStatus {
    let (cause, error) = match status {
        DownloadStatus::Failed { cause, error, .. } => (cause, error),
        _ => (Cause::Unknown, "USER_CANCELED"),
    };
    DownloadStatus::Failed {
        cause,
        error,
        is_resumable: false,
    }
}
