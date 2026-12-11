//! Server-side native playback sessions.
//!
//! A native-routed source is decoded by the mpv/libmpv player on the server and
//! encoded to a browser-playable HLS stream. The WebView never supplies an mpv
//! option, a command or an upstream URL. Rust writes every option into a private
//! config file and argv, and mpv opens only a loopback URL served by this
//! module. The browser gets a same-origin playlist URL owned by the signed-in
//! Remote-User subject.
//!
//! Limits: one process per session, a small global and per-user cap, an idle
//! timeout, a hard lifetime cap, and cleanup that kills the process and removes
//! its temporary directory. Server transcode through FFmpeg stays available as
//! the fallback when the mpv binary cannot be started.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::body::{Body, Bytes};
use axum::extract::{ConnectInfo, Extension, Path as AxumPath, Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use tokio::io::{AsyncReadExt, AsyncSeekExt};

use crate::error::{AppError, AppResult};
use crate::player::{
    FormatConfidence, PlaybackDecoder, PlaybackFormatHint, PlaybackKind, PlaybackPlan,
};
use crate::server::front_proxy::RemoteUser;
use crate::server::ServerState;

/// The generated CC0 test pattern compiled into the binary.
const NATIVE_FIXTURE: &[u8] = include_bytes!("fixtures/native-sample.mkv");
const NATIVE_FIXTURE_ADDRESS: &str = "native:fixture";

const MAX_STREAMS: usize = 4;
const MAX_STREAMS_PER_USER: usize = 2;
const IDLE_TIMEOUT: Duration = Duration::from_secs(120);
const MAX_LIFETIME: Duration = Duration::from_secs(6 * 60 * 60);
const PLAYLIST_WAIT_STEPS: usize = 200;
const PLAYLIST_WAIT_STEP: Duration = Duration::from_millis(100);
const SEGMENT_MAX_BYTES: u64 = 64 * 1024 * 1024;
const INPUT_CHUNK_BYTES: u64 = 64 * 1024;
const INPUT_URL_PREFIX: &str = "/native-input/";

const MPV_BIN_ENV: &str = "MARQUEE_MPV_BIN";
const FFMPEG_BIN_ENV: &str = "MARQUEE_FFMPEG_BIN";

/// A browser playlist URL and its opaque server session id.
#[derive(Debug, Clone)]
pub struct NativeStream {
    pub session_id: String,
    pub playlist_url: String,
}

#[derive(Debug, Clone)]
enum Source {
    /// The CC0 test pattern. Materialized inside the session folder.
    Fixture,
    File(PathBuf),
    Upstream {
        url: String,
        headers: Vec<(String, String)>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Engine {
    Mpv,
    Ffmpeg,
}

struct Session {
    input_token: String,
    owner: String,
    created: Instant,
    last_access: Instant,
    dir: PathBuf,
    playlist: PathBuf,
    input_url: String,
    source: Source,
    child: Option<Child>,
    engine: Engine,
    fallback_tried: bool,
    failed: bool,
}

#[derive(Debug, Clone)]
struct Settings {
    bind_addr: SocketAddr,
    data_dir: PathBuf,
    mpv_bin: String,
    ffmpeg_bin: String,
}

struct Inner {
    settings: Mutex<Settings>,
    sessions: Mutex<HashMap<String, Session>>,
    create_lock: Mutex<()>,
    client: reqwest::Client,
}

/// The managed native playback surface for the headless server.
#[derive(Clone)]
pub struct NativePlayback {
    inner: Arc<Inner>,
}

impl Default for NativePlayback {
    fn default() -> Self {
        Self::from_env()
    }
}

impl NativePlayback {
    pub fn from_env() -> Self {
        let bind_addr = std::env::var("MARQUEE_BIND_ADDR")
            .ok()
            .and_then(|raw| raw.trim().parse().ok())
            .unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 8787)));
        let data_dir = std::env::var("MARQUEE_DATA_DIR")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("data"))
            .join("native");
        let mpv_bin = std::env::var(MPV_BIN_ENV)
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "mpv".to_string());
        let ffmpeg_bin = std::env::var(FFMPEG_BIN_ENV)
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "ffmpeg".to_string());
        Self::with_settings(Settings {
            bind_addr,
            data_dir,
            mpv_bin,
            ffmpeg_bin,
        })
    }

    fn with_settings(settings: Settings) -> Self {
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::limited(5))
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            inner: Arc::new(Inner {
                settings: Mutex::new(settings),
                sessions: Mutex::new(HashMap::new()),
                create_lock: Mutex::new(()),
                client,
            }),
        }
    }

    /// Use the server's real bind address and data directory. Called once at
    /// startup before any session exists.
    pub fn configure(&self, bind_addr: SocketAddr, data_dir: PathBuf) {
        {
            let mut settings = lock(&self.inner.settings);
            settings.bind_addr = bind_addr;
            settings.data_dir = data_dir;
        }
        self.remove_stale_dirs();
    }

    /// Start the idle and lifetime reaper. The task lives as long as the
    /// server process.
    pub fn spawn_reaper(&self) {
        let playback = self.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(30));
            loop {
                ticker.tick().await;
                playback.sweep();
            }
        });
    }

    /// Rewrite every native variant to a same-origin HLS variant backed by a
    /// server session. The upstream URL and any upstream header stay on the
    /// server; the browser plan carries only the playlist path.
    pub fn prepare_plan(&self, owner: &str, plan: &mut PlaybackPlan) -> AppResult<()> {
        let native_indexes: Vec<usize> = plan
            .variants
            .iter()
            .enumerate()
            .filter(|(_, variant)| variant.decoder == PlaybackDecoder::Native)
            .map(|(index, _)| index)
            .collect();
        if native_indexes.is_empty() {
            return Ok(());
        }

        let headers = plan
            .headers
            .iter()
            .map(|entry| (entry.name.clone(), entry.value.clone()))
            .collect::<Vec<_>>();
        let mut rewrites = Vec::new();
        for index in native_indexes {
            match source_from_plan_variant(&plan.variants[index].url, &headers)
                .and_then(|source| self.create_session(owner, source, 0.0))
            {
                Ok(stream) => rewrites.push((index, stream)),
                Err(error) => {
                    for (_, stream) in rewrites {
                        let _ = self.stop_owned(owner, &stream.session_id);
                    }
                    return Err(error);
                }
            }
        }

        for (index, stream) in rewrites {
            let variant = &mut plan.variants[index];
            variant.url = stream.playlist_url;
            variant.kind = PlaybackKind::Hls;
            variant.decoder = PlaybackDecoder::Web;
            variant.format = Some(PlaybackFormatHint {
                container: Some("hls".to_string()),
                video_codec: Some("h264".to_string()),
                audio_codec: Some("aac".to_string()),
                confidence: FormatConfidence::Known,
            });
            variant.native_session_id = None;
        }

        plan.kind = PlaybackKind::Hls;
        plan.headers.clear();
        if let Some(first) = plan.variants.first() {
            plan.url = first.url.clone();
        }
        Ok(())
    }

    /// Create a native session and start the encoder. The playlist may not
    /// exist yet; the playlist handler waits for it.
    fn create_session(
        &self,
        owner: &str,
        source: Source,
        start_sec: f64,
    ) -> AppResult<NativeStream> {
        let _creating = lock(&self.inner.create_lock);
        self.sweep();
        let settings = lock(&self.inner.settings).clone();
        self.check_limits(owner)?;

        let id = random_hex(16)?;
        let input_token = random_hex(32)?;
        let dir = settings.data_dir.join(&id);
        std::fs::create_dir_all(&dir).map_err(|_| {
            AppError::native_load_failed("The native session folder could not be made.")
        })?;
        if let Err(error) = set_private_dir(&dir) {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(error);
        }

        let source = match source {
            Source::Fixture => {
                let path = dir.join("source.mkv");
                if std::fs::write(&path, NATIVE_FIXTURE).is_err() {
                    let _ = std::fs::remove_dir_all(&dir);
                    return Err(AppError::native_load_failed(
                        "The native sample could not be written.",
                    ));
                }
                Source::File(path)
            }
            Source::File(path) => Source::File(path),
            Source::Upstream { url, headers } => {
                if let Err(error) = validate_upstream_url(&url) {
                    let _ = std::fs::remove_dir_all(&dir);
                    return Err(error);
                }
                for (name, value) in &headers {
                    if let Err(error) = validate_header(name, value) {
                        let _ = std::fs::remove_dir_all(&dir);
                        return Err(error);
                    }
                }
                Source::Upstream { url, headers }
            }
        };

        let playlist = dir.join("master.m3u8");
        let input_url = format!(
            "http://127.0.0.1:{}{}{}/{}/media",
            settings.bind_addr.port(),
            INPUT_URL_PREFIX,
            id,
            input_token
        );
        if let Err(error) = validate_loopback_url(&input_url) {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(error);
        }

        if std::fs::write(dir.join("mpv.conf"), mpv_config()).is_err() {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(AppError::native_load_failed(
                "The native player config could not be written.",
            ));
        }

        let mut session = Session {
            input_token,
            owner: owner.to_string(),
            created: Instant::now(),
            last_access: Instant::now(),
            dir: dir.clone(),
            playlist,
            input_url,
            source,
            child: None,
            engine: Engine::Mpv,
            fallback_tried: false,
            failed: false,
        };

        let spawned = spawn_mpv(&settings, &session, start_sec);
        match spawned {
            Ok(child) => session.child = Some(child),
            Err(_) => match spawn_ffmpeg(&settings, &session) {
                Ok(child) => {
                    session.child = Some(child);
                    session.engine = Engine::Ffmpeg;
                    session.fallback_tried = true;
                }
                Err(_) => {
                    let _ = std::fs::remove_dir_all(&dir);
                    return Err(AppError::native_unavailable());
                }
            },
        }

        let playlist_url = format!("/native/{}/master.m3u8", id);
        lock(&self.inner.sessions).insert(id.clone(), session);
        Ok(NativeStream {
            session_id: id,
            playlist_url,
        })
    }

    fn check_limits(&self, owner: &str) -> AppResult<()> {
        let sessions = lock(&self.inner.sessions);
        let total = sessions.len();
        let for_owner = sessions
            .values()
            .filter(|session| session.owner == owner)
            .count();
        if total >= MAX_STREAMS || for_owner >= MAX_STREAMS_PER_USER {
            return Err(AppError::native_command_rejected(
                "Too many native streams are open. Stop one and try again.",
            ));
        }
        Ok(())
    }

    /// Kill and remove one session owned by this subject.
    pub fn stop_owned(&self, owner: &str, id: &str) -> AppResult<()> {
        if !is_session_id(id) {
            return Err(AppError::native_session_unknown());
        }
        let mut sessions = lock(&self.inner.sessions);
        let Some(session) = sessions.get(id) else {
            return Err(AppError::native_session_unknown());
        };
        if session.owner != owner {
            return Err(AppError::native_session_unknown());
        }
        if let Some(mut session) = sessions.remove(id) {
            stop_session(&mut session);
        }
        Ok(())
    }

    fn owned(&self, id: &str, owner: &str) -> bool {
        lock(&self.inner.sessions)
            .get(id)
            .is_some_and(|session| session.owner == owner)
    }

    /// Remove idle, expired, or finished sessions. Called by the reaper and on
    /// every new session.
    pub fn sweep(&self) {
        let now = Instant::now();
        let mut sessions = lock(&self.inner.sessions);
        let mut doomed = Vec::new();
        for (id, session) in sessions.iter_mut() {
            let expired = now.duration_since(session.created) > MAX_LIFETIME;
            let idle = now.duration_since(session.last_access) > IDLE_TIMEOUT;
            let exited = session
                .child
                .as_mut()
                .and_then(|child| child.try_wait().ok().flatten())
                .is_some();
            let finished = exited
                && session.last_access.elapsed() > Duration::from_secs(60)
                && std::fs::read_to_string(&session.playlist)
                    .map(|text| text.contains("#EXT-X-ENDLIST"))
                    .unwrap_or(false);
            if expired || idle || finished {
                doomed.push(id.clone());
            }
        }
        for id in doomed {
            if let Some(mut session) = sessions.remove(&id) {
                stop_session(&mut session);
            }
        }
    }

    fn remove_stale_dirs(&self) {
        let data_dir = lock(&self.inner.settings).data_dir.clone();
        let Ok(entries) = std::fs::read_dir(&data_dir) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if is_session_id(&name) && entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false)
            {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }

    fn input_target(&self, id: &str, token: &str) -> Option<Source> {
        let mut sessions = lock(&self.inner.sessions);
        let session = sessions.get_mut(id)?;
        if !constant_time_eq(session.input_token.as_bytes(), token.as_bytes()) {
            return None;
        }
        session.last_access = Instant::now();
        match &session.source {
            Source::Fixture => None,
            Source::File(path) => Some(Source::File(path.clone())),
            Source::Upstream { url, headers } => Some(Source::Upstream {
                url: url.clone(),
                headers: headers.clone(),
            }),
        }
    }

    async fn wait_playlist(&self, id: &str, owner: &str) -> PlaylistOutcome {
        for _ in 0..PLAYLIST_WAIT_STEPS {
            let failed = {
                let mut sessions = lock(&self.inner.sessions);
                match sessions.get_mut(id) {
                    None => return PlaylistOutcome::Unknown,
                    Some(session) if session.owner != owner => return PlaylistOutcome::Unknown,
                    Some(session) => {
                        if let Some(bytes) = read_ready_playlist(session) {
                            session.last_access = Instant::now();
                            return PlaylistOutcome::Ready(bytes);
                        }
                        if session.failed {
                            return PlaylistOutcome::Failed;
                        }
                        let exited = session
                            .child
                            .as_mut()
                            .and_then(|child| child.try_wait().ok().flatten())
                            .is_some();
                        if exited && session.engine == Engine::Mpv && !session.fallback_tried {
                            session.fallback_tried = true;
                            let settings = lock(&self.inner.settings).clone();
                            match spawn_ffmpeg(&settings, session) {
                                Ok(child) => {
                                    session.child = Some(child);
                                    session.engine = Engine::Ffmpeg;
                                    false
                                }
                                Err(_) => {
                                    session.failed = true;
                                    true
                                }
                            }
                        } else {
                            exited && !session.fallback_tried
                        }
                    }
                }
            };
            if failed {
                return PlaylistOutcome::Failed;
            }
            tokio::time::sleep(PLAYLIST_WAIT_STEP).await;
        }
        PlaylistOutcome::Failed
    }

    fn segment(&self, id: &str, owner: &str, name: &str) -> Option<PathBuf> {
        if !is_playlist_asset(name) {
            return None;
        }
        let session = {
            let mut sessions = lock(&self.inner.sessions);
            let session = sessions.get_mut(id)?;
            if session.owner != owner {
                return None;
            }
            session.last_access = Instant::now();
            session.dir.clone()
        };
        let candidate = session.join(name);
        let canonical_dir = session.canonicalize().ok()?;
        let canonical = candidate.canonicalize().ok()?;
        if !canonical.starts_with(&canonical_dir) {
            return None;
        }
        let metadata = std::fs::metadata(&canonical).ok()?;
        if !metadata.is_file() || metadata.len() > SEGMENT_MAX_BYTES {
            return None;
        }
        Some(canonical)
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        let sessions = self
            .sessions
            .get_mut()
            .unwrap_or_else(|error| error.into_inner());
        for (_, mut session) in sessions.drain() {
            stop_session(&mut session);
        }
    }
}

