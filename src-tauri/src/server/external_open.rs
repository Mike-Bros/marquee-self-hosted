// External-open command dispatch for POST /api/invoke.
//
// This adapts the three desktop open commands (extension_open,
// player_source_open and offer_open) to the self-hosted server. The desktop
// commands open the resolved URL in the OS browser through the Tauri opener
// and return the same result DTOs. Here the server opens nothing itself:
// each handler revalidates the URL in Rust and returns it, and the frontend
// opens it with window.open only in web mode. The desktop Tauri path and
// the copied core builders are unchanged.
//
// - Identity and tenant come from the verified Remote-User subject, resolved
//   to a Scope by dispatch before any handler here runs. No handler reads a
//   tenant, user or subject from the request body, and every argument shape
//   refuses unknown fields at the top level and inside the nested input.
// - extension_open never accepts a URL from the page. The page sends the
//   extension id, the title ids and the index of one embeds row, and Rust
//   re-runs pstream.resolve in the caller's tenant and picks the row (see
//   ExtensionService::open_link_scoped).
// - player_source_open resolves the built-in source page by title id only,
//   through the same copied core builder the desktop command uses.
// - offer_open mirrors the desktop choice between a provided link, a stored
//   link, the TMDB watch page and a provider search page, with the region
//   read from the caller's scoped settings. It returns the offer page for
//   the browser and never embeds or plays it.
// - Every returned URL must be https, carry no userinfo and carry no
//   token-named query or fragment parameter, including forms hidden behind
//   percent-encoded separators. No URL, header or token is logged: logs
//   carry a host or a provider slug only.

use serde::Deserialize;
use serde_json::{json, Value};

use crate::availability::{choose_offer_link, provider_link, tmdb_watch_url, OfferLinkKind};
use crate::db::catalog;
use crate::db::scoped::{self, Scope};
use crate::domain::OfferOpenResult;
use crate::error::{AppError, AppResult};
use crate::ext::pstream::{validate_plan_input, PstreamPlanInput};
use crate::ext::service::ExtensionOpenResult;
use crate::player::PlaybackSourceLink;
use crate::state::AppState;

fn strict_input<T>(args: &Value) -> AppResult<T>
where
    T: serde::de::DeserializeOwned,
{
    serde_json::from_value(args.clone()).map_err(|_| {
        AppError::validation(
            "The external open arguments are invalid. Only the documented fields are accepted.",
        )
    })
}

/// Scrub a core-built error so no upstream address rides the envelope. The
/// messages this module builds never carry a URL; this guards the rest.
fn scrub_external_url(error: AppError) -> AppError {
    let mut error = error;
    error.external_url = None;
    error
}

/// The last token-free check before a URL leaves for the browser. The core
/// builders already enforce https, the host allowlists and no userinfo for
/// their own links; this adds the shared scheme, userinfo and token rules
/// so no path can return a credential-bearing URL by accident.
fn validate_browser_open_url(raw: &str) -> AppResult<reqwest::Url> {
    let url = reqwest::Url::parse(raw.trim())
        .map_err(|_| AppError::offer_url_rejected("That link is not a valid web address."))?;
    if url.scheme() != "https" {
        return Err(AppError::offer_url_rejected(
            "Marquee only opens https links.",
        ));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(AppError::offer_url_rejected(
            "Links with embedded sign-in details are not allowed.",
        ));
    }
    if url.host_str().is_none() {
        return Err(AppError::offer_url_rejected("That link has no web host."));
    }
    if crate::ext::net::url_has_token_param(&url) {
        return Err(AppError::offer_url_rejected(
            "That link carries a token and was not opened.",
        ));
    }
    Ok(url)
}

fn display_host(url: &reqwest::Url) -> String {
    url.host_str().unwrap_or("unknown-host").to_string()
}

/// extension_open takes one nested input of ids, indices and page numbers.
/// A URL, header, token, local path or tenant field has no documented field
/// to ride in, at either level.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ExtensionOpenArgs {
    input: ExtensionOpenInput,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ExtensionOpenInput {
    extension_id: String,
    tmdb_id: i64,
    #[serde(rename = "type")]
    media_type: String,
    #[serde(default)]
    season: Option<i64>,
    #[serde(default)]
    episode: Option<i64>,
    #[serde(default)]
    imdb_id: Option<String>,
    embed_index: i64,
}

