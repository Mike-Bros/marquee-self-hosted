use rusqlite::{Connection, OptionalExtension};

use crate::db::settings::{validate_language, validate_region};
use crate::domain::BrowseInput;
use crate::error::{AppError, AppResult};

pub const MAX_BROWSE_PAGE: i64 = 500;
pub const MAX_BROWSE_PER_PAGE: i64 = 20;
pub const MIN_BROWSE_PER_PAGE: i64 = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowseRequest {
    pub kind: String,
    pub media_type: String,
    pub db_kind: String,
    pub region: String,
    pub language: String,
    pub provider_id: Option<i64>,
    pub genre: Option<String>,
    pub year: Option<i64>,
    pub sort: String,
    pub sort_by: String,
    pub page: i64,
    pub per_page: i64,
    pub origin_country: Option<String>,
    pub source: String,
}

pub fn validate_browse(
    input: &BrowseInput,
    settings_region: &str,
    settings_language: &str,
) -> AppResult<BrowseRequest> {
    let kind = input.kind.trim().to_ascii_lowercase();
    let (media_type, db_kind, source) = match kind.as_str() {
        "movie" => ("movie", "movie", "TMDB"),
        "series" => ("tv", "series", "TMDB"),
        "anime" => ("tv", "anime", "TMDB anime"),
        _ => {
            return Err(AppError::validation(
                "Browse kind must be movie, series or anime.",
            ))
        }
    };

    let region = validate_region(
        input
            .region
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or(settings_region),
    )?;
    let language = validate_language(
        input
            .language
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or(settings_language),
    )?;

    let sort = input
        .sort
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("popular")
        .trim()
        .to_ascii_lowercase();
    let sort_by = match (sort.as_str(), media_type) {
        ("popular", _) => "popularity.desc",
        ("rating", _) => "vote_average.desc",
        ("recent", "movie") => "primary_release_date.desc",
        ("recent", _) => "first_air_date.desc",
        ("title", "movie") => "original_title.asc",
        ("title", _) => "name.asc",
        _ => {
            return Err(AppError::validation(
                "Browse sort must be popular, rating, recent or title.",
            ))
        }
    };

    let year = input.year;
    if year.is_some_and(|year| !(1870..=2100).contains(&year)) {
        return Err(AppError::validation(
            "Browse year must be between 1870 and 2100.",
        ));
    }

    if input
        .genre
        .is_some_and(|genre| !(1..=1_000_000).contains(&genre))
    {
        return Err(AppError::validation("That genre id is not valid."));
    }

    let genre = match kind.as_str() {
        "anime" => match input.genre {
            Some(16) | None => Some("16".to_string()),
            Some(genre) => Some(format!("16,{genre}")),
        },
        _ => input.genre.map(|genre| genre.to_string()),
    };

    let page = input.page.unwrap_or(1).clamp(1, MAX_BROWSE_PAGE);
    let per_page = input
        .per_page
        .unwrap_or(MAX_BROWSE_PER_PAGE)
        .clamp(MIN_BROWSE_PER_PAGE, MAX_BROWSE_PER_PAGE);

    Ok(BrowseRequest {
        kind,
        media_type: media_type.to_string(),
        db_kind: db_kind.to_string(),
        region,
        language,
        provider_id: None,
        genre,
        year,
        sort,
        sort_by: sort_by.to_string(),
        page,
        per_page,
        origin_country: (db_kind == "anime").then(|| "JP".to_string()),
        source: source.to_string(),
    })
}

pub fn resolve_provider(conn: &Connection, service: Option<&str>) -> AppResult<Option<i64>> {
    let Some(service) = service.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };

    let provider: Option<(i64, Option<i64>, String)> =
        if service.chars().all(|character| character.is_ascii_digit()) {
            let tmdb_id = service
                .parse::<i64>()
                .map_err(|_| AppError::validation("That service id is not valid."))?;
            conn.query_row(
                "SELECT id, tmdb_provider_id, slug FROM providers WHERE tmdb_provider_id = ?1",
                [tmdb_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?
        } else {
            conn.query_row(
                "SELECT id, tmdb_provider_id, slug FROM providers WHERE slug = ?1",
                [service],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?
        };

    let Some((_id, tmdb_id, slug)) = provider else {
        return Err(AppError::validation(
            "That service is not in the provider registry.",
        ));
    };
    match tmdb_id {
        Some(tmdb_id) => Ok(Some(tmdb_id)),
        None => Err(AppError::validation(format!(
            "{slug} is a local source and cannot filter TMDB discovery."
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn input(kind: &str) -> BrowseInput {
        BrowseInput {
            kind: kind.to_string(),
            ..BrowseInput::default()
        }
    }

    #[test]
    fn kind_and_sort_are_validated() {
        assert!(validate_browse(&input("movie"), "US", "en-US").is_ok());
        assert!(validate_browse(&input("series"), "US", "en-US").is_ok());
        assert!(validate_browse(&input("anime"), "US", "en-US").is_ok());
        assert_eq!(
            validate_browse(&input("book"), "US", "en-US")
                .expect_err("bad kind")
                .code,
            crate::error::ErrorCode::Validation
        );

        let mut bad_sort = input("movie");
        bad_sort.sort = Some("newest".to_string());
        assert_eq!(
            validate_browse(&bad_sort, "US", "en-US")
                .expect_err("bad sort")
                .code,
            crate::error::ErrorCode::Validation
        );

        let mut bad_year = input("movie");
        bad_year.year = Some(1500);
        assert!(validate_browse(&bad_year, "US", "en-US").is_err());

        let mut bad_genre = input("movie");
        bad_genre.genre = Some(0);
        assert!(validate_browse(&bad_genre, "US", "en-US").is_err());
    }

    #[test]
    fn page_and_page_size_are_bounded() {
        let mut request = input("movie");
        request.page = Some(-4);
        request.per_page = Some(500);
        let request = validate_browse(&request, "US", "en-US").expect("request");
        assert_eq!(request.page, 1);
        assert_eq!(request.per_page, MAX_BROWSE_PER_PAGE);

        let mut request = input("series");
        request.page = Some(99_999);
        request.per_page = Some(1);
        let request = validate_browse(&request, "US", "en-US").expect("request");
        assert_eq!(request.page, MAX_BROWSE_PAGE);
        assert_eq!(request.per_page, MIN_BROWSE_PER_PAGE);
    }

    #[test]
    fn anime_forces_animation_and_japan() {
        let request = validate_browse(&input("anime"), "us", "en-US").expect("anime");
        assert_eq!(request.media_type, "tv");
        assert_eq!(request.db_kind, "anime");
        assert_eq!(request.genre.as_deref(), Some("16"));
        assert_eq!(request.origin_country.as_deref(), Some("JP"));
        assert_eq!(request.source, "TMDB anime");
        assert_eq!(request.region, "US");
    }

    #[test]
    fn provider_slugs_resolve_to_tmdb_ids() {
        let db = Db::open_in_memory().expect("db");
        db.with_conn(|conn| {
            assert_eq!(resolve_provider(conn, Some("netflix"))?, Some(8));
            assert_eq!(resolve_provider(conn, Some("8"))?, Some(8));
            assert_eq!(resolve_provider(conn, Some("max"))?, Some(1899));
            assert!(resolve_provider(conn, Some("jellyfin")).is_err());
            assert!(resolve_provider(conn, Some("unknown-service")).is_err());
            assert_eq!(resolve_provider(conn, None)?, None);
            Ok(())
        })
        .expect("provider test");
    }
}