enum PlaylistOutcome {
    Ready(Vec<u8>),
    Unknown,
    Failed,
}

fn source_from_plan_variant(url: &str, headers: &[(String, String)]) -> AppResult<Source> {
    if url == NATIVE_FIXTURE_ADDRESS {
        return Ok(Source::Fixture);
    }
    validate_upstream_url(url)?;
    Ok(Source::Upstream {
        url: url.to_string(),
        headers: headers.to_vec(),
    })
}

fn read_ready_playlist(session: &Session) -> Option<Vec<u8>> {
    let bytes = std::fs::read(&session.playlist).ok()?;
    let text = std::str::from_utf8(&bytes).ok()?;
    if !text.starts_with("#EXTM3U") {
        return None;
    }
    if !text.contains(".ts") && !text.contains("#EXT-X-ENDLIST") {
        return None;
    }
    Some(bytes)
}

fn stop_session(session: &mut Session) {
    if let Some(mut child) = session.child.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let _ = std::fs::remove_dir_all(&session.dir);
}

fn spawn_mpv(settings: &Settings, session: &Session, start_sec: f64) -> std::io::Result<Child> {
    let mut command = Command::new(&settings.mpv_bin);
    command
        .arg(format!("--config-dir={}", session.dir.display()))
        .arg("--config=yes")
        .arg(format!("--o={}", session.playlist.to_string_lossy()))
        .arg(format!("--start={:.3}", start_sec.clamp(0.0, 360_000.0)))
        .arg(&session.input_url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    hide_window(&mut command);
    command.spawn()
}

fn spawn_ffmpeg(settings: &Settings, session: &Session) -> std::io::Result<Child> {
    let mut command = Command::new(&settings.ffmpeg_bin);
    command
        .args([
            "-hide_banner",
            "-nostdin",
            "-loglevel",
            "error",
            "-y",
            "-i",
            &session.input_url,
            "-map",
            "0:v:0?",
            "-map",
            "0:a:0?",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "23",
            "-pix_fmt",
            "yuv420p",
            "-g",
            "48",
            "-keyint_min",
            "48",
            "-sc_threshold",
            "0",
            "-c:a",
            "aac",
            "-b:a",
            "128k",
            "-ac",
            "2",
            "-f",
            "hls",
            "-hls_time",
            "2",
            "-hls_list_size",
            "0",
        ])
        .arg(&session.playlist)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    hide_window(&mut command);
    command.spawn()
}

fn hide_window(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = command;
    }
}

