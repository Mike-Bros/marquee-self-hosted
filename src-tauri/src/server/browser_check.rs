//! User assisted browser check for the self hosted web surface.
//!
//! The player asks for a probe after a proxied stream fails. Rust resolves
//! the stream again in the caller's tenant, asks it once through the
//! authenticated same-origin entry inside Rust, and confirms the challenge
//! options are in the page body. The answer carries an opaque handle bound
//! to that tenant. Open returns the challenged page on the challenge host,
//! without a query, fragment or credentials, for the person to open in
//! their own browser. Marquee never clicks, solves or fabricates a
//! clearance cookie, and no server side browser exists here.
//!
//! The person hands one scoped cookie back through poll. Rust derives the
//! host from the handle, stores the cookie under (tenant, host) only for
//! the duration of one verification ask through the same entry, and reports
//! solved only when that ask answers successfully with no challenge
//! recorded. Anything else clears the cookie again and stays waiting.
//! Native and direct rows have no same-origin entry, so they can never use
//! a server side cookie and stay honestly outside this flow.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::db::scoped::Scope;
use crate::error::{AppError, AppResult};
use crate::ext::net::public_https_url;
use crate::ext::pstream::PstreamPlanInput;
use crate::ext::pstream_proxy::{ChallengeCookieStore, PstreamProxy, SAME_ORIGIN_STREAM_PREFIX};
use crate::player::{PlaybackDecoder, PlaybackKind};
use crate::state::AppState;

/// How long a person has to finish the check after opening the page.
pub const BROWSER_CHECK_TIMEOUT: Duration = Duration::from_secs(180);
/// One request to learn whether the stream is challenged.
const CHALLENGE_PROBE_TIMEOUT: Duration = Duration::from_secs(15);
/// One verification ask with a submitted cookie.
const CHALLENGE_VERIFY_TIMEOUT: Duration = Duration::from_secs(15);
/// A finished or never opened check is dropped after this long.
const CHECK_RETENTION: Duration = Duration::from_secs(30 * 60);
/// Cookie submissions one check may receive before it must restart.
const MAX_SUBMISSIONS_PER_CHECK: u32 = 5;
/// Cookie submissions one tenant may make inside the rate window.
const MAX_SUBMISSIONS_PER_TENANT: usize = 10;
const SUBMISSION_WINDOW: Duration = Duration::from_secs(60);
/// The desktop transfer bounds for one cookie header and one value.
const MAX_COOKIE_HEADER_BYTES: usize = 4096;
const MAX_COOKIE_VALUE_BYTES: usize = 2048;
/// The only cookie name this handoff accepts. The field is deliberately
/// scoped to the one clearance cookie the challenge store exists for.
const ALLOWED_COOKIE_NAMES: [&str; 1] = ["cf_clearance"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BrowserCheckState {
    Waiting,
    Solved,
    Cancelled,
    TimedOut,
    Failed,
}

/// The probe answer. `handle` is empty when no real challenge was found, so
/// the page keeps the ordinary source error.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserCheckProbe {
    pub handle: String,
    pub required: bool,
    pub source_name: String,
}

/// The open, poll and cancel answer. `stream_url` is the same-origin entry
/// the check probed, never the signed upstream URL. `page_url` is set only
/// by open on the web surface: the challenged page for the person to open.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserCheckStatus {
    pub state: BrowserCheckState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_url: Option<String>,
}

impl BrowserCheckStatus {
    fn for_state(state: BrowserCheckState) -> Self {
        Self {
            state,
            stream_url: None,
            kind: None,
            page_url: None,
        }
    }
}

/// What a handler needs to know about one check, without any cookie.
#[derive(Debug, Clone)]
pub struct BrowserCheckSnapshot {
    pub host: String,
    pub page_url: String,
    pub entry_id: String,
    pub kind: String,
    pub state: BrowserCheckState,
}

impl BrowserCheckSnapshot {
    fn status(&self) -> BrowserCheckStatus {
        if self.state == BrowserCheckState::Solved {
            BrowserCheckStatus {
                state: self.state,
                stream_url: Some(format!("{SAME_ORIGIN_STREAM_PREFIX}/{}", self.entry_id)),
                kind: Some(self.kind.clone()),
                page_url: None,
            }
        } else {
            BrowserCheckStatus::for_state(self.state)
        }
    }
}

