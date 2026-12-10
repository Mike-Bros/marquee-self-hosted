//! Public AniList identity and flat episode mapping.
//!
//! The client only reads public GraphQL data. The resolver turns a SEQUEL
//! chain into a validated entry map, and `ext/service.rs` caches it in
//! `anime_entry_map` and passes the public fields to source packs.

pub mod client;
pub mod models;
pub mod resolver;

pub use client::AniListClient;
pub use resolver::{AnimeMapping, LocalAnime};