pub async fn extension_open(
    state: &AppState,
    scope: Scope,
    args: &Value,
) -> AppResult<ExtensionOpenResult> {
    let input: ExtensionOpenArgs = strict_input(args)?;
    let input = input.input;
    // Reuse the plan input validation so the id shape, the title parts and
    // the index range answer exactly as they do for extension_plan.
    let plan_input = PstreamPlanInput {
        extension_id: input.extension_id,
        tmdb_id: input.tmdb_id,
        media_type: input.media_type,
        season: input.season,
        episode: input.episode,
        stream_index: None,
        embed_index: Some(input.embed_index),
        start_position_sec: None,
    };
    let keys = validate_plan_input(&plan_input)?;
    let embed_index = keys
        .embed_index
        .ok_or_else(|| AppError::validation("A source link index is required."))?;
    let imdb_id = input
        .imdb_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty() && value.len() <= 64);
    let mut resolve_args = json!({
        "tmdbId": plan_input.tmdb_id,
        "type": keys.media_type,
    });
    if keys.media_type == "series" {
        resolve_args["season"] = json!(keys.season);
        resolve_args["episode"] = json!(keys.episode);
    }
    if let Some(imdb_id) = imdb_id {
        resolve_args["imdbId"] = json!(imdb_id);
    }
    let opened = state
        .extensions
        .open_link_scoped(scope, keys.extension_id.clone(), embed_index, resolve_args)
        .await
        .map_err(scrub_external_url)?;
    tracing::info!(
        extension_id = %keys.extension_id,
        host = %opened.display_host,
        "prepared a source link for the browser"
    );
    Ok(opened)
}

/// player_source_open takes a title id only. No URL crosses the bridge in.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PlayerSourceOpenArgs {
    title_id: String,
}

pub async fn player_source_open(
    _state: &AppState,
    _scope: Scope,
    args: &Value,
) -> AppResult<PlaybackSourceLink> {
    let input: PlayerSourceOpenArgs = strict_input(args)?;
    let title_id = input.title_id.trim();
    if title_id.is_empty() {
        return Err(AppError::validation(
            "A title id is required to open a source page.",
        ));
    }
    let link = crate::player::source_page_for_title(title_id).map_err(scrub_external_url)?;
    let url = validate_browser_open_url(&link.url)
        .map_err(|_| AppError::playback_rejected("The source page is not a valid URL."))?;
    let display_host = display_host(&url);
    tracing::info!(host = %display_host, "prepared a built-in source page for the browser");
    Ok(PlaybackSourceLink {
        url: url.as_str().to_string(),
        display_host,
    })
}

/// offer_open takes one nested input mirroring the desktop OfferOpenInput,
/// with unknown fields refused at both levels.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct OfferOpenArgs {
    input: OfferOpenInputWeb,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct OfferOpenInputWeb {
    title_id: String,
    provider_id: String,
    #[serde(default)]
    offer_link: Option<String>,
    #[serde(default)]
    kind: Option<String>,
}

