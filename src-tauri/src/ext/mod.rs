pub mod aether;
pub mod builtin;
pub mod cloudstream;
pub mod fork;
pub mod format;
pub mod host;
pub mod install;
pub mod manifest;
pub mod net;
pub mod package;
pub mod pstream;
pub mod pstream_proxy;
pub mod result;
pub mod service;

/// The highest episode number a source query accepts. Long running anime
/// (Detective Conan, One Piece, Sazae-san) use absolute episode numbers far
/// above 999. Zero, negative numbers and anything past this bound stay
/// invalid.
pub const MAX_EPISODE_NUMBER: i64 = 99_999;