/// One check. The cookie is never a field here: a submitted cookie goes
/// straight into the tenant and host keyed store, and only for the one
/// verification ask.
struct WebCheck {
    tenant_id: i64,
    host: String,
    page_url: String,
    entry_id: String,
    kind: String,
    registered_at: Instant,
    opened_at: Option<Instant>,
    state: BrowserCheckState,
    submit_attempts: u32,
}

/// Managed state for the open checks. Every lookup names the tenant the
/// handle was bound to at probe time, so a handle from another tenant
/// answers exactly like an unknown one.
pub struct BrowserCheckFlow {
    checks: Mutex<HashMap<String, WebCheck>>,
    submissions: Mutex<HashMap<i64, Vec<Instant>>>,
}

impl BrowserCheckFlow {
    pub fn new() -> Self {
        Self {
            checks: Mutex::new(HashMap::new()),
            submissions: Mutex::new(HashMap::new()),
        }
    }

    fn lock_checks(&self) -> MutexGuard<'_, HashMap<String, WebCheck>> {
        self.checks
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Keep one confirmed challenge for one tenant. The handle is random
    /// and opaque; the entry id stays in Rust.
    pub fn register(
        &self,
        tenant_id: i64,
        host: &str,
        entry_id: &str,
        challenged_path: Option<&str>,
        source_page: &str,
        kind: &str,
    ) -> Option<String> {
        if tenant_id < 0 {
            return None;
        }
        let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
        if host.is_empty()
            || host.len() > 253
            || !host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
            || host.starts_with('.')
            || host.contains("..")
        {
            return None;
        }
        if entry_id.len() != 16 || !entry_id.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let page_url = popup_page(&host, challenged_path, source_page);
        let handle = crate::proxy::random_hex(16).ok()?;
        let mut guard = self.lock_checks();
        guard.retain(|_, check| check.registered_at.elapsed() < CHECK_RETENTION);
        guard.insert(
            handle.clone(),
            WebCheck {
                tenant_id,
                host,
                page_url,
                entry_id: entry_id.to_ascii_lowercase(),
                kind: kind.to_string(),
                registered_at: Instant::now(),
                opened_at: None,
                state: BrowserCheckState::Waiting,
                submit_attempts: 0,
            },
        );
        Some(handle)
    }

    pub fn snapshot(&self, tenant_id: i64, handle: &str) -> Option<BrowserCheckSnapshot> {
        let guard = self.lock_checks();
        let check = guard.get(handle)?;
        if check.tenant_id != tenant_id {
            return None;
        }
        Some(BrowserCheckSnapshot {
            host: check.host.clone(),
            page_url: check.page_url.clone(),
            entry_id: check.entry_id.clone(),
            kind: check.kind.clone(),
            state: check.state,
        })
    }

    fn status_for(&self, tenant_id: i64, handle: &str) -> Option<BrowserCheckStatus> {
        self.snapshot(tenant_id, handle).map(|s| s.status())
    }

    /// Record the first open. A repeat open keeps the first deadline.
    pub fn mark_open(&self, tenant_id: i64, handle: &str, now: Instant) -> bool {
        let mut guard = self.lock_checks();
        let Some(check) = guard.get_mut(handle) else {
            return false;
        };
        if check.tenant_id != tenant_id || check.state != BrowserCheckState::Waiting {
            return false;
        }
        if check.opened_at.is_none() {
            check.opened_at = Some(now);
        }
        true
    }

    /// Decide the timeout against a clock the caller passes, so a test
    /// needs no sleep. A timed out check clears its tenant's host cookie.
    pub fn deadline(
        &self,
        tenant_id: i64,
        handle: &str,
        now: Instant,
        cookies: &ChallengeCookieStore,
    ) -> Option<BrowserCheckStatus> {
        let mut guard = self.lock_checks();
        let check = guard.get_mut(handle)?;
        if check.tenant_id != tenant_id {
            return None;
        }
        if check.state == BrowserCheckState::Waiting
            && check
                .opened_at
                .is_some_and(|opened| now.duration_since(opened) >= BROWSER_CHECK_TIMEOUT)
        {
            let host = check.host.clone();
            check.state = BrowserCheckState::TimedOut;
            cookies.clear_host_for_tenant(tenant_id, &host);
        }
        Some(Self::status_of(check))
    }

