// Command dispatch for POST /api/invoke. The headless server implements the
// bootstrap, settings and library read commands against the copied core. Every
// other command name returns the structured NOT_IMPLEMENTED error so callers
// can tell an unimplemented route from a failure.
//
// Identity comes only from the Remote-User subject that the front proxy
// middleware verified. It is resolved to one user and tenant before any
// command runs, and all user-owned data access goes through db::scoped.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::db::catalog;
use crate::db::scoped::{self, Scope};
use crate::db::settings::{AppSettings, SettingsPatch};
use crate::domain::{
    summary_from_row, Bootstrap, ContinueListInput, HistoryListInput, LibraryListInput,
    MediaServerSummary, SourceState,
};
use crate::error::{AppError, AppResult};
use crate::state::AppState;

#[derive(Debug, Clone, Deserialize)]
pub struct InvokeRequest {
    pub command: String,
    #[serde(default)]
    pub args: Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub platform: &'static str,
    pub arch: &'static str,
    pub demo: bool,
    pub schema_version: i64,
    pub tmdb_key_present: bool,
}

pub async fn dispatch(state: &AppState, subject: &str, request: InvokeRequest) -> AppResult<Value> {
    let args = normalize_args(request.args);
    let subject = subject.to_string();
    let scope: Scope = state
        .db
        .run(move |conn| scoped::resolve_or_claim(conn, &subject))
        .await?;
    match request.command.as_str() {
        "app_info" => to_value(app_info(state)),
        "bootstrap" => to_value(bootstrap(state, scope).await?),
        "settings_get" => to_value(settings_get(state, scope).await?),
        "settings_update" => to_value(settings_update(state, scope, &args).await?),
        "library_list" => to_value(library_list(state, scope, &args).await?),
        "continue_list" => to_value(continue_list(state, scope, &args).await?),
        "history_list" => to_value(history_list(state, scope, &args).await?),
        _ => Err(AppError::not_implemented()),
    }
}

fn normalize_args(args: Value) -> Value {
    match args {
        Value::Null => Value::Object(serde_json::Map::new()),
        other => other,
    }
}

fn to_value<T: Serialize>(value: T) -> AppResult<Value> {
    serde_json::to_value(value).map_err(AppError::from)
}

fn optional_input<T>(args: &Value, key: &str) -> AppResult<Option<T>>
where
    T: serde::de::DeserializeOwned,
{
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => serde_json::from_value(value.clone())
            .map_err(|_| AppError::validation(format!("The {key} argument is invalid."))),
    }
}

fn app_info(state: &AppState) -> AppInfo {
    AppInfo {
        name: "Marquee Self-Hosted",
        version: state.version,
        platform: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        demo: state.demo_mode(),
        schema_version: state.db.schema_version(),
        tmdb_key_present: state.tmdb.has_key(),
    }
}

async fn list_summaries(state: &AppState, scope: Scope) -> AppResult<Vec<MediaServerSummary>> {
    let rows = state
        .db
        .run(move |conn| scoped::list_media_servers(conn, scope))
        .await?;
    tokio::task::spawn_blocking(move || rows.into_iter().map(summary_from_row).collect())
        .await
        .map_err(|_| AppError::internal("The media server list worker stopped unexpectedly."))
}

async fn bootstrap(state: &AppState, scope: Scope) -> AppResult<Bootstrap> {
    let settings = state
        .db
        .run(move |conn| scoped::settings_get(conn, scope))
        .await?;
    let subscribed = settings.subscribed_providers.clone();
    let providers = state
        .db
        .run(move |conn| catalog::providers_list(conn, &subscribed))
        .await?;
    let media_servers = list_summaries(state, scope).await?;

    Ok(Bootstrap {
        app_version: state.version.to_string(),
        schema_version: state.db.schema_version(),
        demo_mode: state.demo_mode(),
        region: settings.region.clone(),
        language: settings.language.clone(),
        theme: settings.theme.clone(),
        onboarding_complete: settings.onboarding_complete,
        sources: SourceState {
            tmdb_enabled: state.tmdb.has_key(),
            subscribed_providers: settings.subscribed_providers.clone(),
            local_servers: settings.local_servers.clone(),
        },
        tmdb_key_present: state.tmdb.has_key(),
        tmdb_key_kind: state.key_kind().as_str().to_string(),
        settings,
        providers,
        media_servers,
    })
}

async fn settings_get(state: &AppState, scope: Scope) -> AppResult<AppSettings> {
    state
        .db
        .run(move |conn| scoped::settings_get(conn, scope))
        .await
}

async fn settings_update(state: &AppState, scope: Scope, args: &Value) -> AppResult<AppSettings> {
    let patch: SettingsPatch = match args.get("patch") {
        Some(Value::Null) | None => {
            return Err(AppError::validation("A settings patch is required."));
        }
        Some(value) => serde_json::from_value(value.clone())
            .map_err(|_| AppError::validation("The patch argument is invalid."))?,
    };
    state
        .db
        .run(move |conn| {
            let mut current = scoped::settings_get(conn, scope)?;
            current.apply(patch)?;
            scoped::settings_save(conn, scope, &current)?;
            Ok(current)
        })
        .await
}

async fn library_list(
    state: &AppState,
    scope: Scope,
    args: &Value,
) -> AppResult<Vec<crate::domain::LibraryEntryDto>> {
    let settings = state
        .db
        .run(move |conn| scoped::settings_get(conn, scope))
        .await?;
    let input: Option<LibraryListInput> = optional_input(args, "input")?;
    state
        .db
        .run(move |conn| scoped::library_list(conn, scope, &settings, input.unwrap_or_default()))
        .await
}

async fn continue_list(
    state: &AppState,
    scope: Scope,
    args: &Value,
) -> AppResult<Vec<crate::domain::ContinueEntryDto>> {
    let settings = state
        .db
        .run(move |conn| scoped::settings_get(conn, scope))
        .await?;
    let input: Option<ContinueListInput> = optional_input(args, "input")?;
    state
        .db
        .run(move |conn| scoped::continue_list(conn, scope, &settings, input.unwrap_or_default()))
        .await
}

async fn history_list(
    state: &AppState,
    scope: Scope,
    args: &Value,
) -> AppResult<Vec<crate::domain::HistoryEntryDto>> {
    let settings = state
        .db
        .run(move |conn| scoped::settings_get(conn, scope))
        .await?;
    let input: Option<HistoryListInput> = optional_input(args, "input")?;
    state
        .db
        .run(move |conn| scoped::history_list(conn, scope, &settings, input.unwrap_or_default()))
        .await
}