pub async fn offer_open(
    state: &AppState,
    scope: Scope,
    args: &Value,
) -> AppResult<OfferOpenResult> {
    let input: OfferOpenArgs = strict_input(args)?;
    let input = input.input;
    let kind = OfferLinkKind::parse(input.kind.as_deref())?;
    let provider = provider_link(input.provider_id.trim()).ok_or_else(|| {
        AppError::offer_unavailable("Marquee has no verified browser link for this provider yet.")
    })?;

    let settings = state
        .db
        .run(move |conn| scoped::settings_get(conn, scope))
        .await?;
    let region = settings.region.clone();

    let title_id = state
        .db
        .run({
            let id = input.title_id.clone();
            move |conn| catalog::find_title_id(conn, &id)
        })
        .await?;

    let provided_link = input
        .offer_link
        .as_deref()
        .map(str::trim)
        .filter(|link| !link.is_empty());

    let (title, stored_link, tmdb_watch) = match title_id {
        Some(title_id) => {
            state
                .db
                .run(move |conn| {
                    let title = catalog::title_display_name(conn, title_id)?;
                    let stored =
                        catalog::stored_offer_link(conn, title_id, provider.slug, &region)?;
                    let tmdb_watch = catalog::tmdb_ref_for_title(conn, title_id)?
                        .map(|(kind, id)| tmdb_watch_url(&region, &kind, id))
                        .transpose()?;
                    Ok((title, stored, tmdb_watch))
                })
                .await?
        }
        None if provided_link.is_some() => (String::new(), None, None),
        None => {
            return Err(AppError::not_found(
                "That title is not in the local catalogue yet.",
            ))
        }
    };

    let resolved = choose_offer_link(
        provider,
        &title,
        &settings.region,
        provided_link,
        stored_link.as_deref(),
        tmdb_watch.as_deref(),
        kind,
    )
    .map_err(scrub_external_url)?;
    let url = validate_browser_open_url(&resolved.url).map_err(scrub_external_url)?;
    tracing::info!(
        provider = provider.slug,
        kind = resolved.kind.as_str(),
        host = %resolved.display_host,
        "prepared an offer link for the browser"
    );
    Ok(OfferOpenResult {
        url: url.as_str().to_string(),
        display_host: resolved.display_host,
        provider: provider.slug.to_string(),
        provider_name: resolved.provider_name.to_string(),
        kind: resolved.kind.as_str().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    #[test]
    fn browser_open_url_refuses_tokens_userinfo_and_unsafe_schemes() {
        let secret = "token-value-that-must-not-leak";
        for raw in [
            format!("https://www.netflix.com/search?q=x&token={secret}"),
            format!("https://www.netflix.com/search?q=x#access_token={secret}"),
            format!("https://www.netflix.com/search?q=x%26token%3D{secret}"),
            format!("https://www.netflix.com/search?q=x&token%3D{secret}"),
            format!("https://user:{secret}@www.netflix.com/search?q=x"),
            "http://www.netflix.com/search?q=x".to_string(),
            "javascript:alert(1)".to_string(),
            "data:text/html,hello".to_string(),
            "file:///etc/passwd".to_string(),
        ] {
            let error = validate_browser_open_url(&raw).expect_err("refused");
            assert_eq!(error.code, ErrorCode::OfferUrlRejected, "{raw}");
            assert!(
                !error.message.contains(secret),
                "the refusal must not echo a secret: {raw}"
            );
        }
        let good = validate_browser_open_url("https://www.netflix.com/search?q=Fight+Club")
            .expect("clean search link");
        assert_eq!(good.host_str(), Some("www.netflix.com"));
    }

    #[test]
    fn result_shapes_match_the_desktop_dtos() {
        // The desktop Tauri commands return these exact DTOs. The web
        // surface returns the same shapes; only the opener differs.
        let extension = serde_json::to_value(ExtensionOpenResult {
            url: "https://media.example.com/watch".to_string(),
            display_host: "media.example.com".to_string(),
        })
        .expect("extension result");
        let mut keys: Vec<&str> = extension
            .as_object()
            .expect("object")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, ["displayHost", "url"]);

        let source = serde_json::to_value(PlaybackSourceLink {
            url: "https://archive.org/details/x".to_string(),
            display_host: "archive.org".to_string(),
        })
        .expect("source result");
        let mut keys: Vec<&str> = source
            .as_object()
            .expect("object")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, ["displayHost", "url"]);

        let offer = serde_json::to_value(OfferOpenResult {
            url: "https://www.netflix.com/search?q=x".to_string(),
            display_host: "www.netflix.com".to_string(),
            provider: "netflix".to_string(),
            provider_name: "Netflix".to_string(),
            kind: "search".to_string(),
        })
        .expect("offer result");
        let mut keys: Vec<&str> = offer
            .as_object()
            .expect("object")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            ["displayHost", "kind", "provider", "providerName", "url"]
        );
    }
}