    /// Finish a check whose cookie the caller has just verified upstream.
    pub fn mark_solved(&self, tenant_id: i64, handle: &str) -> Option<BrowserCheckStatus> {
        let mut guard = self.lock_checks();
        let check = guard.get_mut(handle)?;
        if check.tenant_id != tenant_id {
            return None;
        }
        if check.state == BrowserCheckState::Waiting {
            check.state = BrowserCheckState::Solved;
        }
        Some(Self::status_of(check))
    }

    /// Stop the check: clear this tenant's host cookie with it.
    pub fn cancel(
        &self,
        tenant_id: i64,
        handle: &str,
        cookies: &ChallengeCookieStore,
    ) -> Option<BrowserCheckStatus> {
        let mut guard = self.lock_checks();
        let check = guard.get_mut(handle)?;
        if check.tenant_id != tenant_id {
            return None;
        }
        if check.state == BrowserCheckState::Waiting {
            let host = check.host.clone();
            check.state = BrowserCheckState::Cancelled;
            cookies.clear_host_for_tenant(tenant_id, &host);
        }
        Some(Self::status_of(check))
    }

    /// Count one cookie submission against both the per-check bound and the
    /// per-tenant rate window. Refusal is a validation error with a retry
    /// delay; no cookie value appears in it.
    pub fn record_submission(&self, tenant_id: i64, handle: &str, now: Instant) -> AppResult<()> {
        {
            let mut guard = self.lock_checks();
            let Some(check) = guard.get_mut(handle) else {
                return Err(unknown_check());
            };
            if check.tenant_id != tenant_id {
                return Err(unknown_check());
            }
            if check.state != BrowserCheckState::Waiting {
                return Err(AppError::validation(
                    "That browser check is not waiting for a cookie.",
                ));
            }
            check.submit_attempts += 1;
            if check.submit_attempts > MAX_SUBMISSIONS_PER_CHECK {
                return Err(too_many_submissions());
            }
        }
        let mut submissions = self
            .submissions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let window = submissions.entry(tenant_id).or_default();
        window.retain(|at| now.duration_since(*at) < SUBMISSION_WINDOW);
        if window.len() >= MAX_SUBMISSIONS_PER_TENANT {
            return Err(too_many_submissions());
        }
        window.push(now);
        Ok(())
    }

    fn status_of(check: &WebCheck) -> BrowserCheckStatus {
        BrowserCheckSnapshot {
            host: check.host.clone(),
            page_url: check.page_url.clone(),
            entry_id: check.entry_id.clone(),
            kind: check.kind.clone(),
            state: check.state,
        }
        .status()
    }
}

impl Default for BrowserCheckFlow {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for BrowserCheckFlow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.lock_checks().len();
        f.debug_struct("BrowserCheckFlow")
            .field("checks", &count)
            .finish_non_exhaustive()
    }
}

fn unknown_check() -> AppError {
    AppError::not_found("That browser check is not open. Start it again from the player.")
}

fn too_many_submissions() -> AppError {
    AppError::validation("Too many cookie submissions. Wait a minute and try again.")
        .with_retry_after(60)
}

/// A source path may never carry a separator escape, a control byte or a dot
/// segment. The page still needs the source's own route, not only its root.
fn safe_source_path(path: &str) -> bool {
    if !path.starts_with('/') || path.len() > 2048 || path.contains('\\') {
        return false;
    }
    if path.chars().any(char::is_control) {
        return false;
    }
    let lower = path.to_ascii_lowercase();
    if lower.contains("%2f")
        || lower.contains("%5c")
        || lower.contains("%2e")
        || lower.contains("%252f")
        || lower.contains("%255c")
        || lower.contains("%252e")
    {
        return false;
    }
    !path
        .split('/')
        .any(|segment| segment == "." || segment == "..")
}

/// Turn a challenged page path into the page target. The path is checked
/// again before it leaves Rust: no query, fragment, encoded dot segment or
/// separator, and a public https origin on this same challenge host only.
fn safe_challenge_page(host: &str, path: &str) -> Option<String> {
    if path.is_empty() || path.contains(['?', '#']) || !safe_source_path(path) {
        return None;
    }
    let page = format!("https://{host}{path}");
    if public_https_url(&page).is_some() {
        Some(page)
    } else {
        None
    }
}

