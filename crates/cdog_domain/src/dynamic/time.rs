//! Moments relative to now: `{{$now +2h Europe/Berlin 'dd.MM.yyyy HH:mm'}}`.
//!
//! After the name follow, in any order and separated by spaces: shifts
//! (`+2h`, `-1d`), one time zone (`utc` or a name like `Europe/Berlin`; else
//! the computer's) and one format (`iso` or a pattern in single quotes).
//! `values.ts` of the Playwright export does the same in TypeScript.

use jiff::tz::TimeZone;
use jiff::{Span, ZonedDateTime};

/// Date and time as most APIs write them.
const DATE_TIME: &str = "yyyy-MM-ddTHH:mm:ss";
const DATE: &str = "yyyy-MM-dd";
/// With the distance to UTC.
const ISO: &str = "yyyy-MM-ddTHH:mm:ssXXX";
const ISO_MILLIS: &str = "yyyy-MM-ddTHH:mm:ss.SSSZ";
/// Digits a shift may have; enough for any use, too few to overflow.
const MAX_DIGITS: usize = 9;

/// Where a moment starts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Start {
    Now,
    /// Midnight of the current day.
    Today,
}

/// How a moment is written.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Format {
    Pattern(String),
    /// Seconds since 1970.
    Seconds,
    /// Milliseconds since 1970.
    Millis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unit {
    Second,
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
}

/// A moment relative to now and how it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moment {
    start: Start,
    shifts: Vec<(i64, Unit)>,
    /// `None`: the computer's.
    zone: Option<TimeZone>,
    format: Format,
}

impl Moment {
    /// The moment called `name` with what follows the name.
    pub(super) fn parse(name: &str, arguments: &str) -> Option<Self> {
        let pattern = |text: &str| Format::Pattern(text.to_owned());
        let (start, format, zone) = match name {
            "$now" => (Start::Now, pattern(DATE_TIME), None),
            "$today" => (Start::Today, pattern(DATE), None),
            "$timestamp" => (Start::Now, Format::Seconds, Some(TimeZone::UTC)),
            "$timestampMs" => (Start::Now, Format::Millis, Some(TimeZone::UTC)),
            "$isoTimestamp" => (Start::Now, pattern(ISO_MILLIS), Some(TimeZone::UTC)),
            _ => return None,
        };
        let is_free = zone.is_none();
        let mut moment = Self {
            start,
            shifts: Vec::new(),
            zone,
            format,
        };
        let mut chosen_format = None;
        for word in words(arguments)? {
            if let Some(shift) = shift(word) {
                moment.shifts.push(shift);
            } else if !is_free {
                // These have a fixed form; they can only be shifted.
                return None;
            } else if let Some(format) = format_of(word) {
                if chosen_format.replace(format).is_some() {
                    return None;
                }
            } else if moment.zone.replace(zone_of(word)?).is_some() {
                return None;
            }
        }
        if let Some(format) = chosen_format {
            moment.format = pattern(format);
        }
        Some(moment)
    }

    /// The moment as text, seen from `now`; `None` if it is out of range.
    pub(super) fn text(&self, now: &ZonedDateTime) -> Option<String> {
        let mut at = match &self.zone {
            Some(zone) => now.with_time_zone(zone.clone()),
            None => now.clone(),
        };
        if self.start == Start::Today {
            at = at.start_of_day().ok()?;
        }
        for (count, unit) in &self.shifts {
            at = at.checked_add(span(*count, *unit)?).ok()?;
        }
        Some(match &self.format {
            Format::Pattern(pattern) => write(&at, pattern),
            Format::Seconds => at
                .timestamp()
                .as_millisecond()
                .div_euclid(1_000)
                .to_string(),
            Format::Millis => at.timestamp().as_millisecond().to_string(),
        })
    }
}

/// `text` split at spaces, a part in single quotes staying one word with its
/// quotes; `None` if a quote is not closed.
fn words(text: &str) -> Option<Vec<&str>> {
    let mut words = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        let end = if let Some(quoted) = rest.strip_prefix('\'') {
            quoted.find('\'')? + 2
        } else {
            rest.find(char::is_whitespace).unwrap_or(rest.len())
        };
        words.push(&rest[..end]);
        rest = rest[end..].trim_start();
    }
    Some(words)
}

fn shift(word: &str) -> Option<(i64, Unit)> {
    let sign = match word.chars().next()? {
        '+' => 1,
        '-' => -1,
        _ => return None,
    };
    let amount = &word[1..];
    let digits = amount.find(|c: char| !c.is_ascii_digit())?;
    if digits > MAX_DIGITS {
        return None;
    }
    let count: i64 = amount[..digits].parse().ok()?;
    let unit = match &amount[digits..] {
        "s" => Unit::Second,
        "m" => Unit::Minute,
        "h" => Unit::Hour,
        "d" => Unit::Day,
        "w" => Unit::Week,
        "mo" => Unit::Month,
        "y" => Unit::Year,
        _ => return None,
    };
    Some((sign * count, unit))
}

fn span(count: i64, unit: Unit) -> Option<Span> {
    let span = Span::new();
    match unit {
        Unit::Second => span.try_seconds(count),
        Unit::Minute => span.try_minutes(count),
        Unit::Hour => span.try_hours(count),
        Unit::Day => span.try_days(count),
        Unit::Week => span.try_weeks(count),
        Unit::Month => span.try_months(count),
        Unit::Year => span.try_years(count),
    }
    .ok()
}

fn format_of(word: &str) -> Option<&str> {
    if word == "iso" {
        return Some(ISO);
    }
    word.strip_prefix('\'')?.strip_suffix('\'')
}

fn zone_of(word: &str) -> Option<TimeZone> {
    if word.eq_ignore_ascii_case("utc") {
        return Some(TimeZone::UTC);
    }
    TimeZone::get(word).ok()
}

/// `at` written by `pattern`; what is no field of it stays as it is.
fn write(at: &ZonedDateTime, pattern: &str) -> String {
    let fields = [
        ("yyyy", format!("{:04}", at.year())),
        ("yy", format!("{:02}", at.year().rem_euclid(100))),
        ("MM", format!("{:02}", at.month())),
        ("dd", format!("{:02}", at.day())),
        ("HH", format!("{:02}", at.hour())),
        ("mm", format!("{:02}", at.minute())),
        ("ss", format!("{:02}", at.second())),
        ("SSS", format!("{:03}", at.millisecond())),
        ("XXX", offset(at)),
    ];
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(next) = rest.chars().next() {
        if let Some((name, value)) = fields.iter().find(|(name, _)| rest.starts_with(name)) {
            out.push_str(value);
            rest = &rest[name.len()..];
        } else {
            out.push(next);
            rest = &rest[next.len_utf8()..];
        }
    }
    out
}

/// The distance to UTC: `+02:00`, `Z` for none.
fn offset(at: &ZonedDateTime) -> String {
    let minutes = at.offset().seconds() / 60;
    if minutes == 0 {
        return "Z".into();
    }
    let sign = if minutes < 0 { '-' } else { '+' };
    let minutes = minutes.abs();
    format!("{sign}{:02}:{:02}", minutes / 60, minutes % 60)
}
