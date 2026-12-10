pub use crate::media_server_url::NormalizedServerUrl;

use crate::error::AppResult;

/// Normalize a user-entered Jellyfin address.
pub fn normalize_server_url(value: &str, allow_private: bool) -> AppResult<NormalizedServerUrl> {
    crate::media_server_url::normalize_media_server_url(
        value,
        allow_private,
        "Jellyfin",
        "http://192.168.50.20:8096",
    )
}