/// The page the person opens: the path that was actually challenged, then
/// the source page's path when it is on the same challenge host, otherwise
/// the origin root. The query, fragment and credentials never cross.
fn popup_page(host: &str, challenged_path: Option<&str>, source_page: &str) -> String {
    let root = format!("https://{host}/");
    if let Some(path) = challenged_path {
        if let Some(page) = safe_challenge_page(host, path) {
            return page;
        }
    }
    let trimmed = source_page.trim();
    let lower = trimmed.to_ascii_lowercase();
    if trimmed.contains('\\')
        || lower.contains("%2e")
        || lower.contains("%2f")
        || lower.contains("%5c")
    {
        return root;
    }
    let Ok(candidate) = reqwest::Url::parse(trimmed) else {
        return root;
    };
    let same_host = candidate
        .host_str()
        .is_some_and(|value| value.eq_ignore_ascii_case(host));
    if candidate.scheme() != "https"
        || !same_host
        || candidate.port().is_some()
        || !candidate.username().is_empty()
        || candidate.password().is_some()
        || !safe_source_path(candidate.path())
    {
        return root;
    }
    let page = format!("https://{host}{}", candidate.path());
    if public_https_url(&page).is_some() {
        page
    } else {
        root
    }
}

/// Recheck the stored page before it is handed out: https on the challenge
/// host, no port, credentials, query or fragment, and a safe path.
fn validate_page_url(snapshot: &BrowserCheckSnapshot) -> AppResult<()> {
    let denied = || AppError::extension_denied("That browser check host is not allowed.");
    let page = reqwest::Url::parse(&snapshot.page_url).map_err(|_| denied())?;
    let same_host = page
        .host_str()
        .is_some_and(|value| value.eq_ignore_ascii_case(&snapshot.host));
    if page.scheme() != "https"
        || !same_host
        || page.port().is_some()
        || !page.username().is_empty()
        || page.password().is_some()
        || page.query().is_some()
        || page.fragment().is_some()
        || !safe_source_path(page.path())
    {
        return Err(denied());
    }
    Ok(())
}

/// Turn the pasted text into one scoped `Cookie` header value.
///
/// The field accepts either the bare `cf_clearance` value or a
/// `cf_clearance=value` pair. Any other cookie name, a duplicate pair, a
/// control byte, whitespace inside a value, an empty value or anything
/// past the desktop transfer bounds is refused. Error messages never carry
/// any part of the submitted text.
pub fn scoped_cookie_header(raw: &str) -> AppResult<String> {
    let invalid =
        || AppError::validation("That cookie is not valid. Paste only the cf_clearance value.");
    let text = raw.trim();
    if text.is_empty() || text.len() > MAX_COOKIE_HEADER_BYTES {
        return Err(AppError::validation(
            "Paste the cf_clearance cookie value to continue.",
        ));
    }
    if text.chars().any(char::is_control) {
        return Err(invalid());
    }
    let pairs: Vec<&str> = text.split(';').collect();
    let multiple = pairs.len() > 1;
    let mut parts: Vec<String> = Vec::new();
    let mut seen_clearance = false;
    for pair in pairs {
        let pair = pair.trim();
        if pair.is_empty() {
            return Err(invalid());
        }
        let (name, value) = match pair.split_once('=') {
            Some((name, value)) if ALLOWED_COOKIE_NAMES.contains(&name.trim()) => {
                (name.trim().to_string(), value.trim().to_string())
            }
            _ if multiple => return Err(invalid()),
            _ => ("cf_clearance".to_string(), pair.to_string()),
        };
        if !ALLOWED_COOKIE_NAMES.contains(&name.as_str()) {
            return Err(AppError::validation(
                "Only the cf_clearance cookie is accepted for this handoff.",
            ));
        }
        if seen_clearance {
            return Err(invalid());
        }
        seen_clearance = true;
        if value.is_empty()
            || value.len() > MAX_COOKIE_VALUE_BYTES
            || value.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            return Err(invalid());
        }
        parts.push(format!("{name}={value}"));
    }
    let header = parts.join("; ");
    if header.is_empty() || header.len() > MAX_COOKIE_HEADER_BYTES {
        return Err(invalid());
    }
    Ok(header)
}