fn mpv_config() -> String {
    // Rust owns the whole surface. No user config, scripts, key bindings,
    // on-screen controls, extractor, external subtitles or resume state. The
    // output format and codecs are fixed so the browser receives H.264 and AAC
    // in HLS. Encoding options live in the [encoding] profile; mpv rejects the
    // output path in a config file, so only that path and the input URL are
    // argv.
    [
        "# Marquee Self-Hosted native session. Rust owns every option.",
        "config=yes",
        "terminal=no",
        "input-default-bindings=no",
        "input-vo-keyboard=no",
        "osc=no",
        "ytdl=no",
        "load-scripts=no",
        "autoload-files=no",
        "sub-auto=no",
        "audio-file-auto=no",
        "save-position-on-quit=no",
        "resume-playback=no",
        "hwdec=no",
        "vo=null",
        "ao=null",
        "",
        "[encoding]",
        "of=hls",
        "ofopts=hls_time=2,hls_list_size=0",
        "ovc=libx264",
        "ovcopts=preset=veryfast,crf=23,g=48,keyint_min=48,sc_threshold=0",
        "oac=aac",
        "oacopts=b=128k",
        "",
    ]
    .join("\n")
}

fn random_hex(bytes: usize) -> AppResult<String> {
    let mut value = vec![0u8; bytes];
    getrandom::getrandom(&mut value)
        .map_err(|_| AppError::internal("The native session could not be created."))?;
    let mut output = String::with_capacity(bytes * 2);
    for byte in value {
        use std::fmt::Write;
        let _ = write!(output, "{byte:02x}");
    }
    Ok(output)
}

