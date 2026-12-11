use rusqlite::Connection;

use crate::error::AppResult;
use crate::ext::manifest::Manifest;
use crate::ext::package::ExtPackage;

pub const PUBLIC_DOMAIN_ID: &str = "app.marquee.public-domain";

pub const PUBLIC_DOMAIN_MANIFEST: &str =
    include_str!("../../../extensions/public-domain/manifest.json");
pub const PUBLIC_DOMAIN_CODE: &str = include_str!("../../../extensions/public-domain/index.js");
#[cfg(test)]
pub const PUBLIC_DOMAIN_ICON: &[u8] = include_bytes!("../../../extensions/public-domain/icon.svg");

pub fn sample_package() -> AppResult<ExtPackage> {
    let manifest: Manifest = serde_json::from_str(PUBLIC_DOMAIN_MANIFEST).map_err(|_| {
        crate::error::AppError::extension_invalid("The built-in manifest is invalid.")
    })?;
    manifest.validate()?;
    Ok(ExtPackage {
        manifest,
        code: PUBLIC_DOMAIN_CODE.to_string(),
        icon_present: true,
    })
}

/// Seed the compiled-in extension in every existing tenant before commands
/// can see it. The code is stored in SQLite, never read from a user-writable
/// path at run time. An existing row keeps its enabled flag; the code and
/// manifest refresh with the app.
pub fn install(conn: &Connection) -> AppResult<()> {
    let mut statement = conn.prepare("SELECT id FROM tenants ORDER BY id")?;
    let tenants = statement
        .query_map([], |row| row.get::<_, i64>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(statement);
    for tenant_id in tenants {
        install_for_tenant(conn, tenant_id)?;
    }
    Ok(())
}

/// Seed the compiled-in extension in one tenant. Claim and join call this for
/// a tenant created after startup, so every person gets the same built-in set.
pub fn install_for_tenant(conn: &Connection, tenant_id: i64) -> AppResult<()> {
    let package = sample_package()?;
    if package.manifest.id != PUBLIC_DOMAIN_ID {
        return Err(crate::error::AppError::extension_invalid(
            "The built-in extension id does not match the expected package.",
        ));
    }
    crate::db::extensions::install_builtin(
        conn,
        tenant_id,
        &package.manifest,
        &package.code,
        &package.code_sha256(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_package_is_valid_and_has_an_icon() {
        let package = sample_package().expect("sample");
        assert_eq!(package.manifest.id, PUBLIC_DOMAIN_ID);
        assert_eq!(package.manifest.legal.kind.as_str(), "public-domain");
        assert!(package.code.contains("catalog.list"));
        assert!(PUBLIC_DOMAIN_ICON.starts_with(b"<svg"));
    }

    #[test]
    fn sample_manifest_lists_its_media_origins() {
        let package = sample_package().expect("sample");
        assert!(!package.manifest.permissions.network);
        assert!(package
            .manifest
            .allows_media_url("https://media.w3.org/2010/05/sintel/trailer.mp4"));
        assert!(package.manifest.allows_media_url(
            "https://archive.org/download/night-of-the-living-dead-1968_202508/film.mp4"
        ));
        assert!(package
            .manifest
            .allows_media_url("https://ia801604.us.archive.org/film.mp4"));
        assert!(!package
            .manifest
            .allows_media_url("https://netflix.com/watch/1"));
    }
}
