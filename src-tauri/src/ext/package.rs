// Zip/manifest primitives used by inspect and install. An archive is read in
// memory, validated against fixed caps and never extracted to disk.

use std::collections::HashSet;
use std::io::{Cursor, Read};

use sha2::{Digest, Sha256};

use crate::error::{AppError, AppResult};
use crate::ext::manifest::Manifest;

pub const MAX_ARCHIVE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_CODE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_MANIFEST_BYTES: usize = 64 * 1024;
pub const MAX_UNCOMPRESSED_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_ENTRIES: usize = 64;
const MAX_FILE_NAME_BYTES: usize = 128;

#[derive(Debug, Clone)]
pub struct ExtPackage {
    pub manifest: Manifest,
    pub code: String,
    pub icon_present: bool,
}

impl ExtPackage {
    pub fn code_sha256(&self) -> String {
        hex::encode(Sha256::digest(self.code.as_bytes()))
    }
}

/// Read a `.mqx` zip in memory. The archive is never extracted to disk and no
/// file name is used as a path.
pub fn parse_package(bytes: &[u8]) -> AppResult<ExtPackage> {
    if bytes.is_empty() {
        return Err(invalid("the package is empty"));
    }
    if bytes.len() > MAX_ARCHIVE_BYTES {
        return Err(invalid("the package is larger than 4 MB"));
    }
    reject_encrypted_entries(bytes)?;
    let reader = Cursor::new(bytes);
    let mut archive =
        zip::ZipArchive::new(reader).map_err(|_| invalid("the package is not a valid zip"))?;
    if archive.is_empty() {
        return Err(invalid("the package has no entries"));
    }
    if archive.len() > MAX_ENTRIES {
        return Err(invalid("the package has more than 64 entries"));
    }

    let mut names = HashSet::new();
    let mut manifest_raw: Option<String> = None;
    let mut code: Option<String> = None;
    let mut total_uncompressed = 0usize;

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|_| invalid("the package has an unreadable entry"))?;
        if entry.encrypted() {
            return Err(invalid("encrypted entries are not allowed"));
        }
        if entry.is_symlink() {
            return Err(invalid("symlinks are not allowed"));
        }
        if entry.is_dir() {
            return Err(invalid("directories are not allowed in .mqx v1"));
        }
        let name = entry
            .name()
            .map_err(|_| invalid("the package has an entry with an invalid name"))?
            .into_owned();
        validate_file_name(&name)?;
        let normalized = name.to_ascii_lowercase();
        if !names.insert(normalized) {
            return Err(invalid("the package has duplicate entries"));
        }

        let limit = MAX_UNCOMPRESSED_BYTES
            .saturating_sub(total_uncompressed)
            .saturating_add(1);
        let mut raw = Vec::new();
        entry
            .by_ref()
            .take(limit as u64)
            .read_to_end(&mut raw)
            .map_err(|_| invalid("an entry could not be read"))?;
        if raw.len() > MAX_UNCOMPRESSED_BYTES.saturating_sub(total_uncompressed) {
            return Err(invalid("the unpacked package is larger than 8 MB"));
        }
        total_uncompressed += raw.len();

        match name.as_str() {
            "manifest.json" => {
                if raw.len() > MAX_MANIFEST_BYTES {
                    return Err(invalid("manifest.json is larger than 64 KB"));
                }
                manifest_raw = Some(
                    String::from_utf8(raw)
                        .map_err(|_| invalid("manifest.json is not valid UTF-8"))?,
                );
            }
            "index.js" => {
                if raw.len() > MAX_CODE_BYTES {
                    return Err(invalid("index.js is larger than 2 MB"));
                }
                code = Some(
                    String::from_utf8(raw).map_err(|_| invalid("index.js is not valid UTF-8"))?,
                );
            }
            _ => {}
        }
    }

    let manifest_raw = manifest_raw.ok_or_else(|| invalid("manifest.json is missing"))?;
    let code = code.ok_or_else(|| invalid("index.js is missing"))?;
    let manifest: Manifest = serde_json::from_str(&manifest_raw)
        .map_err(|_| invalid("manifest.json is not a valid .mqx v1 manifest"))?;
    manifest.validate()?;
    if manifest.entry != "index.js" {
        return Err(invalid("the manifest entry is not in the package"));
    }
    if code.len() > MAX_CODE_BYTES {
        return Err(invalid("index.js is larger than 2 MB"));
    }
    let icon_present = manifest
        .metadata
        .icon
        .as_ref()
        .map(|icon| names.contains(&icon.to_ascii_lowercase()))
        .unwrap_or(false);
    Ok(ExtPackage {
        manifest,
        code,
        icon_present,
    })
}