pub fn is_session_id(value: &str) -> bool {
    value.len() == 32
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn is_input_token(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right) {
        diff |= a ^ b;
    }
    diff == 0
}

fn validate_header(name: &str, value: &str) -> AppResult<()> {
    if name.is_empty()
        || name.len() > 64
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return Err(AppError::playback_rejected(
            "The native source has an invalid request header.",
        ));
    }
    if value.len() > 1024 || value.contains(['\r', '\n']) {
        return Err(AppError::playback_rejected(
            "The native source has an invalid request header value.",
        ));
    }
    Ok(())
}

/// Only plain http on IPv4 loopback with a real port and the server's own
/// input route. No userinfo, query, fragment or control character.
pub fn validate_loopback_url(raw: &str) -> AppResult<()> {
    let invalid = || AppError::native_load_failed("The native stream address is not valid.");
    if raw.is_empty() || raw.len() > 2048 || raw.chars().any(char::is_control) {
        return Err(invalid());
    }
    let url = url::Url::parse(raw).map_err(|_| invalid())?;
    if url.scheme() != "http" || url.host_str() != Some("127.0.0.1") {
        return Err(invalid());
    }
    if url.port().is_none() || !url.username().is_empty() || url.password().is_some() {
        return Err(invalid());
    }
    if !url.path().starts_with(INPUT_URL_PREFIX)
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(invalid());
    }
    let parts = url.path().trim_matches('/').split('/').collect::<Vec<_>>();
    if parts.len() != 4 || parts[0] != "native-input" || parts[3] != "media" {
        return Err(invalid());
    }
    if !is_session_id(parts[1]) || !is_input_token(parts[2]) {
        return Err(invalid());
    }
    Ok(())
}

