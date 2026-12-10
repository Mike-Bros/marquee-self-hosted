//! Public AniList GraphQL data used to map a local anime title onto the
//! source entries that carry its flat episode list.

use serde::Deserialize;

/// One AniList anime entry as returned by the media queries.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Media {
    pub id: i64,
    #[serde(default)]
    pub title: MediaTitle,
    #[serde(default)]
    pub synonyms: Vec<String>,
    #[serde(default)]
    pub format: Option<String>,
    #[serde(default)]
    pub episodes: Option<i64>,
    #[serde(rename = "seasonYear", default)]
    pub season_year: Option<i64>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(rename = "isAdult", default)]
    pub is_adult: Option<bool>,
    #[serde(rename = "nextAiringEpisode", default)]
    pub next_airing_episode: Option<NextAiringEpisode>,
    #[serde(default)]
    pub relations: Option<Relations>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct MediaTitle {
    #[serde(default)]
    pub romaji: Option<String>,
    #[serde(default)]
    pub english: Option<String>,
    #[serde(default)]
    pub native: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct NextAiringEpisode {
    pub episode: i64,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct Relations {
    #[serde(default)]
    pub edges: Vec<RelationEdge>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct RelationEdge {
    #[serde(rename = "relationType")]
    pub relation_type: String,
    pub node: RelationNode,
}

/// The relation node only needs the fields the chain walk reads.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct RelationNode {
    pub id: i64,
    #[serde(default)]
    pub title: MediaTitle,
    #[serde(default)]
    pub format: Option<String>,
    #[serde(default)]
    pub episodes: Option<i64>,
    #[serde(rename = "seasonYear", default)]
    pub season_year: Option<i64>,
    #[serde(default)]
    pub status: Option<String>,
}

impl Media {
    pub fn is_adult(&self) -> bool {
        self.is_adult.unwrap_or(false)
    }

    /// TV, TV_SHORT and ONA are the flat-list formats. A movie or a music
    /// video is never an anchor for a series.
    pub fn is_series_format(&self) -> bool {
        matches!(
            self.format.as_deref(),
            Some("TV") | Some("TV_SHORT") | Some("ONA")
        )
    }

    /// The entry's episode count. An ongoing entry reports `episodes: null`;
    /// its next airing episode is one past the list, so it is the known total.
    pub fn episode_count(&self) -> Option<i64> {
        match self.episodes {
            Some(count) if count > 0 => Some(count),
            _ => self
                .next_airing_episode
                .as_ref()
                .map(|next| next.episode - 1)
                .filter(|count| *count > 0),
        }
    }

    pub fn air_year(&self) -> Option<i64> {
        self.season_year
    }
}
