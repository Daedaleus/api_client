//! Dynamic values: `{{$uuid}}`, `{{$now +2h}}` … are made anew every time
//! they are filled in. The names other API clients use are understood, too.
//! Clock and random source are passed in.
//!
//! - this file: [`DynamicValue`], random values and [`fill`].
//! - `time`: moments relative to now.

mod time;

use jiff::ZonedDateTime;
use uuid::Builder;

pub use time::Moment;

use crate::environment::{UnresolvedVariable, interpolate};

/// `$randomInt` without a range: 0 to this.
const RANDOM_INT_MAX: i64 = 1_000;
/// The largest number JavaScript can count to, so scripts get it exactly.
const RANDOM_INT_LIMIT: i64 = 9_007_199_254_740_991;
/// `$randomString` without a length.
const RANDOM_STRING_LENGTH: usize = 16;
const RANDOM_STRING_LIMIT: usize = 10_000;
/// Characters before the `@` of `$randomEmail`, after `user-`.
const EMAIL_LENGTH: usize = 10;
const LETTERS_AND_DIGITS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";

/// A dynamic value and what it is made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DynamicValue {
    /// A random UUID (version 4).
    Uuid,
    /// A moment relative to now.
    Moment(Moment),
    /// A whole number in this range, both ends included.
    RandomInt(i64, i64),
    /// This many lower-case letters and digits.
    RandomString(usize),
    /// An address at `example.com`, which no one can receive mail at.
    RandomEmail,
}

impl DynamicValue {
    /// The value called `text`: a name with its `$`, and what follows it.
    #[must_use]
    pub fn named(text: &str) -> Option<Self> {
        let (name, arguments) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
        let mut numbers = arguments.split_whitespace();
        let value = match name {
            "$uuid" | "$guid" | "$randomUUID" => Self::Uuid,
            "$randomInt" => match (numbers.next(), numbers.next()) {
                (None, _) => Self::RandomInt(0, RANDOM_INT_MAX),
                (Some(min), Some(max)) => {
                    let (min, max): (i64, i64) = (min.parse().ok()?, max.parse().ok()?);
                    let allowed = -RANDOM_INT_LIMIT..=RANDOM_INT_LIMIT;
                    if min > max || !allowed.contains(&min) || !allowed.contains(&max) {
                        return None;
                    }
                    Self::RandomInt(min, max)
                }
                _ => return None,
            },
            "$randomString" => {
                let length = numbers
                    .next()
                    .map_or(Ok(RANDOM_STRING_LENGTH), str::parse)
                    .ok()?;
                if !(1..=RANDOM_STRING_LIMIT).contains(&length) {
                    return None;
                }
                Self::RandomString(length)
            }
            "$randomEmail" => Self::RandomEmail,
            _ => return Moment::parse(name, arguments).map(Self::Moment),
        };
        // Nothing may be left over.
        numbers.next().is_none().then_some(value)
    }

    /// The value at `now` with bytes from `random`; `None` if a moment is out
    /// of range.
    #[must_use]
    pub fn value(&self, now: &ZonedDateTime, random: impl Fn(&mut [u8])) -> Option<String> {
        let letters = |length: usize| -> String {
            let mut bytes = vec![0; length];
            random(&mut bytes);
            bytes
                .iter()
                .map(|byte| {
                    char::from(LETTERS_AND_DIGITS[usize::from(*byte) % LETTERS_AND_DIGITS.len()])
                })
                .collect()
        };
        Some(match self {
            Self::Uuid => {
                let mut bytes = [0; 16];
                random(&mut bytes);
                Builder::from_random_bytes(bytes).into_uuid().to_string()
            }
            Self::Moment(moment) => moment.text(now)?,
            Self::RandomInt(min, max) => {
                let mut bytes = [0; 8];
                random(&mut bytes);
                let count = min.abs_diff(*max) + 1;
                min.checked_add_unsigned(u64::from_le_bytes(bytes) % count)?
                    .to_string()
            }
            Self::RandomString(length) => letters(*length),
            Self::RandomEmail => format!("user-{}@example.com", letters(EMAIL_LENGTH)),
        })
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
    make: impl Fn(&DynamicValue) -> Option<String>,
) -> Result<String, UnresolvedVariable> {
    interpolate(text, |name| {
        lookup(name)
            .map(str::to_owned)
            .or_else(|| DynamicValue::named(name).and_then(|value| make(&value)))
    })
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
#[path = "../tests/dynamic.rs"]
mod tests;