/// An upstream URL comes only from a plan built by Rust. The scheme must be
/// http or https, with a host and no userinfo.
pub fn validate_upstream_url(raw: &str) -> AppResult<()> {
    let invalid = || AppError::playback_rejected("The native source address is not valid.");
    if raw.is_empty() || raw.len() > 2048 || raw.chars().any(char::is_control) {
        return Err(invalid());
    }
    let url = url::Url::parse(raw).map_err(|_| invalid())?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(invalid());
    }
    if url.host().is_none() || !url.username().is_empty() || url.password().is_some() {
        return Err(invalid());
    }
    if url.fragment().is_some() {
        return Err(invalid());
    }
    Ok(())
}

fn is_playlist_asset(name: &str) -> bool {
    if name.len() < 4 || name.len() > 100 || name.starts_with('.') {
        return false;
    }
    if !name
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
    {
        return false;
    }
    name.ends_with(".ts") || name.ends_with(".m4s")
}

fn set_private_dir(path: &Path) -> AppResult<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(path)
            .map_err(AppError::from)?
            .permissions();
        permissions.set_mode(0o700);
        std::fs::set_permissions(path, permissions).map_err(AppError::from)?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

// HTTP handlers -----------------------------------------------------------------

pub async fn playlist_handler(
    State(state): State<Arc<ServerState>>,
    Extension(user): Extension<RemoteUser>,
    AxumPath(session_id): AxumPath<String>,
) -> Response {
    if !is_session_id(&session_id) || !state.app.native.owned(&session_id, &user.0) {
        return not_found();
    }
    match state.app.native.wait_playlist(&session_id, &user.0).await {
        PlaylistOutcome::Ready(bytes) => playlist_response(bytes),
        PlaylistOutcome::Unknown => not_found(),
        PlaylistOutcome::Failed => (
            StatusCode::BAD_GATEWAY,
            "The native stream did not become ready.",
        )
            .into_response(),
    }
}

pub async fn segment_handler(
    State(state): State<Arc<ServerState>>,
    Extension(user): Extension<RemoteUser>,
    AxumPath((session_id, name)): AxumPath<(String, String)>,
) -> Response {
    if !is_session_id(&session_id) {
        return not_found();
    }
    let Some(path) = state.app.native.segment(&session_id, &user.0, &name) else {
        return not_found();
    };
    match tokio::fs::read(&path).await {
        Ok(bytes) => {
            let mut response = Response::new(Body::from(bytes));
            *response.status_mut() = StatusCode::OK;
            let headers = response.headers_mut();
            headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("video/mp2t"));
            headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            response
        }
        Err(_) => not_found(),
    }
}

/// The loopback-only input route. It is deliberately outside the front proxy
/// middleware: mpv has no way to send Remote-User proof. Access needs a loopback
/// peer, an exact 32 hex session id and a 64 hex per-session token.
pub async fn input_handler(
    State(state): State<Arc<ServerState>>,
    AxumPath((session_id, token)): AxumPath<(String, String)>,
    request: Request,
) -> Response {
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0);
    let Some(peer) = peer else {
        return forbidden();
    };
    if !peer.ip().is_loopback() {
        return forbidden();
    }
    if !is_session_id(&session_id) || !is_input_token(&token) {
        return forbidden();
    }
    let Some(target) = state.app.native.input_target(&session_id, &token) else {
        return forbidden();
    };
    match target {
        Source::Fixture => forbidden(),
        Source::File(path) => file_input(path, request).await,
        Source::Upstream { url, headers } => {
            upstream_input(&state.app.native.inner.client, &url, &headers, request).await
        }
    }
}

