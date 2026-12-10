use std::collections::HashSet;

use crate::domain::{CreditDto, RecommendationRef, TitleMetadata, VideoDto};
use crate::tmdb::models::{
    ImageRaw, Images, MediaItem, MovieDetailRaw, SeasonDetailRaw, SeasonRaw, TvDetailRaw,
    WatchProviders,
};

#[derive(Debug, Clone)]
pub struct NormalizedTitle {
    pub tmdb_id: i64,
    pub tmdb_kind: String,
    pub db_kind: String,
    pub title: String,
    pub original_title: Option<String>,
    pub year: Option<i64>,
    pub end_year: Option<i64>,
    pub overview: Option<String>,
    pub tagline: Option<String>,
    pub runtime_min: Option<i64>,
    pub status: Option<String>,
    pub original_language: Option<String>,
    pub content_rating: Option<String>,
    pub poster_path: Option<String>,
    pub backdrop_path: Option<String>,
    pub logo_path: Option<String>,
    pub vote_average: f64,
    pub vote_count: i64,
    pub popularity: f64,
    pub adult: bool,
    pub fetched_at: i64,
    pub is_detail: bool,
    pub metadata: TitleMetadata,
}

#[derive(Debug, Clone)]
pub struct NormalizedSeason {
    pub season_number: i64,
    pub name: String,
    pub overview: String,
    pub poster_path: Option<String>,
    pub air_date: Option<String>,
    pub episode_count: i64,
}

#[derive(Debug, Clone)]
pub struct NormalizedEpisode {
    pub season_number: i64,
    pub episode_number: i64,
    pub name: String,
    pub overview: String,
    pub still_path: Option<String>,
    pub air_date: Option<String>,
    pub runtime_min: Option<i64>,
    pub special: bool,
}

#[derive(Debug, Clone)]
pub struct NormalizedExternalId {
    pub source: String,
    pub external_id: String,
    pub kind: String,
    pub primary: bool,
}

#[derive(Debug, Clone)]
pub struct NormalizedOffer {
    pub provider_id: i64,
    pub provider_name: String,
    pub provider_slug: String,
    pub provider_kind: String,
    pub logo_path: Option<String>,
    pub display_priority: i64,
    pub monetization: String,
    pub deep_link: Option<String>,
}

#[derive(Debug, Clone)]
pub struct NormalizedDetail {
    pub title: NormalizedTitle,
    pub seasons: Vec<NormalizedSeason>,
    pub external_ids: Vec<NormalizedExternalId>,
    pub offers: Vec<NormalizedOffer>,
    pub recommendations: Vec<NormalizedTitle>,
    pub region: String,
}

#[derive(Debug, Clone)]
pub struct NormalizedSeasonDetail {
    pub season_number: i64,
    pub name: String,
    pub overview: String,
    pub poster_path: Option<String>,
    pub air_date: Option<String>,
    pub episodes: Vec<NormalizedEpisode>,
}

const WARM_ACCENTS: [&str; 8] = [
    "#8a4e1b", "#7c3a2d", "#6b4226", "#5c3b2e", "#8b5e34", "#6d4c41", "#9a4a1c", "#4c3a2f",
];

pub fn normalize_media_items(
    items: &[MediaItem],
    fallback_tmdb_kind: Option<&str>,
    fetched_at: i64,
) -> Vec<NormalizedTitle> {
    items
        .iter()
        .filter_map(|item| normalize_media_item(item, fallback_tmdb_kind, fetched_at))
        .take(40)
        .collect()
}

