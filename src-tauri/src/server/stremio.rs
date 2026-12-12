// Stremio addon command dispatch for POST /api/invoke.
//
// This adapts the nine desktop Stremio addon commands
// (marquee/src-tauri/src/commands/stremio.rs) to the self-hosted server. The
// copied manifest validation, stream mapping and progress rules are reused
// unchanged in the service core. The differences are the web edges only:
//
// - Identity and tenant come from the verified Remote-User subject, resolved
//   to a Scope by dispatch before any handler here runs. No handler reads a
//   tenant, user or subject from the request body, and every argument shape
//   refuses unknown fields at the top level and inside the nested input.
// - Addon rows are read and written through db::scoped with the caller's
//   tenant bound in the same statement. A cross-tenant addon id answers
//   exactly like an unknown one.
// - The manifest URL and manifest document live only in the encrypted
//   secret store under APP_SECRET_KEY, keyed by tenant and addon id. The
//   addon row keeps a digest placeholder, and addon info returned to the
//   browser carries no manifest address at all.
// - Stream and subtitle URLs in answers are authenticated same-origin proxy
//   paths (/extension-stream/{id}) owned by the caller's tenant. The
//   upstream address and any signed query stay on the server, and a plan's
//   source page is cleared for the same reason.
// - External opens return a validated token-free URL for the browser to
//   open. The server opens nothing itself; there is no desktop opener here.

use serde::Deserialize;
use serde_json::Value;

use crate::db::scoped::Scope;
use crate::domain::ProgressSummary;
use crate::error::{AppError, AppResult};
use crate::player::PlaybackPlan;
use crate::state::AppState;
use crate::stremio::service::{
    StremioAddonHealth, StremioAddonInfo, StremioOpenResult, StremioPlanInput,
    StremioProgressInput, StremioStreamsInput, StremioStreamsResult,
};

fn strict_input<T>(args: &Value) -> AppResult<T>
where
    T: serde::de::DeserializeOwned,
{
    serde_json::from_value(args.clone()).map_err(|_| {
        AppError::validation(
            "The Stremio arguments are invalid. Only the documented fields are accepted.",
        )
    })
}

/// Scrub a service-built error so no upstream address rides the envelope.
fn scrub_external_url(error: AppError) -> AppError {
    let mut error = error;
    error.external_url = None;
    error
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StremioAddArgs {
    manifest_url: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EmptyArgs {}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StremioAddonIdArgs {
    addon_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StremioToggleArgs {
    addon_id: String,
    enabled: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StremioStreamsArgs {
    input: StremioStreamsInput,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StremioPlanArgs {
    input: StremioPlanInput,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StremioProgressArgs {
    input: StremioProgressInput,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StremioOpenArgs {
    addon_id: String,
    external_url: String,
}

pub async fn stremio_addon_add(
    state: &AppState,
    scope: Scope,
    args: &Value,
) -> AppResult<StremioAddonInfo> {
    let input: StremioAddArgs = strict_input(args)?;
    state.stremio.add_scoped(scope, input.manifest_url).await
}

pub async fn stremio_addon_list(
    state: &AppState,
    scope: Scope,
    args: &Value,
) -> AppResult<Vec<StremioAddonInfo>> {
    let _: EmptyArgs = strict_input(args)?;
    state.stremio.list_scoped(scope).await
}

pub async fn stremio_addon_remove(state: &AppState, scope: Scope, args: &Value) -> AppResult<()> {
    let input: StremioAddonIdArgs = strict_input(args)?;
    state.stremio.remove_scoped(scope, input.addon_id).await
}

pub async fn stremio_addon_toggle(
    state: &AppState,
    scope: Scope,
    args: &Value,
) -> AppResult<StremioAddonInfo> {
    let input: StremioToggleArgs = strict_input(args)?;
    state
        .stremio
        .toggle_scoped(scope, input.addon_id, input.enabled)
        .await
}

pub async fn stremio_addon_streams(
    state: &AppState,
    scope: Scope,
    args: &Value,
) -> AppResult<StremioStreamsResult> {
    let input: StremioStreamsArgs = strict_input(args)?;
    state
        .stremio
        .streams_scoped(scope, &state.pstream_proxy, input.input)
        .await
        .map_err(scrub_external_url)
}

pub async fn stremio_addon_health(
    state: &AppState,
    scope: Scope,
    args: &Value,
) -> AppResult<StremioAddonHealth> {
    let input: StremioAddonIdArgs = strict_input(args)?;
    state.stremio.health_scoped(scope, input.addon_id).await
}

pub async fn stremio_addon_open(
    state: &AppState,
    scope: Scope,
    args: &Value,
) -> AppResult<StremioOpenResult> {
    let input: StremioOpenArgs = strict_input(args)?;
    state
        .stremio
        .open_scoped(scope, input.addon_id, input.external_url)
        .await
}

pub async fn stremio_addon_plan(
    state: &AppState,
    scope: Scope,
    args: &Value,
) -> AppResult<PlaybackPlan> {
    let input: StremioPlanArgs = strict_input(args)?;
    state
        .stremio
        .plan_scoped(scope, &state.pstream_proxy, input.input)
        .await
        .map_err(scrub_external_url)
}

pub async fn stremio_addon_progress_set(
    state: &AppState,
    scope: Scope,
    args: &Value,
) -> AppResult<ProgressSummary> {
    let input: StremioProgressArgs = strict_input(args)?;
    state.stremio.progress_scoped(scope, input.input).await
}
