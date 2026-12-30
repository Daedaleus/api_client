//! Dynamic values: `{{$uuid}}`, `{{$timestamp}}` … are made anew every time
//! they are filled in. The names other API clients use are understood, too.
//! Clock and random source are passed in.

use uuid::Builder;

use crate::environment::{UnresolvedVariable, interpolate};

const MILLIS_PER_SECOND: i64 = 1_000;
const SECONDS_PER_DAY: i64 = 86_400;
/// `$randomInt` is below this.
const RANDOM_INT_END: u32 = 1_001;

/// A kind of dynamic value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicValue {
    /// A random UUID (version 4).
    Uuid,
    /// Seconds since 1970 (UTC).
    Timestamp,
    /// The date and time in ISO 8601 (UTC) with milliseconds.
    IsoTimestamp,
    /// A whole number from 0 to 1000.
    RandomInt,
}

impl DynamicValue {
    /// The value called `name` (with its `$`).
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "$uuid" | "$guid" | "$randomUUID" => Self::Uuid,
            "$timestamp" => Self::Timestamp,
            "$isoTimestamp" => Self::IsoTimestamp,
            "$randomInt" => Self::RandomInt,
            _ => return None,
        })
    }

    /// The value at `now` (milliseconds since 1970, UTC) from `random` bytes.
    #[must_use]
    pub fn value(self, now: i64, random: [u8; 16]) -> String {
        match self {
            Self::Uuid => Builder::from_random_bytes(random).into_uuid().to_string(),
            Self::Timestamp => now.div_euclid(MILLIS_PER_SECOND).to_string(),
            Self::IsoTimestamp => iso_timestamp(now),
            Self::RandomInt => {
                let [a, b, c, d, ..] = random;
                (u32::from_le_bytes([a, b, c, d]) % RANDOM_INT_END).to_string()
            }
        }
    }
}

/// Replaces every `{{name}}` in `text`: a variable by what `lookup` knows,
/// else a dynamic value by what `make` makes for it.
///
/// # Errors
/// [`UnresolvedVariable`] for the first name that is neither.
pub fn fill<'a>(
    text: &str,
    lookup: impl Fn(&str) -> Option<&'a str>,
    make: impl Fn(DynamicValue) -> String,
) -> Result<String, UnresolvedVariable> {
    interpolate(text, |name| {
        lookup(name)
            .map(str::to_owned)
            .or_else(|| DynamicValue::named(name).map(&make))
    })
}

fn iso_timestamp(now: i64) -> String {
    let seconds = now.div_euclid(MILLIS_PER_SECOND);
    let (year, month, day) = civil_from_days(seconds.div_euclid(SECONDS_PER_DAY));
    let of_day = seconds.rem_euclid(SECONDS_PER_DAY);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        of_day / 3_600,
        of_day % 3_600 / 60,
        of_day % 60,
        now.rem_euclid(MILLIS_PER_SECOND)
    )
}

/// Year, month and day of a day count since 1970-01-01 (Howard Hinnant's
/// `civil_from_days`).
#[must_use]
pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
#[path = "tests/dynamic.rs"]
mod tests;