pub fn normalize_media_item(
    item: &MediaItem,
    fallback_tmdb_kind: Option<&str>,
    fetched_at: i64,
) -> Option<NormalizedTitle> {
    let tmdb_kind = item
        .media_type
        .as_deref()
        .filter(|kind| *kind == "movie" || *kind == "tv")
        .or(fallback_tmdb_kind)?;
    let db_kind = if tmdb_kind == "movie" {
        "movie"
    } else {
        "series"
    };
    let title = item
        .title
        .clone()
        .or_else(|| item.name.clone())
        .filter(|value| !value.trim().is_empty())?;
    let original_title = item
        .original_title
        .clone()
        .or_else(|| item.original_name.clone());
    let date = item
        .release_date
        .as_deref()
        .or(item.first_air_date.as_deref());

    Some(NormalizedTitle {
        tmdb_id: item.id,
        tmdb_kind: tmdb_kind.to_string(),
        db_kind: db_kind.to_string(),
        title,
        original_title,
        year: year_from_date(date),
        end_year: None,
        overview: item
            .overview
            .clone()
            .filter(|value| !value.trim().is_empty()),
        tagline: None,
        runtime_min: None,
        status: None,
        original_language: item.original_language.clone(),
        content_rating: None,
        poster_path: item.poster_path.clone(),
        backdrop_path: item.backdrop_path.clone(),
        logo_path: None,
        vote_average: item.vote_average.unwrap_or(0.0),
        vote_count: item.vote_count.unwrap_or(0),
        popularity: item.popularity.unwrap_or(0.0),
        adult: item.adult.unwrap_or(false),
        fetched_at,
        is_detail: false,
        metadata: TitleMetadata {
            genres: genres_for(db_kind, &item.genre_ids),
            accent: accent_for(item.id),
            ..TitleMetadata::default()
        },
    })
}

