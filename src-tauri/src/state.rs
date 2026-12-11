use std::sync::Arc;

use crate::db::Db;
use crate::error::AppResult;
use crate::ext::pstream_proxy::PstreamProxy;
use crate::ext::service::ExtensionService;
use crate::image_cache::ImageCache;
use crate::jellyfin::service::JellyfinService;
use crate::plex::service::PlexService;
use crate::proxy::ProxyManager;
use crate::security::keyring::{read_tmdb_key, Credential, KeyKind};
use crate::server::native_player::NativePlayback;
use crate::stremio::service::StremioService;
use crate::tmdb::service::TmdbService;

pub struct AppState {
    pub db: Db,
    pub tmdb: TmdbService,
    pub jellyfin: JellyfinService,
    pub plex: PlexService,
    pub extensions: ExtensionService,
    pub stremio: StremioService,
    pub proxy: ProxyManager,
    pub pstream_proxy: Arc<PstreamProxy>,
    pub images: ImageCache,
    pub native: NativePlayback,
    pub version: &'static str,
}

impl AppState {
    pub fn new(db: Db, images: ImageCache, version: &'static str) -> AppResult<Self> {
        let credential = match read_tmdb_key() {
            Ok(Some(raw)) => match Credential::from_key(&raw) {
                Ok(credential) => Some(credential),
                Err(error) => {
                    tracing::warn!(
                        code = error.code.as_str(),
                        "stored TMDB key is not usable; starting in demo mode"
                    );
                    None
                }
            },
            Ok(None) => None,
            Err(error) => {
                tracing::warn!(
                    code = error.code.as_str(),
                    "Secret store is unavailable; starting in demo mode"
                );
                None
            }
        };

        db.with_conn(|conn| crate::ext::builtin::install(conn))?;
        let tmdb = TmdbService::new(db.clone(), version, credential)?;
        Ok(Self {
            db: db.clone(),
            tmdb,
            jellyfin: JellyfinService::new(),
            plex: PlexService::new(),
            extensions: ExtensionService::new(db.clone()),
            stremio: StremioService::new(db.clone(), version),
            // The sibling server binds no loopback proxy listeners. Media
            // sessions live in the same-origin registry behind the main
            // authenticated routes, and the extension stream proxy fails
            // closed until a same-origin route replaces it.
            proxy: ProxyManager::same_origin(),
            pstream_proxy: Arc::new(PstreamProxy::without_loopback_listener()),
            images,
            native: NativePlayback::from_env(),
            version,
        })
    }

    pub fn demo_mode(&self) -> bool {
        !self.tmdb.has_key()
    }

    pub fn key_kind(&self) -> KeyKind {
        self.tmdb.key_kind()
    }
}
