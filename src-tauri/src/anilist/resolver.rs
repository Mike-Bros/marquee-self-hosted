//! General anime identity and flat-episode mapping.
//!
//! One AniList entry may cover several local seasons (a merged run such as
//! Hunter x Hunter 2011), and one local season may span several entries (a
//! split run such as Bleach's Thousand-Year Blood War). Nothing here names a
//! title: the chain comes from AniList SEQUEL edges and the local season
//! counts decide where it ends.

use crate::anilist::models::Media;

/// A chain longer than this is a relation graph mistake, not a franchise.
pub const MAX_CHAIN_ENTRIES: usize = 24;

/// The local seasons that take part in the flat list, in season order.
/// Season 0 specials are never included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalAnime {
    pub title: String,
    pub year: i64,
    /// Episode counts for season 1 and up, in order.
    pub seasons: Vec<i64>,
}

impl LocalAnime {
    /// The flat total, or None when any season count is unknown. A mapping
    /// without a total cannot be validated, so it is not attempted.
    pub fn total(&self) -> Option<i64> {
        if self.seasons.is_empty() {
            return None;
        }
        let mut total = 0i64;
        for count in &self.seasons {
            if *count <= 0 {
                return None;
            }
            total += count;
        }
        Some(total)
    }

    /// The cumulative end of every season, for example 62, 136 and 148 for
    /// Hunter x Hunter 2011.
    pub fn boundaries(&self) -> Option<Vec<i64>> {
        if self.seasons.is_empty() {
            return None;
        }
        let mut out = Vec::with_capacity(self.seasons.len());
        let mut sum = 0i64;
        for count in &self.seasons {
            if *count <= 0 {
                return None;
            }
            sum += count;
            out.push(sum);
        }
        Some(out)
    }
}

/// One AniList entry covering `flat_start..=flat_end` of the local flat list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnimeEntry {
    pub entry_order: i64,
    pub anilist_id: i64,
    pub flat_start: i64,
    pub flat_end: i64,
    pub title_english: Option<String>,
    pub title_romaji: Option<String>,
    pub title_native: Option<String>,
    pub synonyms: Vec<String>,
    pub episodes: Option<i64>,
    pub season_year: Option<i64>,
}

