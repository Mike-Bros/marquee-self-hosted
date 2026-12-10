// Command dispatch for POST /api/invoke. The headless server implements the
// bootstrap, settings and library read commands against the copied core. Every
// other command name returns the structured NOT_IMPLEMENTED error so callers
// can tell an unimplemented route from a failure.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::db::catalog;
use crate::db::library;
use crate::db::media;
use crate::db::settings::{self, AppSettings, SettingsPatch};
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

pub async fn dispatch(state: &AppState, request: InvokeRequest) -> AppResult<Value> {
    let args = normalize_args(request.args);
    match request.command.as_str() {
        "app_info" => to_value(app_info(state)),
        "bootstrap" => to_value(bootstrap(state).await?),
        "settings_get" => to_value(settings_get(state).await?),
        "settings_update" => to_value(settings_update(state, &args).await?),
        "library_list" => to_value(library_list(state, &args).await?),
        "continue_list" => to_value(continue_list(state, &args).await?),
        "history_list" => to_value(history_list(state, &args).await?),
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

async fn list_summaries(state: &AppState) -> AppResult<Vec<MediaServerSummary>> {
    let rows = state.db.run(|conn| media::list_servers(conn)).await?;
    tokio::task::spawn_blocking(move || rows.into_iter().map(summary_from_row).collect())
        .await
        .map_err(|_| AppError::internal("The media server list worker stopped unexpectedly."))
}

async fn bootstrap(state: &AppState) -> AppResult<Bootstrap> {
    let settings = state.db.run(|conn| settings::load(conn)).await?;
    let subscribed = settings.subscribed_providers.clone();
    let providers = state
        .db
        .run(move |conn| catalog::providers_list(conn, &subscribed))
        .await?;
    let media_servers = list_summaries(state).await?;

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

async fn settings_get(state: &AppState) -> AppResult<AppSettings> {
    state.db.run(|conn| settings::load(conn)).await
}

async fn settings_update(state: &AppState, args: &Value) -> AppResult<AppSettings> {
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
            let mut current = settings::load(conn)?;
            current.apply(patch)?;
            settings::save(conn, &current)?;
            Ok(current)
        })
        .await
}

async fn library_list(
    state: &AppState,
    args: &Value,
) -> AppResult<Vec<crate::domain::LibraryEntryDto>> {
    let settings = state.db.run(|conn| settings::load(conn)).await?;
    let input: Option<LibraryListInput> = optional_input(args, "input")?;
    state
        .db
        .run(move |conn| library::library_list(conn, &settings, input.unwrap_or_default()))
        .await
}

async fn continue_list(
    state: &AppState,
    args: &Value,
) -> AppResult<Vec<crate::domain::ContinueEntryDto>> {
    let settings = state.db.run(|conn| settings::load(conn)).await?;
    let input: Option<ContinueListInput> = optional_input(args, "input")?;
    state
        .db
        .run(move |conn| library::continue_list(conn, &settings, input.unwrap_or_default()))
        .await
}

async fn history_list(
    state: &AppState,
    args: &Value,
) -> AppResult<Vec<crate::domain::HistoryEntryDto>> {
    let settings = state.db.run(|conn| settings::load(conn)).await?;
    let input: Option<HistoryListInput> = optional_input(args, "input")?;
    state
        .db
        .run(move |conn| library::history_list(conn, &settings, input.unwrap_or_default()))
        .await
}