async fn file_input(path: PathBuf, request: Request) -> Response {
    if request.method() != Method::GET && request.method() != Method::HEAD {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let metadata = match tokio::fs::metadata(&path).await {
        Ok(value) if value.is_file() => value,
        _ => return not_found(),
    };
    let total = metadata.len();
    if total == 0 {
        return not_found();
    }
    let range = match parse_range(request.headers(), total) {
        Ok(value) => value,
        Err(status) => return status.into_response(),
    };
    let (start, end) = range.unwrap_or((0, total.saturating_sub(1)));
    let length = end.saturating_sub(start) + 1;
    let body = if request.method() == Method::HEAD {
        Body::empty()
    } else {
        match range_body(&path, start, length).await {
            Ok(body) => body,
            Err(_) => return not_found(),
        }
    };
    let mut response = Response::new(body);
    *response.status_mut() = if range.is_some() {
        StatusCode::PARTIAL_CONTENT
    } else {
        StatusCode::OK
    };
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("video/x-matroska"),
    );
    headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Ok(value) = HeaderValue::from_str(&length.to_string()) {
        headers.insert(header::CONTENT_LENGTH, value);
    }
    if range.is_some() {
        if let Ok(value) = HeaderValue::from_str(&format!("bytes {start}-{end}/{total}")) {
            headers.insert(header::CONTENT_RANGE, value);
        }
    }
    response
}

async fn upstream_input(
    client: &reqwest::Client,
    url: &str,
    forwarded: &[(String, String)],
    request: Request,
) -> Response {
    if request.method() != Method::GET && request.method() != Method::HEAD {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    if validate_upstream_url(url).is_err() {
        return forbidden();
    }
    let method = if request.method() == Method::HEAD {
        reqwest::Method::HEAD
    } else {
        reqwest::Method::GET
    };
    let mut upstream = client.request(method, url);
    for (name, value) in forwarded {
        upstream = upstream.header(name, value);
    }
    if let Some(value) = request.headers().get(header::RANGE) {
        upstream = upstream.header(header::RANGE, value);
    }
    let response = match upstream.send().await {
        Ok(response) => response,
        Err(_) => return StatusCode::BAD_GATEWAY.into_response(),
    };
    let status = response.status();
    if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
        return StatusCode::RANGE_NOT_SATISFIABLE.into_response();
    }
    if !status.is_success() && status != reqwest::StatusCode::PARTIAL_CONTENT {
        return StatusCode::BAD_GATEWAY.into_response();
    }
    if validate_upstream_url(response.url().as_str()).is_err() {
        return forbidden();
    }
    let mut builder = Response::builder()
        .status(StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::BAD_GATEWAY));
    for name in [
        header::CONTENT_TYPE,
        header::CONTENT_LENGTH,
        header::CONTENT_RANGE,
        header::ACCEPT_RANGES,
    ] {
        if let Some(value) = response.headers().get(&name) {
            if let Ok(value) = HeaderValue::from_bytes(value.as_bytes()) {
                builder = builder.header(name, value);
            }
        }
    }
    let body = if request.method() == Method::HEAD {
        Body::empty()
    } else {
        Body::from_stream(response.bytes_stream())
    };
    builder
        .header(header::CACHE_CONTROL, "no-store")
        .body(body)
        .unwrap_or_else(|_| StatusCode::BAD_GATEWAY.into_response())
}

async fn range_body(path: &Path, start: u64, length: u64) -> std::io::Result<Body> {
    let mut file = tokio::fs::File::open(path).await?;
    file.seek(std::io::SeekFrom::Start(start)).await?;
    let stream = futures_util::stream::unfold((file, length), |(mut file, remaining)| async move {
        if remaining == 0 {
            return None;
        }
        let want = remaining.min(INPUT_CHUNK_BYTES) as usize;
        let mut buffer = vec![0u8; want];
        match file.read(&mut buffer).await {
            Ok(0) => None,
            Ok(read) => {
                buffer.truncate(read);
                Some((
                    Ok::<Bytes, std::io::Error>(Bytes::from(buffer)),
                    (file, remaining - read as u64),
                ))
            }
            Err(error) => Some((Err::<Bytes, std::io::Error>(error), (file, 0))),
        }
    });
    Ok(Body::from_stream(stream))
}