/// The extension's display name from the plan label `"<name> Pstream stream"`.
fn source_name_from_label(label: &str, fallback: &str) -> String {
    label
        .strip_suffix(" Pstream stream")
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(fallback)
        .to_string()
}

fn strict_input<T>(args: &Value) -> AppResult<T>
where
    T: serde::de::DeserializeOwned,
{
    serde_json::from_value(args.clone()).map_err(|_| {
        AppError::validation(
            "The browser check arguments are invalid. Only the documented fields are accepted.",
        )
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct HandleArgs {
    handle: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PollArgs {
    handle: String,
    #[serde(default)]
    cookie: Option<String>,
}

/// Resolve the stream again in the caller's tenant, ask it once through the
/// same-origin entry and keep one confirmed challenge for that tenant. A
/// direct row, a native row and a row that is not really challenged answer
/// `required: false` with an empty handle, so the ordinary source error
/// stands.
pub async fn browser_check_probe(
    state: &AppState,
    scope: Scope,
    subject: &str,
    args: &Value,
) -> AppResult<BrowserCheckProbe> {
    let object = args
        .as_object()
        .ok_or_else(|| AppError::validation("The browser check arguments are invalid."))?;
    if object.keys().any(|key| key != "input") {
        return Err(AppError::validation(
            "The browser check probe takes only an input argument.",
        ));
    }
    let input: PstreamPlanInput = match args.get("input") {
        None | Some(Value::Null) => {
            return Err(AppError::validation("The input argument is required."));
        }
        Some(value) => serde_json::from_value(value.clone())
            .map_err(|_| AppError::validation("The input argument is invalid."))?,
    };
    let plan = state
        .extensions
        .plan_scoped(
            std::sync::Arc::clone(&state.pstream_proxy),
            scope,
            subject,
            input,
        )
        .await?;
    let source_name = source_name_from_label(&plan.license_label, &plan.source_name);
    let not_required = BrowserCheckProbe {
        handle: String::new(),
        required: false,
        source_name: source_name.clone(),
    };
    // A native row is fetched by mpv on the server without this store, and
    // a direct row is handed to the browser itself. Neither can use a
    // server side cookie, so neither is offered a handoff.
    let default_variant = plan
        .variants
        .iter()
        .find(|variant| variant.id == plan.default_variant_id)
        .or_else(|| plan.variants.first());
    if default_variant.is_some_and(|variant| variant.decoder == PlaybackDecoder::Native) {
        return Ok(not_required);
    }
    let Some(entry_id) = PstreamProxy::entry_id_from_same_origin_plan_url(&plan.url) else {
        return Ok(not_required);
    };
    let Some(probe) = state
        .pstream_proxy
        .probe_challenge_same_origin(scope.tenant_id, &entry_id, CHALLENGE_PROBE_TIMEOUT)
        .await
    else {
        return Ok(not_required);
    };
    if !probe.confirmed {
        return Ok(not_required);
    }
    let kind = if plan.kind == PlaybackKind::Hls {
        "hls"
    } else {
        "mp4"
    };
    let handle = state
        .browser_check
        .register(
            scope.tenant_id,
            probe.record.host(),
            &entry_id,
            probe.record.path(),
            &plan.source_page,
            kind,
        )
        .ok_or_else(|| AppError::validation("The browser check could not start."))?;
    Ok(BrowserCheckProbe {
        handle,
        required: true,
        source_name,
    })
}

/// Return the challenged page for this tenant's handle. The URL is computed
/// server side from the challenge host and path: no query, fragment or
/// credentials can ride along.
pub async fn browser_check_open(
    state: &AppState,
    scope: Scope,
    args: &Value,
) -> AppResult<BrowserCheckStatus> {
    let input: HandleArgs = strict_input(args)?;
    let handle = input.handle.trim().to_string();
    let flow = &state.browser_check;
    let cookies = state.pstream_proxy.cookies();
    let snapshot = flow
        .snapshot(scope.tenant_id, &handle)
        .ok_or_else(unknown_check)?;
    if snapshot.state != BrowserCheckState::Waiting {
        return Ok(snapshot.status());
    }
    if let Some(status) = flow.deadline(scope.tenant_id, &handle, Instant::now(), &cookies) {
        if status.state == BrowserCheckState::TimedOut {
            return Ok(status);
        }
    }
    validate_page_url(&snapshot)?;
    if !flow.mark_open(scope.tenant_id, &handle, Instant::now()) {
        return Ok(flow
            .status_for(scope.tenant_id, &handle)
            .unwrap_or_else(|| BrowserCheckStatus::for_state(BrowserCheckState::Waiting)));
    }
    Ok(BrowserCheckStatus {
        state: BrowserCheckState::Waiting,
        stream_url: None,
        kind: None,
        page_url: Some(snapshot.page_url),
    })
}

/// Poll one check. Without a cookie this only reports state (and the
/// deadline). With a cookie it stores the scoped header under the handle's
/// tenant and host, re-asks the upstream through the same-origin entry and
/// reports solved only after that verification succeeds. A failed
/// verification clears the cookie again and stays waiting.
pub async fn browser_check_poll(
    state: &AppState,
    scope: Scope,
    args: &Value,
) -> AppResult<BrowserCheckStatus> {
    let input: PollArgs = strict_input(args)?;
    let handle = input.handle.trim().to_string();
    let flow = &state.browser_check;
    let cookies = state.pstream_proxy.cookies();
    let snapshot = flow
        .snapshot(scope.tenant_id, &handle)
        .ok_or_else(unknown_check)?;
    if let Some(status) = flow.deadline(scope.tenant_id, &handle, Instant::now(), &cookies) {
        if status.state == BrowserCheckState::TimedOut {
            return Ok(status);
        }
    }
    if snapshot.state != BrowserCheckState::Waiting {
        return Ok(snapshot.status());
    }
    let Some(raw_cookie) = input.cookie else {
        return Ok(BrowserCheckStatus::for_state(BrowserCheckState::Waiting));
    };
    let header = scoped_cookie_header(&raw_cookie)?;
    flow.record_submission(scope.tenant_id, &handle, Instant::now())?;
    // The host comes from the stored handle, never from the request.
    if !cookies.insert_for_tenant(scope.tenant_id, &snapshot.host, header) {
        return Err(AppError::validation(
            "That cookie is not valid. Paste only the cf_clearance value.",
        ));
    }
    let verified = state
        .pstream_proxy
        .verify_same_origin_not_challenged(
            scope.tenant_id,
            &snapshot.entry_id,
            CHALLENGE_VERIFY_TIMEOUT,
        )
        .await;
    if !verified {
        cookies.clear_host_for_tenant(scope.tenant_id, &snapshot.host);
        return Ok(BrowserCheckStatus::for_state(BrowserCheckState::Waiting));
    }
    if let Some(status) = flow.deadline(scope.tenant_id, &handle, Instant::now(), &cookies) {
        if status.state == BrowserCheckState::TimedOut {
            return Ok(status);
        }
    }
    Ok(flow
        .mark_solved(scope.tenant_id, &handle)
        .unwrap_or_else(|| BrowserCheckStatus::for_state(BrowserCheckState::Waiting)))
}

/// Stop one check: clear this tenant's host cookie and close the flow.
pub async fn browser_check_cancel(
    state: &AppState,
    scope: Scope,
    args: &Value,
) -> AppResult<BrowserCheckStatus> {
    let input: HandleArgs = strict_input(args)?;
    let handle = input.handle.trim().to_string();
    let flow = &state.browser_check;
    let cookies = state.pstream_proxy.cookies();
    if flow.snapshot(scope.tenant_id, &handle).is_none() {
        return Err(unknown_check());
    }
    Ok(flow
        .cancel(scope.tenant_id, &handle, &cookies)
        .unwrap_or_else(|| BrowserCheckStatus::for_state(BrowserCheckState::Waiting)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTRY: &str = "0123456789abcdef";

    fn registered(tenant_id: i64) -> (BrowserCheckFlow, String) {
        let flow = BrowserCheckFlow::new();
        let handle = flow
            .register(
                tenant_id,
                "source.example.net",
                ENTRY,
                Some("/bulk/challenge"),
                "",
                "hls",
            )
            .expect("handle");
        (flow, handle)
    }

    #[test]
    fn handles_are_opaque_tenant_bound_and_unknown_ones_are_refused() {
        let (flow, handle) = registered(2);
        assert_eq!(handle.len(), 32);
        assert!(handle.chars().all(|c| c.is_ascii_hexdigit()));
        let snapshot = flow.snapshot(2, &handle).expect("snapshot");
        assert_eq!(
            snapshot.page_url,
            "https://source.example.net/bulk/challenge"
        );
        assert_eq!(snapshot.entry_id, ENTRY);
        assert!(flow.snapshot(3, &handle).is_none());
        assert!(flow.snapshot(2, "not-a-handle").is_none());
        assert!(flow.register(2, "../bad", ENTRY, None, "", "mp4").is_none());
        assert!(flow
            .register(2, "source.example.net", "short", None, "", "mp4")
            .is_none());
        assert!(flow
            .register(-1, "source.example.net", ENTRY, None, "", "mp4")
            .is_none());
    }

    #[test]
    fn cancel_and_timeout_clear_only_the_owning_tenants_cookie() {
        let (flow, handle) = registered(2);
        let cookies = ChallengeCookieStore::new();
        let host_url = reqwest::Url::parse("https://source.example.net/").expect("url");
        assert!(cookies.insert_for_tenant(
            2,
            "source.example.net",
            "cf_clearance=fake-value".to_string()
        ));
        assert!(cookies.insert_for_tenant(
            3,
            "source.example.net",
            "cf_clearance=other-value".to_string()
        ));
        // Another tenant cannot cancel the handle or touch its cookie.
        assert!(flow.cancel(3, &handle, &cookies).is_none());
        assert!(cookies.cookie_for_tenant_url(2, &host_url).is_some());
        let status = flow.cancel(2, &handle, &cookies).expect("status");
        assert_eq!(status.state, BrowserCheckState::Cancelled);
        assert!(cookies.cookie_for_tenant_url(2, &host_url).is_none());
        assert!(
            cookies.cookie_for_tenant_url(3, &host_url).is_some(),
            "the other tenant's cookie must survive"
        );

        let (flow, handle) = registered(2);
        let opened = Instant::now();
        assert!(!flow.mark_open(3, &handle, opened));
        assert!(flow.mark_open(2, &handle, opened));
        assert!(cookies.insert_for_tenant(
            2,
            "source.example.net",
            "cf_clearance=fake-value".to_string()
        ));
        let before = flow
            .deadline(
                2,
                &handle,
                opened + BROWSER_CHECK_TIMEOUT - Duration::from_secs(1),
                &cookies,
            )
            .expect("status");
        assert_eq!(before.state, BrowserCheckState::Waiting);
        assert!(cookies.cookie_for_tenant_url(2, &host_url).is_some());
        let after = flow
            .deadline(2, &handle, opened + BROWSER_CHECK_TIMEOUT, &cookies)
            .expect("status");
        assert_eq!(after.state, BrowserCheckState::TimedOut);
        assert!(cookies.cookie_for_tenant_url(2, &host_url).is_none());
    }

    #[test]
    fn solved_names_only_the_same_origin_entry() {
        let (flow, handle) = registered(2);
        let status = flow.mark_solved(2, &handle).expect("status");
        assert_eq!(status.state, BrowserCheckState::Solved);
        assert_eq!(
            status.stream_url.as_deref(),
            Some("/extension-stream/0123456789abcdef")
        );
        assert_eq!(status.kind.as_deref(), Some("hls"));
        assert!(status.page_url.is_none());
        let json = serde_json::to_string(&status).expect("json");
        assert!(!json.contains("cf_clearance"));
        assert!(!json.contains("source.example.net"));
        assert!(flow.mark_solved(3, &handle).is_none());
    }

    #[test]
    fn submissions_are_rate_limited_per_check() {
        let (flow, handle) = registered(2);
        let now = Instant::now();
        for _ in 0..MAX_SUBMISSIONS_PER_CHECK {
            flow.record_submission(2, &handle, now).expect("allowed");
        }
        let error = flow
            .record_submission(2, &handle, now)
            .expect_err("one too many");
        assert_eq!(error.code.as_str(), "VALIDATION");
        assert_eq!(error.retry_after_sec, Some(60));
        assert!(flow.record_submission(3, &handle, now).is_err());
    }

    #[test]
    fn scoped_cookie_header_accepts_a_bare_value_or_one_named_pair() {
        assert_eq!(
            scoped_cookie_header("good-value-123").expect("bare"),
            "cf_clearance=good-value-123"
        );
        assert_eq!(
            scoped_cookie_header("cf_clearance=good-value-123").expect("named"),
            "cf_clearance=good-value-123"
        );
        assert_eq!(
            scoped_cookie_header("  cf_clearance = good-value-123  ").expect("spaced"),
            "cf_clearance=good-value-123"
        );
        assert_eq!(
            scoped_cookie_header(&"v".repeat(MAX_COOKIE_VALUE_BYTES)).expect("at bound"),
            format!("cf_clearance={}", "v".repeat(MAX_COOKIE_VALUE_BYTES))
        );
    }

    #[test]
    fn scoped_cookie_header_refuses_everything_unscoped_without_echoing() {
        let sentinel = "COOKIE_SENTINEL_VALUE";
        for raw in [
            String::new(),
            "   ".to_string(),
            format!("cf_clearance={sentinel}; session=other"),
            format!("cf_clearance={sentinel}; cf_clearance=again"),
            format!("bad{sentinel}\r\ncookie"),
            format!("cf_clearance={sentinel} with space"),
            "v".repeat(MAX_COOKIE_VALUE_BYTES + 1),
            format!("cf_clearance={sentinel};"),
            format!(";cf_clearance={sentinel}"),
        ] {
            let error = scoped_cookie_header(&raw).expect_err("must be refused");
            assert_eq!(error.code.as_str(), "VALIDATION", "{raw}");
            let text = format!(
                "{} {}",
                error.message,
                serde_json::to_string(&error).expect("json")
            );
            assert!(
                !text.contains(sentinel),
                "the refusal echoed the cookie: {text}"
            );
        }
    }

    #[test]
    fn popup_page_keeps_the_challenged_path_on_the_same_host() {
        assert_eq!(
            popup_page(
                "source.example.net",
                Some("/bulk/challenge"),
                "https://other.example.net/watch?token=secret"
            ),
            "https://source.example.net/bulk/challenge"
        );
        assert_eq!(
            popup_page(
                "source.example.net",
                None,
                "https://source.example.net/bulk?u=secret#fragment"
            ),
            "https://source.example.net/bulk"
        );
        assert_eq!(
            popup_page("source.example.net", None, ""),
            "https://source.example.net/"
        );
    }

    #[test]
    fn popup_page_refuses_a_foreign_or_unsafe_page() {
        for source_page in [
            "https://other.example.net/bulk",
            "http://source.example.net/bulk",
            "https://source.example.net:8443/bulk",
            "https://user:secret@source.example.net/bulk",
            "https://source.example.net/a%2fb",
            "https://source.example.net/%2e%2e/admin",
            "javascript:alert(1)",
        ] {
            assert_eq!(
                popup_page("source.example.net", None, source_page),
                "https://source.example.net/",
                "{source_page}"
            );
        }
        for path in [
            "/a%2fb",
            "/%2e%2e/admin",
            "/a/../b",
            "/bulk?token=secret",
            "/bulk#fragment",
            "https://evil.example.net/bulk",
            "",
        ] {
            assert_eq!(
                popup_page("source.example.net", Some(path), ""),
                "https://source.example.net/",
                "{path}"
            );
        }
    }

    #[test]
    fn validate_page_url_rejects_query_credentials_and_foreign_hosts() {
        let snapshot = BrowserCheckSnapshot {
            host: "source.example.net".to_string(),
            page_url: "https://source.example.net/bulk".to_string(),
            entry_id: ENTRY.to_string(),
            kind: "hls".to_string(),
            state: BrowserCheckState::Waiting,
        };
        assert!(validate_page_url(&snapshot).is_ok());
        for page_url in [
            "https://source.example.net/bulk?token=secret",
            "https://source.example.net/bulk#fragment",
            "https://user:secret@source.example.net/bulk",
            "https://source.example.net:8443/bulk",
            "https://other.example.net/bulk",
            "http://source.example.net/bulk",
        ] {
            let bad = BrowserCheckSnapshot {
                page_url: page_url.to_string(),
                ..snapshot.clone()
            };
            let error = validate_page_url(&bad).expect_err("must be refused");
            assert_eq!(error.code.as_str(), "EXT_DENIED", "{page_url}");
        }
    }
}
