use serde::Deserialize;

use crate::error::{AppError, AppResult};
use crate::ext::MAX_EPISODE_NUMBER;

/// The WebView names ids and indices only. `deny_unknown_fields` is the
/// boundary rule: a URL, header, token or path in the body is a validation
/// error, not a field that is silently ignored.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PstreamPlanInput {
    pub extension_id: String,
    pub tmdb_id: i64,
    #[serde(rename = "type")]
    pub media_type: String,
    #[serde(default)]
    pub season: Option<i64>,
    #[serde(default)]
    pub episode: Option<i64>,
    #[serde(default)]
    pub stream_index: Option<i64>,
    /// Which `embeds` row from `pstream.resolve` to resolve through
    /// `pstream.embed`. The WebView sends an index, never a URL: Rust reloads
    /// the resolve result and picks the URL itself.
    #[serde(default)]
    pub embed_index: Option<i64>,
    #[serde(default)]
    pub start_position_sec: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PstreamProgressInput {
    pub extension_id: String,
    pub tmdb_id: i64,
    #[serde(rename = "type")]
    pub media_type: String,
    #[serde(default)]
    pub season: Option<i64>,
    #[serde(default)]
    pub episode: Option<i64>,
    pub event: String,
    pub position_sec: i64,
    pub duration_sec: i64,
    #[serde(default)]
    pub paused: bool,
}

/// What one `extension_plan` call resolved to, before any package runs.
#[derive(Debug)]
pub struct PlanKeys {
    pub extension_id: String,
    pub media_type: String,
    pub season: i64,
    pub episode: i64,
    pub stream_index: usize,
    pub embed_index: Option<usize>,
    pub start_position_sec: Option<i64>,
}

pub fn validate_plan_input(input: &PstreamPlanInput) -> AppResult<PlanKeys> {
    let extension_id = input.extension_id.trim().to_string();
    // Same shape a manifest id has: lowercase DNS-like text. A URL, a file
    // path or a token can never stand in for an extension id.
    if !valid_extension_id(&extension_id) {
        return Err(AppError::validation("That extension id is not valid."));
    }
    let (media_type, season, episode) = validate_title_parts(
        input.tmdb_id,
        &input.media_type,
        input.season,
        input.episode,
    )?;
    let stream_index = input.stream_index.unwrap_or(0);
    if !(0..=200).contains(&stream_index) {
        return Err(AppError::validation("That stream index is not valid."));
    }
    let embed_index = match input.embed_index {
        None => None,
        Some(value) => {
            if !(0..=64).contains(&value) {
                return Err(AppError::validation("That source link index is not valid."));
            }
            Some(value as usize)
        }
    };
    let start_position_sec = input
        .start_position_sec
        .map(|value| value.clamp(0, 100 * 60 * 60));
    Ok(PlanKeys {
        extension_id,
        media_type,
        season,
        episode,
        stream_index: stream_index as usize,
        embed_index,
        start_position_sec,
    })
}

pub fn validate_progress_input(
    input: &PstreamProgressInput,
) -> AppResult<(String, String, i64, i64)> {
    let extension_id = input.extension_id.trim().to_string();
    if extension_id.is_empty() || extension_id.len() > 128 {
        return Err(AppError::validation("That extension id is not valid."));
    }
    let event = input.event.trim();
    if event != "playing" && event != "progress" && event != "stopped" {
        return Err(AppError::validation(
            "The playback event must be playing, progress or stopped.",
        ));
    }
    let (_, _, season, episode) = validate_title_parts_full(
        input.tmdb_id,
        &input.media_type,
        input.season,
        input.episode,
    )?;
    Ok((extension_id, event.to_string(), season, episode))
}

fn validate_title_parts(
    tmdb_id: i64,
    media_type: &str,
    season: Option<i64>,
    episode: Option<i64>,
) -> AppResult<(String, i64, i64)> {
    let (_, media_type, season, episode) =
        validate_title_parts_full(tmdb_id, media_type, season, episode)?;
    Ok((media_type, season, episode))
}

fn validate_title_parts_full(
    tmdb_id: i64,
    media_type: &str,
    season: Option<i64>,
    episode: Option<i64>,
) -> AppResult<(i64, String, i64, i64)> {
    if tmdb_id <= 0 || tmdb_id > 100_000_000 {
        return Err(AppError::validation("A TMDB id is required."));
    }
    let media_type = media_type.trim();
    if media_type != "movie" && media_type != "series" {
        return Err(AppError::validation(
            "A type of movie or series is required.",
        ));
    }
    if media_type == "movie" {
        if let Some(s) = season {
            if s != 0 {
                return Err(AppError::validation("A film takes no season."));
            }
        }
        if let Some(e) = episode {
            if e != 0 {
                return Err(AppError::validation("A film takes no episode."));
            }
        }
        return Ok((tmdb_id, "movie".to_string(), 0, 0));
    }
    let s = season.ok_or_else(|| AppError::validation("A series needs a season number."))?;
    let e = episode.ok_or_else(|| AppError::validation("A series needs an episode number."))?;
    if !(0..=99).contains(&s) {
        return Err(AppError::validation("A season must be 0 to 99."));
    }
    if !(1..=MAX_EPISODE_NUMBER).contains(&e) {
        return Err(AppError::validation(format!(
            "An episode must be 1 to {MAX_EPISODE_NUMBER}."
        )));
    }
    Ok((tmdb_id, "series".to_string(), s, e))
}