fn parse_range(
    headers: &axum::http::HeaderMap,
    total: u64,
) -> Result<Option<(u64, u64)>, StatusCode> {
    let Some(value) = headers.get(header::RANGE) else {
        return Ok(None);
    };
    let value = value
        .to_str()
        .map_err(|_| StatusCode::RANGE_NOT_SATISFIABLE)?;
    let Some(raw) = value.strip_prefix("bytes=") else {
        return Err(StatusCode::RANGE_NOT_SATISFIABLE);
    };
    if raw.contains(',') {
        return Err(StatusCode::RANGE_NOT_SATISFIABLE);
    }
    let (start_raw, end_raw) = raw
        .split_once('-')
        .ok_or(StatusCode::RANGE_NOT_SATISFIABLE)?;
    if start_raw.is_empty() {
        let suffix: u64 = end_raw
            .parse()
            .map_err(|_| StatusCode::RANGE_NOT_SATISFIABLE)?;
        if suffix == 0 {
            return Err(StatusCode::RANGE_NOT_SATISFIABLE);
        }
        let start = total.saturating_sub(suffix);
        return Ok(Some((start, total - 1)));
    }
    let start: u64 = start_raw
        .parse()
        .map_err(|_| StatusCode::RANGE_NOT_SATISFIABLE)?;
    if start >= total {
        return Err(StatusCode::RANGE_NOT_SATISFIABLE);
    }
    let end = if end_raw.is_empty() {
        total - 1
    } else {
        end_raw
            .parse::<u64>()
            .map_err(|_| StatusCode::RANGE_NOT_SATISFIABLE)?
            .min(total - 1)
    };
    if end < start {
        return Err(StatusCode::RANGE_NOT_SATISFIABLE);
    }
    Ok(Some((start, end)))
}

fn playlist_response(bytes: Vec<u8>) -> Response {
    let mut response = Response::new(Body::from(bytes));
    *response.status_mut() = StatusCode::OK;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/vnd.apple.mpegurl"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn not_found() -> Response {
    (StatusCode::NOT_FOUND, "Not found").into_response()
}