/// Check the general-purpose flags in every central directory record before
/// the zip reader opens them. A zip library may refuse an encrypted entry
/// before it exposes `encrypted()`, which would turn a clear rejection into a
/// generic read error.
fn reject_encrypted_entries(bytes: &[u8]) -> AppResult<()> {
    let mut index = 0;
    while index + 10 <= bytes.len() {
        if bytes[index..index + 4] == [0x50, 0x4b, 0x01, 0x02] {
            let flags = u16::from_le_bytes([bytes[index + 8], bytes[index + 9]]);
            if flags & 0x0001 != 0 {
                return Err(invalid("encrypted entries are not allowed"));
            }
        }
        index += 1;
    }
    Ok(())
}

fn validate_file_name(name: &str) -> AppResult<()> {
    if name.is_empty() || name.len() > MAX_FILE_NAME_BYTES {
        return Err(invalid("an entry name is empty or too long"));
    }
    if name == "." || name == ".." {
        return Err(invalid("the package contains a path traversal entry"));
    }
    if name.contains("..") {
        return Err(invalid("the package contains a path traversal entry"));
    }
    if name.starts_with('/') || name.starts_with('\\') || name.contains(':') {
        return Err(invalid("absolute entry paths are not allowed"));
    }
    if name.contains(['/', '\\', '\0']) {
        return Err(invalid("nested paths are not allowed in .mqx v1"));
    }
    if name.chars().any(|c| c.is_control()) {
        return Err(invalid("an entry name contains a control character"));
    }
    Ok(())
}

fn invalid(message: impl Into<String>) -> AppError {
    AppError::extension_invalid(format!("Package rejected: {}", message.into()))
}

#[cfg(test)]
pub(crate) mod fixtures {
    use std::io::{Cursor, Write};