pub fn tmdb_kind_for(media_type: &str) -> &'static str {
    if media_type == "series" {
        "tv"
    } else {
        "movie"
    }
}

/// The manifest id rule, reused here: a plan may only name an installed
/// package by its ordinary id. No scheme, slash, whitespace or control byte.
pub(crate) fn valid_extension_id(id: &str) -> bool {
    id.len() >= 3
        && id.len() <= 128
        && id.contains('.')
        && !id.contains("..")
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-' | '_'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_input_rejects_bad_ids() {
        let bad = PstreamPlanInput {
            extension_id: "".to_string(),
            tmdb_id: 0,
            media_type: "clip".to_string(),
            season: None,
            episode: None,
            stream_index: None,
            embed_index: None,
            start_position_sec: None,
        };
        assert!(validate_plan_input(&bad).is_err());
    }

    #[test]
    fn plan_input_accepts_film_and_series() {
        let film = PstreamPlanInput {
            extension_id: "app.marquee.test".to_string(),
            tmdb_id: 550,
            media_type: "movie".to_string(),
            season: None,
            episode: None,
            stream_index: Some(0),
            embed_index: None,
            start_position_sec: None,
        };
        let PlanKeys {
            extension_id: id,
            media_type: kind,
            season,
            episode,
            stream_index: index,
            embed_index: embed,
            ..
        } = validate_plan_input(&film).expect("film");
        assert_eq!(id, "app.marquee.test");
        assert_eq!(kind, "movie");
        assert_eq!(season, 0);
        assert_eq!(episode, 0);
        assert_eq!(index, 0);
        assert_eq!(embed, None);

        let series = PstreamPlanInput {
            extension_id: "app.marquee.test".to_string(),
            tmdb_id: 1396,
            media_type: "series".to_string(),
            season: Some(1),
            episode: Some(2),
            stream_index: Some(1),
            embed_index: Some(2),
            start_position_sec: Some(10),
        };
        let PlanKeys {
            media_type: kind,
            season,
            episode,
            stream_index: index,
            embed_index: embed,
            start_position_sec: start,
            ..
        } = validate_plan_input(&series).expect("series");
        assert_eq!(kind, "series");
        assert_eq!(season, 1);
        assert_eq!(episode, 2);
        assert_eq!(index, 1);
        assert_eq!(embed, Some(2));
        assert_eq!(start, Some(10));
    }

    #[test]
    fn embed_index_must_be_a_bounded_index() {
        let mut input = PstreamPlanInput {
            extension_id: "app.marquee.test".to_string(),
            tmdb_id: 550,
            media_type: "movie".to_string(),
            season: None,
            episode: None,
            stream_index: Some(0),
            embed_index: Some(65),
            start_position_sec: None,
        };
        let error = validate_plan_input(&input).expect_err("65 embeds");
        assert!(error.message.contains("source link index"), "{error:?}");
        input.embed_index = Some(0);
        assert!(validate_plan_input(&input).is_ok());
        input.embed_index = Some(-1);
        assert!(validate_plan_input(&input).is_err());
    }

    #[test]
    fn progress_events_are_bounded() {
        let input = PstreamProgressInput {
            extension_id: "app.marquee.test".to_string(),
            tmdb_id: 550,
            media_type: "movie".to_string(),
            season: None,
            episode: None,
            event: "paused".to_string(),
            position_sec: 10,
            duration_sec: 100,
            paused: false,
        };
        assert!(validate_progress_input(&input).is_err());
    }

    #[test]
    fn long_running_anime_episodes_are_accepted() {
        let plan = |episode: i64| PstreamPlanInput {
            extension_id: "app.marquee.test".to_string(),
            tmdb_id: 2355,
            media_type: "series".to_string(),
            season: Some(23),
            episode: Some(episode),
            stream_index: Some(0),
            embed_index: None,
            start_position_sec: None,
        };
        // Detective Conan episode 1156 and the shared bound itself.
        for episode in [1156, MAX_EPISODE_NUMBER] {
            let keys = validate_plan_input(&plan(episode)).expect("accepted episode");
            assert_eq!(keys.season, 23);
            assert_eq!(keys.episode, episode);
        }
        // Zero, negative numbers and anything past the bound stay rejected.
        for rejected in [0, -1, MAX_EPISODE_NUMBER + 1] {
            assert!(validate_plan_input(&plan(rejected)).is_err(), "{rejected}");
        }

        let progress = |episode: i64| PstreamProgressInput {
            extension_id: "app.marquee.test".to_string(),
            tmdb_id: 2355,
            media_type: "series".to_string(),
            season: Some(23),
            episode: Some(episode),
            event: "playing".to_string(),
            position_sec: 10,
            duration_sec: 100,
            paused: false,
        };
        assert_eq!(
            validate_progress_input(&progress(1156)).expect("progress"),
            (
                "app.marquee.test".to_string(),
                "playing".to_string(),
                23,
                1156
            )
        );
        assert!(validate_progress_input(&progress(0)).is_err());
    }
}