fn forbidden() -> Response {
    (StatusCode::FORBIDDEN, "Forbidden").into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    fn test_playback(root: PathBuf) -> NativePlayback {
        NativePlayback::with_settings(Settings {
            bind_addr: SocketAddr::from(([127, 0, 0, 1], 8787)),
            data_dir: root,
            mpv_bin: "marquee-definitely-missing-mpv".to_string(),
            ffmpeg_bin: "marquee-definitely-missing-ffmpeg".to_string(),
        })
    }

    fn temp_root(name: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("marquee-native-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    #[test]
    fn loopback_input_urls_are_the_only_native_addresses() {
        assert!(validate_loopback_url(
            "http://127.0.0.1:8787/native-input/0123456789abcdef0123456789abcdef/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef/media"
        )
        .is_ok());
        for rejected in [
            "https://127.0.0.1:8787/native-input/0123456789abcdef0123456789abcdef/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef/media",
            "http://localhost:8787/native-input/0123456789abcdef0123456789abcdef/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef/media",
            "http://192.168.1.20:8787/native-input/0123456789abcdef0123456789abcdef/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef/media",
            "http://user:pass@127.0.0.1:8787/native-input/0123456789abcdef0123456789abcdef/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef/media",
            "http://127.0.0.1/native-input/0123456789abcdef0123456789abcdef/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef/media",
            "http://127.0.0.1:8787/media",
            "http://127.0.0.1:8787/native-input/0123456789abcdef0123456789abcdef/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef/media?x=1",
            "http://127.0.0.1:8787/native-input/0123456789abcdef0123456789abcdef/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef/media#frag",
            "file:///etc/passwd",
            "http://127.0.0.1:8787/native-input/../0123456789abcdef0123456789abcdef/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef/media",
        ] {
            assert!(
                validate_loopback_url(rejected).is_err(),
                "{rejected} must be refused"
            );
        }
    }

    #[test]
    fn upstream_native_urls_are_http_or_https_without_userinfo() {
        for accepted in [
            "https://media.example.org/film.mkv",
            "http://192.168.1.20:8096/videos/1/stream?api_key=server-side",
        ] {
            assert!(validate_upstream_url(accepted).is_ok(), "{accepted}");
        }
        for rejected in [
            "file:///etc/passwd",
            "data:video/mp4;base64,AAAA",
            "javascript:alert(1)",
            "https://user:pass@media.example.org/film.mkv",
            "https://media.example.org/film.mkv#fragment",
            "https://media.example.org/fi\nlm.mkv",
        ] {
            assert!(
                validate_upstream_url(rejected).is_err(),
                "{rejected} must be refused"
            );
        }
    }

    #[test]
    fn session_ids_tokens_and_playlist_names_are_closed_vocabularies() {
        assert!(is_session_id("0123456789abcdef0123456789abcdef"));
        assert!(!is_session_id("0123456789ABCDEF0123456789ABCDEF"));
        assert!(!is_session_id("0123456789abcdef"));
        assert!(is_input_token(
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        ));
        assert!(!is_input_token("0123456789abcdef"));
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));

        for name in ["master0.ts", "master10.ts", "init-1.m4s"] {
            assert!(is_playlist_asset(name), "{name}");
        }
        for name in [
            "../master0.ts",
            "..\\master0.ts",
            "master0.ts/../x",
            ".master0.ts",
            "master0.m3u8",
            "master0.ts?x=1",
        ] {
            assert!(!is_playlist_asset(name), "{name}");
        }
    }

    #[test]
    fn mpv_config_is_rust_owned_and_keeps_the_surface_closed() {
        let config = mpv_config();
        assert!(config.contains("[encoding]"));
        assert!(config.contains("of=hls"));
        assert!(config.contains("ovc=libx264"));
        assert!(config.contains("oac=aac"));
        assert!(!config.lines().any(|line| line.starts_with("o=")));
        for option in [
            "config=yes",
            "input-default-bindings=no",
            "input-vo-keyboard=no",
            "osc=no",
            "ytdl=no",
            "load-scripts=no",
            "autoload-files=no",
            "sub-auto=no",
            "audio-file-auto=no",
            "save-position-on-quit=no",
            "resume-playback=no",
            "hwdec=no",
        ] {
            assert!(config.contains(option), "{option} must stay set");
        }
    }

    #[test]
    fn a_web_plan_is_left_alone() {
        let root = temp_root("web-plan");
        let playback = test_playback(root.clone());
        let mut plan = crate::player::plan_for_title(crate::player::NIGHT_OF_THE_LIVING_DEAD_ID)
            .expect("film plan");
        let before = plan.clone();
        playback.prepare_plan("alice", &mut plan).expect("web plan");
        assert_eq!(plan, before);
        assert!(lock(&playback.inner.sessions).is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_native_plan_without_an_engine_fails_closed() {
        let root = temp_root("missing-engine");
        let playback = test_playback(root.clone());
        let mut plan =
            crate::player::plan_for_title(crate::player::NATIVE_SAMPLE_ID).expect("sample plan");
        let error = playback
            .prepare_plan("alice", &mut plan)
            .expect_err("no engine");
        assert_eq!(error.code, ErrorCode::NativeUnavailable);
        assert_eq!(plan.kind, PlaybackKind::Mkv);
        assert_eq!(plan.variants[0].decoder, PlaybackDecoder::Native);
        assert!(lock(&playback.inner.sessions).is_empty());
        if let Ok(entries) = std::fs::read_dir(&root) {
            assert_eq!(entries.count(), 0, "failed sessions leave no folder");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn per_user_and_global_limits_are_enforced() {
        let root = temp_root("limits");
        let playback = test_playback(root.clone());
        for index in 0..MAX_STREAMS_PER_USER {
            let mut sessions = lock(&playback.inner.sessions);
            sessions.insert(
                format!("{index:032x}"),
                Session {
                    input_token: "0".repeat(64),
                    owner: "alice".to_string(),
                    created: Instant::now(),
                    last_access: Instant::now(),
                    dir: root.join(format!("{index:032x}")),
                    playlist: root.join("unused.m3u8"),
                    input_url: String::new(),
                    source: Source::Fixture,
                    child: None,
                    engine: Engine::Mpv,
                    fallback_tried: false,
                    failed: false,
                },
            );
        }
        let error = playback.check_limits("alice").expect_err("per user cap");
        assert_eq!(error.code, ErrorCode::NativeCommandRejected);
        assert!(playback.check_limits("bob").is_ok());

        {
            let mut sessions = lock(&playback.inner.sessions);
            for index in MAX_STREAMS_PER_USER..MAX_STREAMS {
                sessions.insert(
                    format!("{index:032x}"),
                    Session {
                        input_token: "0".repeat(64),
                        owner: "bob".to_string(),
                        created: Instant::now(),
                        last_access: Instant::now(),
                        dir: root.join(format!("{index:032x}")),
                        playlist: root.join("unused.m3u8"),
                        input_url: String::new(),
                        source: Source::Fixture,
                        child: None,
                        engine: Engine::Mpv,
                        fallback_tried: false,
                        failed: false,
                    },
                );
            }
        }
        let error = playback.check_limits("carol").expect_err("global cap");
        assert_eq!(error.code, ErrorCode::NativeCommandRejected);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn stop_is_owner_only() {
        let root = temp_root("stop-owner");
        let playback = test_playback(root.clone());
        {
            let mut sessions = lock(&playback.inner.sessions);
            sessions.insert(
                "0123456789abcdef0123456789abcdef".to_string(),
                Session {
                    input_token: "0".repeat(64),
                    owner: "alice".to_string(),
                    created: Instant::now(),
                    last_access: Instant::now(),
                    dir: root.join("0123456789abcdef0123456789abcdef"),
                    playlist: root.join("unused.m3u8"),
                    input_url: String::new(),
                    source: Source::Fixture,
                    child: None,
                    engine: Engine::Mpv,
                    fallback_tried: false,
                    failed: false,
                },
            );
        }
        assert_eq!(
            playback
                .stop_owned("bob", "0123456789abcdef0123456789abcdef")
                .expect_err("other user")
                .code,
            ErrorCode::NativeSessionUnknown
        );
        assert!(playback.owned("0123456789abcdef0123456789abcdef", "alice"));
        playback
            .stop_owned("alice", "0123456789abcdef0123456789abcdef")
            .expect("owner stop");
        assert!(!playback.owned("0123456789abcdef0123456789abcdef", "alice"));
        let _ = std::fs::remove_dir_all(root);
    }
}
