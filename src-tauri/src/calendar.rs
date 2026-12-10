use std::collections::HashSet;

use crate::db::now_secs;
use crate::domain::{CalendarEntryDto, CalendarInput, TitleSummary};
use crate::error::{AppError, AppResult};
use crate::tmdb::service::{AirDates, AirEpisode};

pub const DEFAULT_CALENDAR_DAYS: i64 = 7;
pub const MAX_CALENDAR_DAYS: i64 = 31;
pub const MAX_CALENDAR_SPAN_DAYS: i64 = 62;
pub const MAX_TIMEZONE_OFFSET_MINUTES: i64 = 840;

#[derive(Debug, Clone)]
pub struct CalendarWindow {
    pub from_days: i64,
    pub to_days: i64,
    pub from_date: String,
    pub to_date: String,
    pub start_utc: i64,
    pub end_utc: i64,
    pub timezone_offset_minutes: i64,
}

/// The window is inclusive of both local dates. The UTC bounds cover the whole
/// local window, so a caller can use them for cache invalidation or filtering.
pub fn build_window(input: &CalendarInput) -> AppResult<CalendarWindow> {
    build_window_at(input, now_secs())
}

fn build_window_at(input: &CalendarInput, now: i64) -> AppResult<CalendarWindow> {
    let offset = input.timezone_offset_minutes.unwrap_or(0);
    if !(-MAX_TIMEZONE_OFFSET_MINUTES..=MAX_TIMEZONE_OFFSET_MINUTES).contains(&offset) {
        return Err(AppError::validation(
            "The timezone offset must be between -840 and 840 minutes.",
        ));
    }

    let days = input.days.unwrap_or(DEFAULT_CALENDAR_DAYS);
    if !(1..=MAX_CALENDAR_DAYS).contains(&days) {
        return Err(AppError::validation(
            "A calendar window must be between 1 and 31 days.",
        ));
    }

    let today = local_day_from_utc(now, offset);
    let from = match input
        .from
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        Some(value) => parse_date(value)?,
        None => match input.to.as_deref().filter(|value| !value.trim().is_empty()) {
            Some(to) => parse_date(to)? - (days - 1),
            None => today,
        },
    };
    let to = match input.to.as_deref().filter(|value| !value.trim().is_empty()) {
        Some(value) => parse_date(value)?,
        None => from + (days - 1),
    };

    if from > to {
        return Err(AppError::validation(
            "The calendar start date must be before the end date.",
        ));
    }
    if to - from > MAX_CALENDAR_SPAN_DAYS {
        return Err(AppError::validation(
            "A calendar window is limited to 62 days.",
        ));
    }

    Ok(CalendarWindow {
        from_days: from,
        to_days: to,
        from_date: format_date(from),
        to_date: format_date(to),
        start_utc: local_day_start_utc(from, offset),
        end_utc: local_day_start_utc(to + 1, offset),
        timezone_offset_minutes: offset,
    })
}

/// Build the calendar entries from already fetched TMDB air dates. A missing or
/// invalid air date is skipped; nothing is invented.
pub fn build_entries(
    titles: Vec<(TitleSummary, AirDates)>,
    window: &CalendarWindow,
) -> Vec<CalendarEntryDto> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();

    for (title, air_dates) in titles {
        if let Some(last) = air_dates.last.as_ref() {
            push_entry(&mut entries, &mut seen, &title, last, "last", window, false);
        }
        if let Some(next) = air_dates.next.as_ref() {
            let Some(days) = next.air_date.as_deref().and_then(parse_date_opt) else {
                continue;
            };
            let beyond = days > window.to_days;
            if days < window.from_days && !beyond {
                continue;
            }
            push_entry(
                &mut entries,
                &mut seen,
                &title,
                next,
                "next",
                window,
                beyond,
            );
        }
    }

    entries.sort_by(|left, right| {
        left.beyond_window
            .cmp(&right.beyond_window)
            .then_with(|| left.airs_at.cmp(&right.airs_at))
            .then_with(|| left.title.title.cmp(&right.title.title))
            .then_with(|| left.season.cmp(&right.season))
            .then_with(|| left.episode.cmp(&right.episode))
    });
    entries
}

#[allow(clippy::too_many_arguments)]
fn push_entry(
    entries: &mut Vec<CalendarEntryDto>,
    seen: &mut HashSet<String>,
    title: &TitleSummary,
    episode: &AirEpisode,
    kind: &str,
    window: &CalendarWindow,
    beyond: bool,
) {
    let Some(air_date) = episode.air_date.as_deref() else {
        return;
    };
    let Some(days) = parse_date_opt(air_date) else {
        return;
    };
    if !beyond && !(window.from_days..=window.to_days).contains(&days) {
        return;
    }
    let episode_key = episode
        .tmdb_episode_id
        .map(|id| id.to_string())
        .unwrap_or_else(|| format!("s{}e{}", episode.season_number, episode.episode_number));
    let id = format!("{}:{}:{}:{}", title.id, kind, episode_key, air_date);
    if !seen.insert(id.clone()) {
        return;
    }
    entries.push(CalendarEntryDto {
        id,
        title: title.clone(),
        season: episode.season_number,
        episode: episode.episode_number,
        name: episode.name.clone(),
        overview: episode.overview.clone(),
        still_path: episode.still_path.clone(),
        air_date: air_date.to_string(),
        airs_at: days * 86_400,
        kind: kind.to_string(),
        beyond_window: beyond,
    });
}