impl AnimeEntry {
    /// The title a source can search for: English, then romaji, then a
    /// synonym, then native as the last resort.
    pub fn search_title(&self) -> String {
        self.title_english
            .clone()
            .or_else(|| self.title_romaji.clone())
            .or_else(|| self.synonyms.first().cloned())
            .or_else(|| self.title_native.clone())
            .unwrap_or_else(|| format!("AniList {}", self.anilist_id))
            .chars()
            .take(200)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnimeMapping {
    pub entries: Vec<AnimeEntry>,
}

impl AnimeMapping {
    /// The flat total the chain covers. The last entry ends at it.
    pub fn total(&self) -> i64 {
        self.entries.last().map(|entry| entry.flat_end).unwrap_or(0)
    }

    /// The entry for one flat number and the episode inside that entry.
    pub fn entry_for_flat(&self, flat: i64) -> Option<(&AnimeEntry, i64)> {
        self.entries
            .iter()
            .find(|entry| entry.flat_start <= flat && flat <= entry.flat_end)
            .map(|entry| (entry, flat - entry.flat_start + 1))
    }

    /// Whether a stored map still matches the current local season counts.
    /// A TMDB season edit invalidates the cache instead of shifting episodes.
    pub fn fits(&self, local: &LocalAnime) -> bool {
        validate_entries(&self.entries, local)
    }
}

/// Fold accented Latin letters so "Shippūden" and "Shippuuden" compare.
fn fold_char(ch: char) -> char {
    match ch {
        'ā' | 'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'ē' | 'é' | 'è' | 'ê' | 'ë' => 'e',
        'ī' | 'í' | 'ì' | 'î' | 'ï' => 'i',
        'ō' | 'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'ū' | 'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        'š' => 's',
        'ž' => 'z',
        '×' => 'x',
        other => other,
    }
}

/// Lowercase, fold accents, keep ASCII letters and digits, collapse spaces.
pub fn normalize_title(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut pending_space = false;
    for ch in value.chars() {
        let folded = fold_char(ch);
        for lower in folded.to_lowercase() {
            if lower.is_ascii_alphanumeric() {
                if pending_space && !out.is_empty() {
                    out.push(' ');
                }
                pending_space = false;
                out.push(lower);
            } else {
                pending_space = true;
            }
        }
    }
    let trimmed = out.trim().to_string();
    trimmed
        .strip_prefix("the ")
        .map(str::to_string)
        .unwrap_or(trimmed)
}

/// Collapse repeated letters: "shippuuden" and "shippuden" both become
/// "shipuden". Used only for equality, never for the prefix rule.
fn collapse_repeats(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut previous = None;
    for ch in value.chars() {
        if Some(ch) != previous {
            out.push(ch);
        }
        previous = Some(ch);
    }
    out
}

fn name_matches(name: &str, wanted: &str) -> bool {
    if name.is_empty() || wanted.is_empty() {
        return false;
    }
    if name == wanted || collapse_repeats(name) == collapse_repeats(wanted) {
        return true;
    }
    let shorter = name.len().min(wanted.len());
    if shorter < 4 {
        return false;
    }
    (name.starts_with(wanted) && name.as_bytes().get(wanted.len()) == Some(&b' '))
        || (wanted.starts_with(name) && wanted.as_bytes().get(name.len()) == Some(&b' '))
}

/// Whether an AniList entry carries the local title in a title or synonym.
pub fn title_matches(media: &Media, wanted: &str) -> bool {
    let mut names: Vec<&str> = Vec::new();
    if let Some(value) = media.title.english.as_deref() {
        names.push(value);
    }
    if let Some(value) = media.title.romaji.as_deref() {
        names.push(value);
    }
    if let Some(value) = media.title.native.as_deref() {
        names.push(value);
    }
    names.extend(media.synonyms.iter().map(String::as_str));
    names
        .into_iter()
        .map(normalize_title)
        .any(|name| name_matches(&name, wanted))
}

fn year_matches(media: &Media, local_year: i64) -> bool {
    if !(1900..=2100).contains(&local_year) {
        return true;
    }
    match media.air_year() {
        Some(year) => (year - local_year).abs() <= 1,
        // A missing year is not a reason to reject a title match; the chain
        // total still has to validate.
        None => true,
    }
}

/// The earliest entry that matches the local title and year. The year is what
/// separates Hunter x Hunter 1999 from 2011; the earliest entry keeps a
/// franchise from anchoring on a sequel.
pub fn pick_anchor(candidates: &[Media], local: &LocalAnime) -> Option<Media> {
    let wanted = normalize_title(&local.title);
    if wanted.is_empty() {
        return None;
    }
    let mut matches: Vec<&Media> = candidates
        .iter()
        .filter(|media| {
            !media.is_adult()
                && media.is_series_format()
                && title_matches(media, &wanted)
                && year_matches(media, local.year)
        })
        .collect();
    matches.sort_by_key(|media| (media.air_year().unwrap_or(i64::MAX), media.id));
    matches.first().map(|media| (*media).clone())
}

/// The next SEQUEL edge, if any. ALTERNATIVE, SIDE_STORY, SUMMARY, CHARACTER,
/// SPIN_OFF and every other relation are deliberately ignored: AniList lists
/// Hunter x Hunter 1999 as ALTERNATIVE under the 2011 entry, and following it
/// would splice two different shows together.
pub fn sequel_id(media: &Media) -> Option<i64> {
    let edges = media.relations.as_ref()?.edges.as_slice();
    let mut sequels: Vec<&crate::anilist::models::RelationNode> = edges
        .iter()
        .filter(|edge| edge.relation_type == "SEQUEL")
        .map(|edge| &edge.node)
        .collect();
    sequels.sort_by_key(|node| (node.season_year.unwrap_or(i64::MAX), node.id));
    sequels.first().map(|node| node.id)
}

/// Build the validated entry map from a SEQUEL chain in order.
///
/// The chain must end exactly on the local total. A chain that ends past or
/// short of it is the wrong chain or drifted counts, so no map is emitted.
/// A local season boundary that falls inside an entry is accepted only when
/// that entry also spans the next boundary: a merged entry covers whole
/// seasons. A boundary in one entry followed by another entry means the local
/// seasons and AniList disagree about where the split is.
pub fn build_mapping(chain: &[Media], local: &LocalAnime) -> Option<AnimeMapping> {
    let total = local.total()?;
    if chain.is_empty() {
        return None;
    }

    let mut entries = Vec::new();
    let mut flat = 0i64;
    let mut reached = false;
    for media in chain {
        let count = media.episode_count()?;
        let start = flat + 1;
        let end = flat + count;
        if end > total {
            return None;
        }
        entries.push(AnimeEntry {
            entry_order: entries.len() as i64 + 1,
            anilist_id: media.id,
            flat_start: start,
            flat_end: end,
            title_english: media.title.english.clone(),
            title_romaji: media.title.romaji.clone(),
            title_native: media.title.native.clone(),
            synonyms: media.synonyms.iter().take(16).cloned().collect(),
            episodes: media.episode_count(),
            season_year: media.air_year(),
        });
        flat = end;
        if flat == total {
            reached = true;
            break;
        }
    }
    if !reached {
        return None;
    }
    if !validate_entries(&entries, local) {
        return None;
    }
    Some(AnimeMapping { entries })
}

/// The shared validation for a fresh chain and a cached map: contiguous from
/// flat 1, ending exactly on the local total, and every local season boundary
/// either a chain boundary or covered by one entry that spans the next
/// boundary too.
fn validate_entries(entries: &[AnimeEntry], local: &LocalAnime) -> bool {
    let Some(total) = local.total() else {
        return false;
    };
    let Some(boundaries) = local.boundaries() else {
        return false;
    };
    let mut expected = 1i64;
    for entry in entries {
        if entry.flat_start != expected || entry.flat_end < entry.flat_start {
            return false;
        }
        expected = entry.flat_end + 1;
    }
    let Some(last) = entries.last() else {
        return false;
    };
    if last.flat_end != total {
        return false;
    }
    for boundary in &boundaries {
        if *boundary > total {
            return false;
        }
        if *boundary == total || entries.iter().any(|entry| entry.flat_end == *boundary) {
            continue;
        }
        let Some(index) = entries
            .iter()
            .position(|entry| entry.flat_start <= *boundary && *boundary < entry.flat_end)
        else {
            return false;
        };
        let Some(next) = boundaries.iter().find(|value| **value > *boundary) else {
            return false;
        };
        if *next > entries[index].flat_end {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anilist::models::{MediaTitle, RelationEdge, RelationNode, Relations};

    fn media(id: i64, name: &str, year: i64, episodes: Option<i64>) -> Media {
        Media {
            id,
            title: MediaTitle {
                romaji: Some(name.to_string()),
                english: Some(name.to_string()),
                native: None,
            },
            synonyms: Vec::new(),
            format: Some("TV".to_string()),
            episodes,
            season_year: Some(year),
            status: Some("FINISHED".to_string()),
            is_adult: Some(false),
            next_airing_episode: None,
            relations: None,
        }
    }

    fn local(title: &str, year: i64, seasons: &[i64]) -> LocalAnime {
        LocalAnime {
            title: title.to_string(),
            year,
            seasons: seasons.to_vec(),
        }
    }

    #[test]
    fn anchor_filters_adult_movie_and_year_then_takes_the_earliest() {
        let mut adult = media(1, "Hunter x Hunter", 2011, Some(10));
        adult.is_adult = Some(true);
        let movie = {
            let mut value = media(2, "Hunter x Hunter", 2011, Some(1));
            value.format = Some("MOVIE".to_string());
            value
        };
        let older = media(136, "Hunter x Hunter", 1999, Some(62));
        let newer = media(11061, "Hunter x Hunter", 2011, Some(148));
        let candidates = vec![adult, movie, newer, older];
        let picked = pick_anchor(&candidates, &local("Hunter x Hunter", 2011, &[62, 74, 12]))
            .expect("anchor");
        assert_eq!(picked.id, 11061);
        let picked =
            pick_anchor(&candidates, &local("Hunter x Hunter", 1999, &[62])).expect("1999 anchor");
        assert_eq!(picked.id, 136);

        // A title with a year outside the window is not the same show.
        assert!(pick_anchor(&candidates, &local("Hunter x Hunter", 2025, &[10])).is_none());
    }

    #[test]
    fn anchor_matches_a_synonym_and_folds_accents() {
        let mut entry = media(1735, "Naruto: Shippuuden", 2007, Some(500));
        entry.synonyms = vec!["Naruto Shippuden".to_string()];
        let picked = pick_anchor(&[entry], &local("Naruto Shippūden", 2007, &[32, 21, 18]))
            .expect("synonym anchor");
        assert_eq!(picked.id, 1735);
    }

    #[test]
    fn sequel_walk_ignores_alternative_edges() {
        let mut entry = media(11061, "Hunter x Hunter", 2011, Some(148));
        entry.relations = Some(Relations {
            edges: vec![RelationEdge {
                relation_type: "ALTERNATIVE".to_string(),
                node: RelationNode {
                    id: 136,
                    title: MediaTitle::default(),
                    format: Some("TV".to_string()),
                    episodes: Some(62),
                    season_year: Some(1999),
                    status: Some("FINISHED".to_string()),
                },
            }],
        });
        assert_eq!(sequel_id(&entry), None);
    }

    #[test]
    fn merged_entry_covers_several_local_seasons() {
        // Hunter x Hunter 2011: one entry of 148 covers local 62 + 74 + 12.
        let chain = vec![media(11061, "Hunter x Hunter", 2011, Some(148))];
        let mapping = build_mapping(&chain, &local("Hunter x Hunter", 2011, &[62, 74, 12]))
            .expect("merged mapping");
        assert_eq!(mapping.total(), 148);
        let (entry, episode) = mapping.entry_for_flat(63).expect("flat 63");
        assert_eq!(entry.anilist_id, 11061);
        assert_eq!(episode, 63);
        let (entry, episode) = mapping.entry_for_flat(137).expect("flat 137");
        assert_eq!(entry.anilist_id, 11061);
        assert_eq!(episode, 137);
    }

    #[test]
    fn split_chain_maps_bleach_tybw_parts() {
        // Bleach 269 (366) then TYBW 116674 (13), 159322 (13), 169755 (14),
        // 185874 (10). Local Bleach is S1 366 plus S2 50.
        let chain = vec![
            media(269, "Bleach", 2004, Some(366)),
            media(116674, "Bleach: Thousand-Year Blood War", 2022, Some(13)),
            media(
                159322,
                "Bleach: Thousand-Year Blood War - The Separation",
                2023,
                Some(13),
            ),
            media(
                169755,
                "Bleach: Thousand-Year Blood War - The Conflict",
                2024,
                Some(14),
            ),
            media(
                185874,
                "Bleach: Thousand-Year Blood War - The Calamity",
                2024,
                Some(10),
            ),
        ];
        let mapping =
            build_mapping(&chain, &local("Bleach", 2004, &[366, 50])).expect("bleach mapping");
        assert_eq!(mapping.total(), 416);

        let (entry, episode) = mapping.entry_for_flat(367).expect("flat 367");
        assert_eq!(entry.anilist_id, 116674);
        assert_eq!(episode, 1);
        let (entry, episode) = mapping.entry_for_flat(379).expect("flat 379");
        assert_eq!(entry.anilist_id, 116674);
        assert_eq!(episode, 13);
        let (entry, episode) = mapping.entry_for_flat(380).expect("flat 380");
        assert_eq!(entry.anilist_id, 159322);
        assert_eq!(episode, 1);
        let (entry, episode) = mapping.entry_for_flat(393).expect("flat 393");
        assert_eq!(entry.anilist_id, 169755);
        assert_eq!(episode, 1);
        let (entry, episode) = mapping.entry_for_flat(416).expect("flat 416");
        assert_eq!(entry.anilist_id, 185874);
        assert_eq!(episode, 10);
    }

    #[test]
    fn a_chain_that_does_not_end_on_the_local_total_is_rejected() {
        // Bleach's first entry alone is 366, short of the local 416.
        let chain = vec![media(269, "Bleach", 2004, Some(366))];
        assert!(build_mapping(&chain, &local("Bleach", 2004, &[366, 50])).is_none());
        // And a 500 episode entry overshoots a local total of 493.
        let chain = vec![media(1735, "Naruto Shippuden", 2007, Some(500))];
        assert!(build_mapping(&chain, &local("Naruto Shippuden", 2007, &[413, 80])).is_none());
    }

    #[test]
    fn a_boundary_that_splits_two_entries_is_rejected() {
        // Local says 366, then 10, then 40. The chain is 366, then 30, then
        // 20. The local boundary at 376 sits inside the second entry while
        // the next boundary is in the third: the two disagree about the split.
        let chain = vec![
            media(269, "Bleach", 2004, Some(366)),
            media(116674, "Bleach: Thousand-Year Blood War", 2022, Some(30)),
            media(
                159322,
                "Bleach: Thousand-Year Blood War - The Separation",
                2023,
                Some(20),
            ),
        ];
        assert!(build_mapping(&chain, &local("Bleach", 2004, &[366, 10, 40])).is_none());
        // The same counts with the boundary on the entry end are accepted.
        let chain = vec![
            media(269, "Bleach", 2004, Some(366)),
            media(116674, "Bleach: Thousand-Year Blood War", 2022, Some(10)),
            media(
                159322,
                "Bleach: Thousand-Year Blood War - The Separation",
                2023,
                Some(40),
            ),
        ];
        assert!(build_mapping(&chain, &local("Bleach", 2004, &[366, 10, 40])).is_some());
    }

    #[test]
    fn ongoing_entry_uses_its_next_airing_episode_as_the_total() {
        let mut entry = media(21, "One Piece", 1999, None);
        entry.status = Some("RELEASING".to_string());
        entry.next_airing_episode =
            Some(crate::anilist::models::NextAiringEpisode { episode: 1181 });
        assert_eq!(entry.episode_count(), Some(1180));
        let mapping = build_mapping(&[entry], &local("One Piece", 1999, &[1155, 25]))
            .expect("one piece mapping");
        let (entry, episode) = mapping.entry_for_flat(1156).expect("flat 1156");
        assert_eq!(entry.anilist_id, 21);
        assert_eq!(episode, 1156);
    }

    #[test]
    fn cached_map_is_revalidated_against_local_counts() {
        let chain = vec![
            media(269, "Bleach", 2004, Some(366)),
            media(116674, "Bleach: Thousand-Year Blood War", 2022, Some(50)),
        ];
        let mapping =
            build_mapping(&chain, &local("Bleach", 2004, &[366, 50])).expect("bleach mapping");
        assert!(mapping.fits(&local("Bleach", 2004, &[366, 50])));
        // A TMDB season edit invalidates the stored map.
        assert!(!mapping.fits(&local("Bleach", 2004, &[366, 49])));
        assert!(!mapping.fits(&local("Bleach", 2004, &[300, 50])));
    }

    #[test]
    fn unknown_season_count_refuses_the_mapping() {
        let chain = vec![media(269, "Bleach", 2004, Some(416))];
        assert!(build_mapping(&chain, &local("Bleach", 2004, &[366, 0])).is_none());
    }
}