    pub fn zip_with(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut writer = zip::ZipWriter::new(Cursor::new(&mut bytes));
            let options = zip::write::SimpleFileOptions::default();
            for (name, body) in entries {
                writer.start_file(*name, options).expect("start file");
                writer.write_all(body).expect("write entry");
            }
            writer.finish().expect("finish zip");
        }
        bytes
    }

    pub fn manifest_json(manifest: &super::Manifest) -> String {
        serde_json::to_string(manifest).expect("manifest")
    }

    pub fn package_zip(manifest: &super::Manifest, code: &str, extra: &[(&str, &[u8])]) -> Vec<u8> {
        let manifest = manifest_json(manifest);
        let mut entries: Vec<(&str, &[u8])> = vec![
            ("manifest.json", manifest.as_bytes()),
            ("index.js", code.as_bytes()),
        ];
        entries.extend_from_slice(extra);
        zip_with(&entries)
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::{package_zip, zip_with};
    use super::*;

    fn sample_manifest() -> String {
        serde_json::to_string(&crate::ext::manifest::valid_manifest()).expect("manifest")
    }

    fn sample_zip() -> Vec<u8> {
        zip_with(&[
            ("manifest.json", sample_manifest().as_bytes()),
            ("index.js", b"globalThis.marquee = {};"),
            ("README.md", b"sample"),
        ])
    }

    #[test]
    fn parses_a_valid_mqx_package() {
        let package = parse_package(&sample_zip()).expect("valid package");
        assert_eq!(package.manifest.id, "app.marquee.test");
        assert!(package.code.contains("globalThis.marquee"));
        assert_eq!(package.code_sha256().len(), 64);
        assert!(!package.icon_present);
    }

    #[test]
    fn icon_presence_is_reported_from_the_archive() {
        let manifest = crate::ext::manifest::valid_manifest();
        let with_icon = package_zip(
            &manifest,
            "globalThis.marquee = {};",
            &[("icon.png", b"png")],
        );
        assert!(parse_package(&with_icon).expect("icon").icon_present);
        let without_icon = package_zip(&manifest, "globalThis.marquee = {};", &[]);
        assert!(!parse_package(&without_icon).expect("no icon").icon_present);
    }

    #[test]
    fn archive_size_cap_is_checked_before_zip_parsing() {
        let bytes = vec![0u8; MAX_ARCHIVE_BYTES + 1];
        let error = parse_package(&bytes).expect_err("too large");
        assert!(error.to_string().contains("4 MB"));
    }

    #[test]
    fn code_size_cap_rejects_more_than_two_megabytes() {
        let code = "x".repeat(MAX_CODE_BYTES + 1);
        let zip = zip_with(&[
            ("manifest.json", sample_manifest().as_bytes()),
            ("index.js", code.as_bytes()),
        ]);
        let error = parse_package(&zip).expect_err("code too large");
        assert!(error.to_string().contains("2 MB"));
    }

    #[test]
    fn path_traversal_and_absolute_names_are_rejected() {
        for name in ["../index.js", "nested/index.js", "/index.js", "C:index.js"] {
            let zip = zip_with(&[
                ("manifest.json", sample_manifest().as_bytes()),
                ("index.js", b"globalThis.marquee = {};"),
                (name, b"bad"),
            ]);
            assert!(parse_package(&zip).is_err(), "{name} should be rejected");
        }
    }

    #[test]
    fn symlinks_are_rejected() {
        let mut bytes = sample_zip();
        let mut index = 0;
        let mut patched = false;
        while index + 46 <= bytes.len() {
            if bytes[index..index + 4] == [0x50, 0x4b, 0x01, 0x02] {
                let name_len = u16::from_le_bytes([bytes[index + 28], bytes[index + 29]]) as usize;
                let name_start = index + 46;
                if bytes.get(name_start..name_start + name_len) == Some(b"index.js") {
                    // Version made by: Unix (3) so the external attributes are
                    // read as a Unix mode rather than DOS attributes.
                    bytes[index + 5] = 3;
                    let mode: u32 = 0o120777 << 16;
                    bytes[index + 38..index + 42].copy_from_slice(&mode.to_le_bytes());
                    patched = true;
                    break;
                }
            }
            index += 1;
        }
        assert!(patched, "central directory entry was not found");
        let error = parse_package(&bytes).expect_err("symlink");
        assert!(error.to_string().contains("symlink"), "{error}");
    }

    #[test]
    fn duplicate_and_encrypted_entries_are_rejected() {
        let mut duplicate = zip_with(&[
            ("manifest.json", sample_manifest().as_bytes()),
            ("index.js", b"globalThis.marquee = {};"),
            ("README.md", b"one"),
            ("readme.md", b"two"),
        ]);
        let error = parse_package(&duplicate).expect_err("duplicate");
        assert!(error.to_string().contains("duplicate"));

        // Set the encrypted flag in both the local and central headers. The
        // file was not actually encrypted, but the reader must refuse it.
        duplicate = sample_zip();
        let mut index = 0;
        let mut patched = 0;
        while index + 4 <= duplicate.len() {
            if duplicate[index..index + 4] == [0x50, 0x4b, 0x03, 0x04] {
                duplicate[index + 6] |= 0x01;
                patched += 1;
            } else if duplicate[index..index + 4] == [0x50, 0x4b, 0x01, 0x02] {
                duplicate[index + 8] |= 0x01;
                patched += 1;
            }
            index += 1;
        }
        assert!(patched > 0);
        let error = parse_package(&duplicate).expect_err("encrypted");
        assert!(
            error.to_string().contains("encrypted") || error.to_string().contains("invalid"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn missing_manifest_or_code_is_rejected() {
        let no_manifest = zip_with(&[("index.js", b"globalThis.marquee = {};")]);
        assert!(parse_package(&no_manifest).is_err());

        let no_code = zip_with(&[("manifest.json", sample_manifest().as_bytes())]);
        assert!(parse_package(&no_code).is_err());
    }

    #[test]
    fn unpacked_size_cap_stops_a_zip_bomb() {
        let big = vec![0u8; MAX_UNCOMPRESSED_BYTES + 1];
        let zip = zip_with(&[
            ("manifest.json", sample_manifest().as_bytes()),
            ("index.js", b"globalThis.marquee = {};"),
            ("README.md", &big),
        ]);
        let error = parse_package(&zip).expect_err("zip bomb");
        assert!(error.to_string().contains("8 MB"));
    }
}