pub fn normalize_movie_detail(
    raw: &MovieDetailRaw,
    region: &str,
    fetched_at: i64,
) -> NormalizedDetail {
    let mut metadata = TitleMetadata {
        genres: raw.genres.iter().map(|genre| genre.name.clone()).collect(),
        accent: accent_for(raw.id),
        ..TitleMetadata::default()
    };

    let directors = raw
        .credits
        .as_ref()
        .map(|credits| {
            credits
                .crew
                .iter()
                .filter(|member| member.job == "Director")
                .map(|member| member.name.clone())
                .filter(|name| !name.is_empty())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    metadata.creators = dedupe(directors);

    if let Some(credits) = &raw.credits {
        metadata.cast = credits
            .cast
            .iter()
            .take(8)
            .map(|member| member.name.clone())
            .filter(|name| !name.is_empty())
            .collect();
        metadata.credits = normalize_credits(credits);
    }
    metadata.videos = raw
        .videos
        .as_ref()
        .map(|videos| normalize_videos(&videos.results))
        .unwrap_or_default();

    let recommendations = normalize_media_items(
        raw.recommendations
            .as_ref()
            .map(|page| page.results.as_slice())
            .unwrap_or_default(),
        Some("movie"),
        fetched_at,
    );
    metadata.recommendations = recommendations
        .iter()
        .map(|item| RecommendationRef {
            tmdb_id: item.tmdb_id,
            tmdb_kind: item.tmdb_kind.clone(),
        })
        .collect();

    let offers = raw
        .watch_providers
        .as_ref()
        .map(|providers| normalize_watch_providers(providers, region))
        .unwrap_or_default();

    let title = NormalizedTitle {
        tmdb_id: raw.id,
        tmdb_kind: "movie".to_string(),
        db_kind: "movie".to_string(),
        title: raw.title.clone(),
        original_title: raw.original_title.clone(),
        year: year_from_date(raw.release_date.as_deref()),
        end_year: None,
        overview: raw
            .overview
            .clone()
            .filter(|value| !value.trim().is_empty()),
        tagline: raw.tagline.clone().filter(|value| !value.trim().is_empty()),
        runtime_min: raw.runtime.filter(|value| *value > 0),
        status: raw.status.clone(),
        original_language: raw.original_language.clone(),
        content_rating: None,
        poster_path: raw.poster_path.clone(),
        backdrop_path: raw.backdrop_path.clone(),
        logo_path: raw.images.as_ref().and_then(choose_logo),
        vote_average: raw.vote_average.unwrap_or(0.0),
        vote_count: raw.vote_count.unwrap_or(0),
        popularity: raw.popularity.unwrap_or(0.0),
        adult: raw.adult,
        fetched_at,
        is_detail: true,
        metadata,
    };

    NormalizedDetail {
        title,
        seasons: Vec::new(),
        external_ids: normalize_external_ids("movie", raw.id, raw.external_ids.as_ref()),
        offers,
        recommendations,
        region: region.to_ascii_uppercase(),
    }
}

pub fn normalize_tv_detail(raw: &TvDetailRaw, region: &str, fetched_at: i64) -> NormalizedDetail {
    let mut metadata = TitleMetadata {
        genres: raw.genres.iter().map(|genre| genre.name.clone()).collect(),
        networks: raw
            .networks
            .iter()
            .map(|network| network.name.clone())
            .filter(|name| !name.is_empty())
            .collect(),
        creators: dedupe(
            raw.created_by
                .iter()
                .map(|person| person.name.clone())
                .filter(|name| !name.is_empty())
                .collect(),
        ),
        season_count: raw.number_of_seasons.or(Some(raw.seasons.len() as i64)),
        episode_count: raw.number_of_episodes,
        avg_episode_min: raw
            .episode_run_time
            .first()
            .copied()
            .filter(|value| *value > 0),
        accent: accent_for(raw.id),
        ..TitleMetadata::default()
    };

    if let Some(credits) = &raw.credits {
        metadata.cast = credits
            .cast
            .iter()
            .take(8)
            .map(|member| member.name.clone())
            .filter(|name| !name.is_empty())
            .collect();
        metadata.credits = normalize_credits(credits);
    }
    metadata.videos = raw
        .videos
        .as_ref()
        .map(|videos| normalize_videos(&videos.results))
        .unwrap_or_default();

    let seasons = raw
        .seasons
        .iter()
        .filter(|season| season.season_number >= 0)
        .map(normalize_season)
        .collect();

    let recommendations = normalize_media_items(
        raw.recommendations
            .as_ref()
            .map(|page| page.results.as_slice())
            .unwrap_or_default(),
        Some("tv"),
        fetched_at,
    );
    metadata.recommendations = recommendations
        .iter()
        .map(|item| RecommendationRef {
            tmdb_id: item.tmdb_id,
            tmdb_kind: item.tmdb_kind.clone(),
        })
        .collect();

    let offers = raw
        .watch_providers
        .as_ref()
        .map(|providers| normalize_watch_providers(providers, region))
        .unwrap_or_default();

    let title = NormalizedTitle {
        tmdb_id: raw.id,
        tmdb_kind: "tv".to_string(),
        db_kind: "series".to_string(),
        title: raw.name.clone(),
        original_title: raw.original_name.clone(),
        year: year_from_date(raw.first_air_date.as_deref()),
        end_year: year_from_date(raw.last_air_date.as_deref()),
        overview: raw
            .overview
            .clone()
            .filter(|value| !value.trim().is_empty()),
        tagline: raw.tagline.clone().filter(|value| !value.trim().is_empty()),
        runtime_min: raw
            .episode_run_time
            .first()
            .copied()
            .filter(|value| *value > 0),
        status: raw.status.clone(),
        original_language: raw.original_language.clone(),
        content_rating: None,
        poster_path: raw.poster_path.clone(),
        backdrop_path: raw.backdrop_path.clone(),
        logo_path: raw.images.as_ref().and_then(choose_logo),
        vote_average: raw.vote_average.unwrap_or(0.0),
        vote_count: raw.vote_count.unwrap_or(0),
        popularity: raw.popularity.unwrap_or(0.0),
        adult: raw.adult,
        fetched_at,
        is_detail: true,
        metadata,
    };

    NormalizedDetail {
        title,
        seasons,
        external_ids: normalize_external_ids("tv", raw.id, raw.external_ids.as_ref()),
        offers,
        recommendations,
        region: region.to_ascii_uppercase(),
    }
}

pub fn normalize_season_detail(raw: &SeasonDetailRaw) -> NormalizedSeasonDetail {
    NormalizedSeasonDetail {
        season_number: raw.season_number,
        name: raw
            .name
            .clone()
            .unwrap_or_else(|| format!("Season {}", raw.season_number)),
        overview: raw.overview.clone().unwrap_or_default(),
        poster_path: raw.poster_path.clone(),
        air_date: raw.air_date.clone(),
        episodes: raw
            .episodes
            .iter()
            .map(|episode| NormalizedEpisode {
                season_number: episode.season_number,
                episode_number: episode.episode_number,
                name: episode.name.clone().unwrap_or_default(),
                overview: episode.overview.clone().unwrap_or_default(),
                still_path: episode.still_path.clone(),
                air_date: episode.air_date.clone(),
                runtime_min: episode.runtime,
                special: episode.season_number == 0,
            })
            .collect(),
    }
}

pub fn normalize_watch_providers(raw: &WatchProviders, region: &str) -> Vec<NormalizedOffer> {
    let region = region.trim().to_ascii_uppercase();
    let Some(data) = raw.results.get(&region) else {
        return Vec::new();
    };

    if !data.unknown_buckets.is_empty() {
        let mut names = data.unknown_buckets.keys().cloned().collect::<Vec<_>>();
        names.sort();
        tracing::warn!(?names, "ignoring unknown TMDB watch provider buckets");
    }

    let deep_link = data
        .link
        .clone()
        .filter(|link| link.starts_with("https://"));
    let buckets: [(&str, &Vec<crate::tmdb::models::WatchProviderRaw>); 5] = [
        ("flatrate", &data.flatrate),
        ("free", &data.free),
        ("ads", &data.ads),
        ("rent", &data.rent),
        ("buy", &data.buy),
    ];

    let mut seen = HashSet::new();
    let mut offers = Vec::new();
    for (monetization, providers) in buckets {
        for provider in providers {
            if provider.provider_id <= 0 {
                continue;
            }
            if !seen.insert((provider.provider_id, monetization)) {
                continue;
            }
            offers.push(NormalizedOffer {
                provider_id: provider.provider_id,
                provider_name: provider.provider_name.clone(),
                provider_slug: provider_slug(provider.provider_id, &provider.provider_name),
                provider_kind: provider_kind(monetization).to_string(),
                logo_path: provider.logo_path.clone(),
                display_priority: provider.display_priority.unwrap_or(100),
                monetization: monetization.to_string(),
                deep_link: deep_link.clone(),
            });
        }
    }

    offers.sort_by(|left, right| {
        left.display_priority
            .cmp(&right.display_priority)
            .then_with(|| left.provider_name.cmp(&right.provider_name))
    });
    offers
}

pub fn provider_slug(provider_id: i64, provider_name: &str) -> String {
    let known = match provider_id {
        8 => Some("netflix"),
        9 => Some("prime-video"),
        15 => Some("hulu"),
        283 => Some("crunchyroll"),
        337 => Some("disney-plus"),
        350 => Some("apple-tv-plus"),
        386 => Some("peacock"),
        531 => Some("paramount-plus"),
        384 | 1899 => Some("max"),
        2 => Some("apple-tv"),
        3 => Some("google-play"),
        192 => Some("youtube"),
        _ => None,
    };
    if let Some(slug) = known {
        return slug.to_string();
    }

    let slug = provider_name
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");

    if slug.is_empty() {
        format!("provider-{provider_id}")
    } else {
        format!("{slug}-{provider_id}")
    }
}

fn provider_kind(monetization: &str) -> &'static str {
    match monetization {
        "free" | "ads" => "free",
        _ => "subscription",
    }
}

fn normalize_season(season: &SeasonRaw) -> NormalizedSeason {
    NormalizedSeason {
        season_number: season.season_number,
        name: season
            .name
            .clone()
            .unwrap_or_else(|| format!("Season {}", season.season_number)),
        overview: season.overview.clone().unwrap_or_default(),
        poster_path: season.poster_path.clone(),
        air_date: season.air_date.clone(),
        episode_count: season.episode_count,
    }
}

fn normalize_external_ids(
    tmdb_kind: &str,
    tmdb_id: i64,
    external: Option<&crate::tmdb::models::ExternalIdsRaw>,
) -> Vec<NormalizedExternalId> {
    let mut ids = vec![NormalizedExternalId {
        source: "tmdb".to_string(),
        external_id: tmdb_id.to_string(),
        kind: tmdb_kind.to_string(),
        primary: true,
    }];

    if let Some(external) = external {
        for (source, value) in [
            ("imdb", external.imdb_id.as_ref()),
            ("tvdb", external.tvdb_id.as_ref()),
            ("wikidata", external.wikidata_id.as_ref()),
        ] {
            if let Some(value) = value.filter(|value| !value.trim().is_empty()) {
                ids.push(NormalizedExternalId {
                    source: source.to_string(),
                    external_id: value.clone(),
                    kind: String::new(),
                    primary: false,
                });
            }
        }
    }

    ids
}

fn normalize_credits(credits: &crate::tmdb::models::Credits) -> Vec<CreditDto> {
    let mut result = Vec::new();
    let mut seen = HashSet::new();

    for member in credits.crew.iter().filter(|member| {
        member.job == "Director" || member.job == "Writer" || member.job == "Screenplay"
    }) {
        let key = (member.id, member.job.clone());
        if seen.insert(key) {
            result.push(CreditDto {
                id: member.id.to_string(),
                name: member.name.clone(),
                role: member.job.clone(),
                character: None,
                profile_path: member.profile_path.clone(),
            });
        }
    }

    let mut cast = credits.cast.iter().collect::<Vec<_>>();
    cast.sort_by_key(|member| member.order.unwrap_or(i64::MAX));
    for member in cast.into_iter().take(12) {
        let key = (member.id, "Actor".to_string());
        if seen.insert(key) {
            result.push(CreditDto {
                id: member.id.to_string(),
                name: member.name.clone(),
                role: "Actor".to_string(),
                character: member.character.clone(),
                profile_path: member.profile_path.clone(),
            });
        }
    }

    result.truncate(16);
    result
}

fn normalize_videos(videos: &[crate::tmdb::models::VideoRaw]) -> Vec<VideoDto> {
    let mut videos = videos
        .iter()
        .filter(|video| {
            video.site == "YouTube"
                && matches!(video.video_type.as_str(), "Trailer" | "Teaser" | "Clip")
                && !video.key.is_empty()
        })
        .collect::<Vec<_>>();
    videos.sort_by_key(|video| !video.official);
    videos
        .into_iter()
        .take(6)
        .map(|video| VideoDto {
            id: video.id.clone(),
            name: video.name.clone(),
            key: video.key.clone(),
            site: video.site.clone(),
            video_type: video.video_type.clone(),
            official: video.official,
        })
        .collect()
}

fn choose_logo(images: &Images) -> Option<String> {
    images
        .logos
        .iter()
        .filter_map(|logo| logo.file_path.as_ref().map(|path| (logo, path)))
        .max_by_key(|(logo, _)| logo_score(logo))
        .map(|(_, path)| path.clone())
}

fn logo_score(logo: &ImageRaw) -> i64 {
    let language = match logo.iso_639_1.as_deref() {
        Some("en") => 2,
        None => 1,
        Some(_) => 0,
    };
    let votes = (logo.vote_average.unwrap_or(0.0) * 100.0) as i64;
    language * 1_000_000 + votes
}

fn genres_for(db_kind: &str, ids: &[i64]) -> Vec<String> {
    ids.iter()
        .filter_map(|id| genre_name(db_kind, *id))
        .map(str::to_string)
        .collect()
}

fn genre_name(db_kind: &str, id: i64) -> Option<&'static str> {
    let movie = matches!(
        id,
        28 | 12
            | 16
            | 35
            | 80
            | 99
            | 18
            | 10751
            | 14
            | 36
            | 27
            | 10402
            | 9648
            | 10749
            | 878
            | 10770
            | 53
            | 10752
            | 37
    );
    let tv = matches!(
        id,
        10759
            | 16
            | 35
            | 80
            | 99
            | 18
            | 10751
            | 10762
            | 9648
            | 10763
            | 10764
            | 10765
            | 10766
            | 10767
            | 10768
            | 37
    );
    if db_kind == "series" && !tv {
        return None;
    }
    if db_kind == "movie" && !movie {
        return None;
    }

    match id {
        28 => Some("Action"),
        12 => Some("Adventure"),
        16 => Some("Animation"),
        35 => Some("Comedy"),
        80 => Some("Crime"),
        99 => Some("Documentary"),
        18 => Some("Drama"),
        10751 => Some("Family"),
        14 => Some("Fantasy"),
        36 => Some("History"),
        27 => Some("Horror"),
        10402 => Some("Music"),
        9648 => Some("Mystery"),
        10749 => Some("Romance"),
        878 => Some("Science Fiction"),
        10770 => Some("TV Movie"),
        53 => Some("Thriller"),
        10752 => Some("War"),
        37 => Some("Western"),
        10759 => Some("Action & Adventure"),
        10762 => Some("Kids"),
        10763 => Some("News"),
        10764 => Some("Reality"),
        10765 => Some("Sci-Fi & Fantasy"),
        10766 => Some("Soap"),
        10767 => Some("Talk"),
        10768 => Some("War & Politics"),
        _ => None,
    }
}