pub fn parse_date(value: &str) -> AppResult<i64> {
    parse_date_opt(value).ok_or_else(|| {
        AppError::validation(format!(
            "The date {value} is not a valid calendar date. Use YYYY-MM-DD."
        ))
    })
}

pub fn parse_date_opt(value: &str) -> Option<i64> {
    let value = value.trim();
    let mut parts = value.split('-');
    let year = parts.next()?.parse::<i64>().ok()?;
    let month = parts.next()?.parse::<u32>().ok()?;
    let day = parts.next()?.parse::<u32>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    if !(1900..=2200).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let days = days_from_civil(year, month, day);
    let (check_year, check_month, check_day) = civil_from_days(days);
    if check_year != year || check_month != month || check_day != day {
        return None;
    }
    Some(days)
}

pub fn format_date(days: i64) -> String {
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

fn local_day_from_utc(now: i64, offset_minutes: i64) -> i64 {
    (now + offset_minutes * 60).div_euclid(86_400)
}

fn local_day_start_utc(days: i64, offset_minutes: i64) -> i64 {
    days * 86_400 - offset_minutes * 60
}

/// Howard Hinnant's civil calendar conversion. Days are counted from 1970-01-01.
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month = month as i64;
    let day = day as i64;
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let days = days + 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    let year = year + i64::from(month <= 2);
    (year, month as u32, day as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title(id: &str, name: &str) -> TitleSummary {
        TitleSummary {
            id: id.to_string(),
            title: name.to_string(),
            ..TitleSummary::default()
        }
    }

    fn episode(season: i64, number: i64, air_date: &str) -> AirEpisode {
        AirEpisode {
            tmdb_episode_id: Some(number),
            season_number: season,
            episode_number: number,
            name: format!("Episode {number}"),
            overview: String::new(),
            still_path: None,
            air_date: Some(air_date.to_string()),
        }
    }

    fn window(from: &str, to: &str, offset: i64) -> CalendarWindow {
        build_window_at(
            &CalendarInput {
                from: Some(from.to_string()),
                to: Some(to.to_string()),
                timezone_offset_minutes: Some(offset),
                ..CalendarInput::default()
            },
            0,
        )
        .expect("window")
    }

    #[test]
    fn local_day_window_uses_the_timezone_offset() {
        let window = window("2026-11-21", "2026-11-27", -300);
        assert_eq!(window.from_date, "2026-11-21");
        assert_eq!(window.to_date, "2026-11-27");
        // Local midnight in UTC-5 is 05:00 UTC.
        assert_eq!(window.start_utc, 1_795_237_200);
        assert_eq!(window.end_utc, 1_795_842_000);
    }

    #[test]
    fn a_day_window_starts_at_the_local_today() {
        let input = CalendarInput {
            days: Some(7),
            timezone_offset_minutes: Some(60),
            ..CalendarInput::default()
        };
        // 2026-11-21 23:30 UTC is 2026-11-22 00:30 at UTC+1.
        let window = build_window_at(&input, 1_795_303_800).expect("window");
        assert_eq!(window.from_date, "2026-11-22");
        assert_eq!(window.to_date, "2026-11-28");
    }

    #[test]
    fn invalid_dates_and_offsets_are_rejected() {
        for (from, to, offset) in [
            (Some("2026-02-30"), Some("2026-03-05"), 0),
            (Some("2026-11-28"), Some("2026-11-21"), 0),
            (Some("2026-11-21"), Some("2027-03-01"), 0),
        ] {
            let input = CalendarInput {
                from: from.map(str::to_string),
                to: to.map(str::to_string),
                timezone_offset_minutes: Some(offset),
                ..CalendarInput::default()
            };
            assert!(build_window_at(&input, 0).is_err());
        }
        let bad_offset = CalendarInput {
            timezone_offset_minutes: Some(900),
            ..CalendarInput::default()
        };
        assert!(build_window_at(&bad_offset, 0).is_err());
    }

    #[test]
    fn entries_use_tmdb_air_dates_and_split_beyond_the_week() {
        let window = window("2026-11-21", "2026-11-27", 0);
        let dates = AirDates {
            next: Some(episode(2, 4, "2026-11-24")),
            last: Some(episode(2, 3, "2026-11-20")),
        };
        let beyond = AirDates {
            next: Some(episode(5, 9, "2026-12-02")),
            last: None,
        };
        let invalid = AirDates {
            next: Some(episode(1, 1, "")),
            last: Some(episode(1, 0, "not-a-date")),
        };
        let entries = build_entries(
            vec![
                (title("a", "Alpha"), dates),
                (title("b", "Beta"), beyond),
                (title("c", "Gamma"), invalid),
            ],
            &window,
        );

        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].title.id, "a");
        assert_eq!(entries[0].kind, "next");
        assert_eq!(entries[0].air_date, "2026-11-24");
        assert!(!entries[0].beyond_window);
        assert_eq!(entries[1].title.id, "b");
        assert!(entries[1].beyond_window);
        assert_eq!(entries[1].air_date, "2026-12-02");
        assert!(entries.iter().all(|entry| entry.title.id != "c"));
    }

    #[test]
    fn last_episodes_inside_the_window_are_kept() {
        let window = window("2026-11-18", "2026-11-27", 0);
        let dates = AirDates {
            next: None,
            last: Some(episode(1, 8, "2026-11-20")),
        };
        let entries = build_entries(vec![(title("a", "Alpha"), dates)], &window);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].kind, "last");
        assert_eq!(
            entries[0].airs_at,
            parse_date("2026-11-20").unwrap() * 86_400
        );
    }
}