fn dedupe(values: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    values
        .into_iter()
        .filter(|value| seen.insert(value.clone()))
        .collect()
}

fn year_from_date(date: Option<&str>) -> Option<i64> {
    let date = date?;
    if date.len() < 4 {
        return None;
    }
    date[0..4].parse::<i64>().ok().filter(|year| *year > 0)
}

fn accent_for(id: i64) -> String {
    let index = (id.unsigned_abs() as usize) % WARM_ACCENTS.len();
    WARM_ACCENTS[index].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tmdb::models::WatchProviders;

    #[test]
    fn provider_normalization_keeps_five_buckets_and_link() {
        let raw: WatchProviders =
            serde_json::from_str(include_str!("../../tests/fixtures/watch_providers.json"))
                .expect("fixture");
        let offers = normalize_watch_providers(&raw, "us");
        assert_eq!(offers.len(), 7);

        let flatrate = offers
            .iter()
            .find(|offer| offer.monetization == "flatrate")
            .expect("flatrate");
        assert_eq!(flatrate.provider_id, 384);
        assert_eq!(flatrate.provider_slug, "max");
        assert_eq!(flatrate.provider_name, "HBO Max");
        assert_eq!(
            flatrate.deep_link.as_deref(),
            Some("https://www.themoviedb.org/movie/550-fight-club/watch?locale=US")
        );
        assert!(offers.iter().any(|offer| offer.monetization == "free"));
        assert!(offers.iter().any(|offer| offer.monetization == "ads"));
        assert!(offers.iter().any(|offer| offer.monetization == "rent"));
        assert!(offers.iter().any(|offer| offer.monetization == "buy"));
    }

    #[test]
    fn provider_normalization_ignores_unknown_region() {
        let raw: WatchProviders =
            serde_json::from_str(include_str!("../../tests/fixtures/watch_providers.json"))
                .expect("fixture");
        assert!(normalize_watch_providers(&raw, "GB").is_empty());
    }

    #[test]
    fn provider_slug_is_stable_for_known_and_unknown_ids() {
        assert_eq!(provider_slug(8, "Netflix"), "netflix");
        assert_eq!(provider_slug(384, "HBO Max"), "max");
        assert_eq!(provider_slug(9999, "Some Service"), "some-service-9999");
    }

    #[test]
    fn movie_fixture_normalizes_without_inventing_prices() {
        let raw: MovieDetailRaw =
            serde_json::from_str(include_str!("../../tests/fixtures/movie_detail.json"))
                .expect("fixture");
        let detail = normalize_movie_detail(&raw, "US", 1_700_000_000);

        assert_eq!(detail.title.tmdb_kind, "movie");
        assert_eq!(detail.title.db_kind, "movie");
        assert_eq!(detail.title.title, "Fight Club");
        assert_eq!(detail.title.year, Some(1999));
        assert_eq!(detail.title.logo_path.as_deref(), Some("/logo.png"));
        assert_eq!(detail.offers.len(), 7);
        assert!(detail.offers.iter().all(|offer| offer.deep_link.is_some()));
        assert_eq!(detail.external_ids.len(), 4);
        assert!(detail
            .external_ids
            .iter()
            .any(|id| id.source == "imdb" && id.external_id == "tt0137523"));
        assert!(detail
            .recommendations
            .iter()
            .any(|item| item.tmdb_id == 807));
    }
}
