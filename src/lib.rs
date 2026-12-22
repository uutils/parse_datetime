// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.
//! A Rust crate for parsing human-readable relative time strings and
//! human-readable datetime strings.
//! The function supports the following formats for time:
//!
//! * ISO formats
//! * timezone offsets, e.g., "UTC-0100"
//! * unix timestamps, e.g., "@12"
//! * relative time to now, e.g. "+1 hour"
//!
use std::error::Error;
use std::fmt::{self, Display};

use jiff::ZonedDateTime;

mod extended;
mod items;

pub use extended::{DateParts, ExtendedDateTime, TimeParts};

/// Maximum year accepted by GNU `date`.
pub const GNU_MAX_YEAR: u32 = 2_147_485_547;

/// Parsed datetime output.
///
/// - [`ParsedDateTime::InRange`] contains a standard [`jiff::ZonedDateTime`] value.
/// - [`ParsedDateTime::Extended`] contains an out-of-range year representation
///   (for example, years greater than `9999`) that cannot be represented by
///   `jiff::ZonedDateTime`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedDateTime {
    InRange(ZonedDateTime),
    Extended(ExtendedDateTime),
}

impl ParsedDateTime {
    pub fn as_zoned(&self) -> Option<&ZonedDateTime> {
        match self {
            ParsedDateTime::InRange(z) => Some(z),
            ParsedDateTime::Extended(_) => None,
        }
    }

    pub fn into_zoned(self) -> Option<ZonedDateTime> {
        match self {
            ParsedDateTime::InRange(z) => Some(z),
            ParsedDateTime::Extended(_) => None,
        }
    }

    /// Returns the number of seconds since the Unix epoch, using floor
    /// division (rounding toward negative infinity).
    ///
    /// This matches the behavior of GNU `date +%s` for negative fractional
    /// timestamps. For example, a timestamp of −1.5 seconds returns −2
    /// (not −1 as truncation toward zero would give).
    ///
    /// Note: `jiff::Timestamp::as_second()` uses truncation toward zero,
    /// which differs from the POSIX/GNU convention for `%s`. This method
    /// corrects for that.
    pub fn unix_epoch_second(&self) -> i64 {
        match self {
            ParsedDateTime::InRange(z) => {
                let ts = z.timestamp();
                let s = ts.as_second();
                let ns = ts.subsec_nanosecond();
                // jiff stores negative fractional timestamps with a negative
                // subsec_nanosecond (e.g. -1.5s → as_second=-1, subsec=-500ms).
                // Floor semantics require subtracting 1 from the second when
                // the nanosecond component is negative.
                if ns < 0 {
                    s - 1
                } else {
                    s
                }
            }
            ParsedDateTime::Extended(ext) => ext.unix_seconds(),
        }
    }

    /// Returns the sub-second nanosecond component, always in `0..1_000_000_000`.
    ///
    /// This is the complement of [`unix_epoch_second`](Self::unix_epoch_second):
    /// the full timestamp equals `unix_epoch_second() + subsec_nanosecond() / 1e9`.
    ///
    /// For negative fractional timestamps the nanosecond is re-normalized to be
    /// non-negative (matching the GNU `timespec` convention).
    pub fn subsec_nanosecond(&self) -> i32 {
        match self {
            ParsedDateTime::InRange(z) => {
                let ns = z.timestamp().subsec_nanosecond();
                if ns < 0 {
                    1_000_000_000 + ns
                } else {
                    ns
                }
            }
            ParsedDateTime::Extended(_) => 0,
        }
    }

    /// Unwraps the `InRange` variant, panicking if this is an `Extended` value.
    ///
    /// This is a convenience for contexts where the caller is certain the result
    /// is in range (e.g., tests). Prefer [`into_zoned`](Self::into_zoned) or
    /// pattern matching in production code.
    pub fn expect_in_range(self) -> ZonedDateTime {
        self.into_zoned()
            .expect("ParsedDateTime is not representable as jiff::ZonedDateTime")
    }
}

impl fmt::Display for ParsedDateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParsedDateTime::InRange(z) => {
                let ns = z.datetime().time().subsec_nanosecond();
                if ns != 0 {
                    write!(f, "{}", z.strftime("%Y-%m-%d %H:%M:%S%.9f%:z"))
                } else {
                    write!(f, "{}", z.strftime("%Y-%m-%d %H:%M:%S%:z"))
                }
            }
            ParsedDateTime::Extended(dt) => write!(f, "{dt}"),
        }
    }
}

/// An `Extended` value never compares equal to a `ZonedDateTime`.
impl PartialEq<ZonedDateTime> for ParsedDateTime {
    fn eq(&self, other: &ZonedDateTime) -> bool {
        match self {
            ParsedDateTime::InRange(z) => z == other,
            ParsedDateTime::Extended(_) => false,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum ParseDateTimeError {
    InvalidInput,
}

impl Display for ParseDateTimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseDateTimeError::InvalidInput => write!(f, "Invalid input string"),
        }
    }
}

impl Error for ParseDateTimeError {}

impl From<items::error::Error> for ParseDateTimeError {
    fn from(_: items::error::Error) -> Self {
        ParseDateTimeError::InvalidInput
    }
}

/// Parses a time string and returns a [`ParsedDateTime`] representing the
/// absolute time of the string.
///
/// # Arguments
///
/// * `input` - A string slice representing the time.
///
/// # Examples
///
/// ```
/// use parse_datetime::{parse_datetime, ParsedDateTime};
///
/// let time = parse_datetime("2023-06-03 12:00:01Z").unwrap();
/// match time {
///     ParsedDateTime::InRange(z) => {
///         assert_eq!(z.strftime("%F %T").to_string(), "2023-06-03 12:00:01");
///     }
///     ParsedDateTime::Extended(_) => unreachable!("unexpected for this input"),
/// }
/// ```
///
///
/// # Returns
///
/// * `Ok(ParsedDateTime)` - If the input string can be parsed as a time
/// * `Err(ParseDateTimeError)` - If the input string cannot be parsed
///
/// # Errors
///
/// This function will return `Err(ParseDateTimeError::InvalidInput)` if the
/// input string cannot be parsed.
pub fn parse_datetime<S: AsRef<str> + Clone>(
    input: S,
) -> Result<ParsedDateTime, ParseDateTimeError> {
    items::parse_at_local(input).map_err(|e| e.into())
}

/// Parses a time string at a specific date and returns a [`ParsedDateTime`]
/// representing the absolute time of the string.
///
/// # Arguments
///
/// * date - The date represented in local time
/// * `input` - A string slice representing the time.
///
/// # Examples
///
/// ```
/// use jiff::ZonedDateTime;
/// use parse_datetime::{parse_datetime_at_date, ParsedDateTime};
///
///  let now = ZonedDateTime::now();
///  let after = parse_datetime_at_date(now, "2024-09-13UTC +3 days").unwrap();
///
///  match after {
///      ParsedDateTime::InRange(z) => assert_eq!("2024-09-16", z.strftime("%F").to_string()),
///      ParsedDateTime::Extended(_) => unreachable!("unexpected for this input"),
///  }
/// ```
///
/// # Returns
///
/// * `Ok(ParsedDateTime)` - If the input string can be parsed as a time
/// * `Err(ParseDateTimeError)` - If the input string cannot be parsed
///
/// # Errors
///
/// This function will return `Err(ParseDateTimeError::InvalidInput)` if the
/// input string cannot be parsed.
pub fn parse_datetime_at_date<S: AsRef<str> + Clone>(
    date: ZonedDateTime,
    input: S,
) -> Result<ParsedDateTime, ParseDateTimeError> {
    items::parse_at_date(date, input).map_err(|e| e.into())
}

/// Where the parser found a fixed UTC offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum OffsetSource {
    /// An offset attached to a time, as in `12:30+05:30`.
    Time,
    /// A separate zone item, as in `12:30 UTC`.
    Zone,
}

/// One relative adjustment in a [`ParseTrace`].
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct RelativeAdjustment {
    /// The span requested by the input.
    pub span: jiff::Span,
    /// The date and time after applying the span, including calendar overflow.
    pub after: ZonedDateTime,
}

/// How an in-range calendar expression was resolved.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ParseTrace {
    /// Resolved date and time before applying any relative items.
    pub start: ZonedDateTime,
    /// Whether the input supplied a calendar date.
    pub has_date: bool,
    /// Whether the input supplied a time of day, including explicit midnight.
    pub has_time: bool,
    /// Weekday and ordinal, even when ignored because of a calendar date.
    pub weekday: Option<(jiff::civil::Weekday, i32)>,
    /// Source of a fixed offset, if one was supplied.
    pub offset: Option<OffsetSource>,
    /// Relative adjustments in the order they were applied.
    pub adjustments: Vec<RelativeAdjustment>,
}

/// Parse an expression like [`parse_datetime_at_date`] and record how it was resolved.
///
/// The trace is absent for epoch timestamps and expressions that require
/// extended-year arithmetic, even if the final date is back in range.
/// Use [`parse_datetime_at_date`] to skip collecting these steps.
///
/// # Examples
///
/// ```
/// use jiff::{civil::date, tz::TimeZone};
/// use parse_datetime::parse_datetime_at_date_with_trace;
///
/// let base = date(2024, 1, 31).at(0, 0, 0, 0).to_zoned_datetime(TimeZone::UTC)?;
/// let (result, trace) = parse_datetime_at_date_with_trace(base, "1 month 1 day")?;
/// let trace = trace.unwrap();
/// assert_eq!(trace.start.date(), date(2024, 1, 31));
/// let month = &trace.adjustments[0];
/// assert_eq!(month.span.get_months(), 1);
/// assert_eq!(month.after.date(), date(2024, 3, 2));
/// assert_eq!(result.as_zoned().unwrap().date(), date(2024, 3, 3));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// Returns [`ParseDateTimeError::InvalidInput`] if the expression cannot be parsed.
pub fn parse_datetime_at_date_with_trace(
    date: ZonedDateTime,
    input: impl AsRef<str>,
) -> Result<(ParsedDateTime, Option<ParseTrace>), ParseDateTimeError> {
    Ok(items::parse_at_date_with_trace(date, input.as_ref())?)
}

#[cfg(test)]
mod tests {
    use jiff::{
        civil::{date, time, Time, Weekday},
        ToSpan, ZonedDateTime,
    };

    use crate::parse_datetime;

    #[cfg(test)]
    mod iso_8601 {
        use crate::parse_datetime;

        static TEST_TIME: i64 = 1613371067;

        #[test]
        fn test_t_sep() {
            let dt = "2021-02-15T06:37:47 +0000";
            let actual = parse_datetime(dt).unwrap().expect_in_range();
            assert_eq!(actual.timestamp().as_second(), TEST_TIME);
        }

        #[test]
        fn test_space_sep() {
            let dt = "2021-02-15 06:37:47 +0000";
            let actual = parse_datetime(dt).unwrap().expect_in_range();
            assert_eq!(actual.timestamp().as_second(), TEST_TIME);
        }

        #[test]
        fn test_space_sep_offset() {
            let dt = "2021-02-14 22:37:47 -0800";
            let actual = parse_datetime(dt).unwrap().expect_in_range();
            assert_eq!(actual.timestamp().as_second(), TEST_TIME);
        }

        #[test]
        fn test_t_sep_offset() {
            let dt = "2021-02-14T22:37:47 -0800";
            let actual = parse_datetime(dt).unwrap().expect_in_range();
            assert_eq!(actual.timestamp().as_second(), TEST_TIME);
        }

        #[test]
        fn test_t_sep_single_digit_offset_no_space() {
            let dt = "2021-02-14T22:37:47-8";
            let actual = parse_datetime(dt).unwrap().expect_in_range();
            assert_eq!(actual.timestamp().as_second(), TEST_TIME);
        }

        #[test]
        fn invalid_formats() {
            let invalid_dts = vec![
                "NotADate",
                "202104",
                "202104-12T22:37:47",
                "a774e26sec", // 774e26 is not a valid seconds value (we don't accept E-notation)
                "12.",        // Invalid floating point number
            ];
            for dt in invalid_dts {
                assert!(
                    parse_datetime(dt).is_err(),
                    "Expected error for input: {}",
                    dt
                );
            }
        }

        #[test]
        fn test_epoch_seconds() {
            let dt = "@1613371067";
            let actual = parse_datetime(dt).unwrap().expect_in_range();
            assert_eq!(actual.timestamp().as_second(), TEST_TIME);
        }

        // #[test]
        // fn test_epoch_seconds_non_utc() {
        //     env::set_var("TZ", "EST");
        //     let dt = "@1613371067";
        //     let actual = parse_datetime(dt).unwrap();
        //     assert_eq!(actual.timestamp().as_second(), TEST_TIME);
        // }
    }

    #[cfg(test)]
    mod calendar_date_items {
        use jiff::{
            civil::{date, time},
            ZonedDateTime,
        };

        use crate::parse_datetime;

        #[test]
        fn single_digit_month_day() {
            let expected = ZonedDateTime::now()
                .with()
                .date(date(1987, 5, 7))
                .time(time(0, 0, 0, 0))
                .build()
                .unwrap();

            assert_eq!(parse_datetime("1987-05-07").unwrap(), expected);
            assert_eq!(parse_datetime("1987-5-07").unwrap(), expected);
            assert_eq!(parse_datetime("1987-05-7").unwrap(), expected);
            assert_eq!(parse_datetime("1987-5-7").unwrap(), expected);
            assert_eq!(parse_datetime("5/7/1987").unwrap(), expected);
            assert_eq!(parse_datetime("5/07/1987").unwrap(), expected);
            assert_eq!(parse_datetime("05/7/1987").unwrap(), expected);
            assert_eq!(parse_datetime("05/07/1987").unwrap(), expected);
        }

        #[test]
        fn month_abbreviation_with_period() {
            let months = [
                "jan.", "feb.", "mar.", "apr.", "may.", "jun.", "jul.", "aug.", "sep.", "oct.",
                "nov.", "dec.",
            ];
            for (i, month) in months.iter().enumerate() {
                let input = format!("{month} 5 2024");
                let actual = parse_datetime(&input).unwrap().expect_in_range();
                let expected = format!("2024-{:02}-05 00:00:00", i + 1);
                assert_eq!(actual.strftime("%F %T").to_string(), expected, "{input}");
            }

            for input in ["sept. 5 2024", "june. 5 2024", "jan.. 5 2024"] {
                assert!(parse_datetime(input).is_err(), "{input}");
            }
        }
    }

    #[cfg(test)]
    mod offsets {
        use jiff::{civil::DateTime, tz, ZonedDateTime};

        use crate::parse_datetime;

        #[test]
        fn test_positive_offsets() {
            let offsets = vec![
                "UTC+07:00",
                "UTC+0700",
                "UTC+07",
                "Z+07:00",
                "Z+0700",
                "Z+07",
            ];

            let expected = format!("{}{}", ZonedDateTime::now().strftime("%Y%m%d"), "0000+0700");
            for offset in offsets {
                let actual = parse_datetime(offset).unwrap().expect_in_range();
                assert_eq!(expected, actual.strftime("%Y%m%d%H%M%z").to_string());
            }
        }

        #[test]
        fn test_partial_offset() {
            let offsets = vec!["UTC+00:15", "UTC+0015", "Z+00:15", "Z+0015"];
            let expected = format!("{}{}", ZonedDateTime::now().strftime("%Y%m%d"), "0000+0015");
            for offset in offsets {
                let actual = parse_datetime(offset).unwrap().expect_in_range();
                assert_eq!(expected, actual.strftime("%Y%m%d%H%M%z").to_string());
            }
        }

        #[test]
        fn test_datetime_with_offset() {
            let actual = parse_datetime("1997-01-19 08:17:48 +2").unwrap();
            let expected = "1997-01-19 08:17:48"
                .parse::<DateTime>()
                .unwrap()
                .to_zoned_datetime(tz::TimeZone::fixed(tz::offset(2)))
                .unwrap();
            assert_eq!(actual, expected);
        }

        #[test]
        fn test_datetime_with_timezone() {
            let actual = parse_datetime("1997-01-19 08:17:48 BRT").unwrap();
            let expected = "1997-01-19 08:17:48"
                .parse::<DateTime>()
                .unwrap()
                .to_zoned_datetime(tz::TimeZone::fixed(tz::offset(-3)))
                .unwrap();
            assert_eq!(actual, expected);
        }

        #[test]
        fn offset_overflow() {
            assert!(parse_datetime("m+25").is_err());
            assert!(parse_datetime("24:00").is_err());
        }
    }

    #[cfg(test)]
    mod relative_time {
        use crate::parse_datetime;

        #[test]
        fn test_positive_offsets() {
            let relative_times = vec![
                "today",
                "yesterday",
                "1 minute",
                "3 hours",
                "1 year 3 months",
            ];

            for relative_time in relative_times {
                assert!(parse_datetime(relative_time).is_ok());
            }
        }

        #[test]
        fn integer_seconds_offset() {
            let dt = "0 + 0 seconds";
            assert!(parse_datetime(dt).is_ok());
        }

        #[test]
        fn integer_seconds_offset_spaceless() {
            let dt = "0+0 seconds";
            assert!(parse_datetime(dt).is_ok());
        }

        #[test]
        fn floating_seconds_offset() {
            let dt = "0 + 0.0 seconds";
            assert!(parse_datetime(dt).is_ok());
        }

        #[test]
        fn floating_seconds_offset_spaceless() {
            let dt = "0+0.0 seconds";
            assert!(parse_datetime(dt).is_ok());
        }

        #[test]
        fn floating_seconds_offset_from_now() {
            let dt = "now  +  1.5 seconds";
            assert!(parse_datetime(dt).is_ok());
        }

        #[test]
        fn floating_seconds_offset_from_tomorrow_spaceless() {
            let dt = "tomorrow+1.5 seconds";
            assert!(parse_datetime(dt).is_ok());
        }
    }

    #[cfg(test)]
    mod weekday {
        use jiff::{civil::DateTime, tz::TimeZone, ZonedDateTime};

        use crate::parse_datetime_at_date;

        fn get_formatted_date(date: &ZonedDateTime, weekday: &str) -> String {
            let result = parse_datetime_at_date(date.clone(), weekday)
                .unwrap()
                .expect_in_range();

            result.strftime("%F %T %9f").to_string()
        }

        #[test]
        fn test_weekday() {
            // add some constant hours and minutes and seconds to check its reset
            let date = "2023-02-28 10:12:03"
                .parse::<DateTime>()
                .unwrap()
                .to_zoned_datetime(TimeZone::system())
                .unwrap();

            // 2023-2-28 is tuesday
            assert_eq!(
                get_formatted_date(&date, "tuesday"),
                "2023-02-28 00:00:00 000000000"
            );

            // 2023-3-01 is wednesday
            assert_eq!(
                get_formatted_date(&date, "wed"),
                "2023-03-01 00:00:00 000000000"
            );

            assert_eq!(
                get_formatted_date(&date, "thu"),
                "2023-03-02 00:00:00 000000000"
            );

            assert_eq!(
                get_formatted_date(&date, "fri"),
                "2023-03-03 00:00:00 000000000"
            );

            assert_eq!(
                get_formatted_date(&date, "sat"),
                "2023-03-04 00:00:00 000000000"
            );

            assert_eq!(
                get_formatted_date(&date, "sun"),
                "2023-03-05 00:00:00 000000000"
            );
        }

        #[test]
        fn test_weekday_with_text_ordinal() {
            let date = "2023-02-28 10:12:03"
                .parse::<DateTime>()
                .unwrap()
                .to_zoned_datetime(TimeZone::system())
                .unwrap();

            assert_eq!(
                get_formatted_date(&date, "eighth monday"),
                "2023-04-24 00:00:00 000000000"
            );
        }

        #[test]
        fn test_weekday_abbreviation_with_period() {
            let date = "2023-02-28 10:12:03"
                .parse::<DateTime>()
                .unwrap()
                .to_zoned_datetime(TimeZone::system())
                .unwrap();

            for (weekday, expected) in [
                ("mon.", "2023-03-06 00:00:00 000000000"),
                ("tue.", "2023-02-28 00:00:00 000000000"),
                ("wed.", "2023-03-01 00:00:00 000000000"),
                ("thu.", "2023-03-02 00:00:00 000000000"),
                ("fri.", "2023-03-03 00:00:00 000000000"),
                ("sat.", "2023-03-04 00:00:00 000000000"),
                ("sun.", "2023-03-05 00:00:00 000000000"),
            ] {
                assert_eq!(get_formatted_date(&date, weekday), expected, "{weekday}");
            }

            for (input, expected) in [
                ("wed., 2024-01-03", "2024-01-03 00:00:00"),
                ("mon., 2024-01-03", "2024-01-03 00:00:00"),
            ] {
                let actual = crate::parse_datetime(input).unwrap().expect_in_range();
                assert_eq!(actual.strftime("%F %T").to_string(), expected, "{input}");
            }
        }
    }

    #[cfg(test)]
    mod timestamp {
        use jiff::Timestamp;

        use crate::parse_datetime;

        #[test]
        fn test_positive_and_negative_offsets() {
            let offsets: Vec<i64> = vec![
                0, 1, 2, 10, 100, 150, 2000, 1234400000, 1334400000, 1692582913, 2092582910,
            ];

            for offset in offsets {
                // positive offset
                let time = Timestamp::from_second(offset).unwrap();
                let dt = parse_datetime(format!("@{offset}"))
                    .unwrap()
                    .expect_in_range();
                assert_eq!(dt.timestamp(), time);

                // negative offset
                let time = Timestamp::from_second(-offset).unwrap();
                let dt = parse_datetime(format!("@-{offset}"))
                    .unwrap()
                    .expect_in_range();
                assert_eq!(dt.timestamp(), time);
            }
        }
    }

    /// Used to test example code presented in the README.
    mod readme_test {
        use jiff::{civil::DateTime, tz::TimeZone};

        use crate::parse_datetime;

        #[test]
        fn test_readme_code() {
            let dt = parse_datetime("2021-02-14 06:37:47").unwrap();
            let expected = "2021-02-14 06:37:47"
                .parse::<DateTime>()
                .unwrap()
                .to_zoned_datetime(TimeZone::system())
                .unwrap();

            assert_eq!(dt, expected);
        }
    }

    mod invalid_test {
        use crate::parse_datetime;
        use crate::ParseDateTimeError;

        #[test]
        fn test_invalid_input() {
            let result = parse_datetime("foobar");
            assert_eq!(result, Err(ParseDateTimeError::InvalidInput));

            let result = parse_datetime("invalid 1");
            assert_eq!(result, Err(ParseDateTimeError::InvalidInput));
        }
    }

    #[test]
    fn test_datetime_ending_in_z() {
        let actual = parse_datetime("2023-06-03 12:00:01Z").unwrap();
        let expected = "2023-06-03 12:00:01[UTC]".parse::<ZonedDateTime>().unwrap();
        assert_eq!(actual, expected);
    }

    #[test]
    fn parsed_datetime_accessors_cover_both_variants() {
        let in_range = parse_datetime("2023-06-03 12:00:01Z").unwrap();
        assert!(in_range.as_zoned().is_some());
        assert!(in_range.into_zoned().is_some());

        let extended = parse_datetime("10000-01-01").unwrap();
        assert!(extended.as_zoned().is_none());
        assert!(extended.into_zoned().is_none());
    }

    #[test]
    fn parsed_datetime_extended_never_equals_zoned() {
        let extended = parse_datetime("10000-01-01").unwrap();
        let zoned = ZonedDateTime::now();
        assert_ne!(extended, zoned);
    }

    #[test]
    fn test_parse_invalid_datetime() {
        assert!(crate::parse_datetime("bogus +1 day").is_err());
    }

    #[test]
    fn test_parse_invalid_delta() {
        assert!(crate::parse_datetime("1997-01-01 bogus").is_err());
    }

    #[test]
    fn test_parse_datetime_tz_nodelta() {
        // 1997-01-01 00:00:00 +0000
        let expected = "1997-01-01 00:00:00[UTC]".parse::<ZonedDateTime>().unwrap();

        for s in [
            "1997-01-01 00:00:00 +0000",
            "1997-01-01 00:00:00 +00",
            "1997-01-01 00:00 +0000",
            "1997-01-01 00:00:00 +0000",
            "1997-01-01T00:00:00+0000",
            "1997-01-01T00:00:00+00",
            "1997-01-01T00:00:00Z",
            "@852076800",
        ] {
            let actual = crate::parse_datetime(s).unwrap();
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn test_parse_datetime_notz_nodelta() {
        let expected = ZonedDateTime::now()
            .with()
            .date(date(1997, 1, 1))
            .time(time(0, 0, 0, 0))
            .build()
            .unwrap();

        for s in [
            "1997-01-01 00:00:00.000000000",
            "Wed Jan  1 00:00:00 1997",
            "1997-01-01T00:00:00",
            "1997-01-01 00:00:00",
            "1997-01-01 00:00",
        ] {
            let actual = crate::parse_datetime(s).unwrap();
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn test_parse_date_notz_nodelta() {
        let expected = ZonedDateTime::now()
            .with()
            .date(date(1997, 1, 1))
            .time(time(0, 0, 0, 0))
            .build()
            .unwrap();

        for s in ["1997-01-01", "19970101", "01/01/1997", "01/01/97"] {
            let actual = crate::parse_datetime(s).unwrap();
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn test_parse_datetime_tz_delta() {
        // 1998-01-01
        let expected = "1998-01-01 00:00:00[UTC]".parse::<ZonedDateTime>().unwrap();

        for s in [
            "1997-01-01 00:00:00 +0000 +1 year",
            "1997-01-01 00:00:00 +00 +1 year",
            "1997-01-01T00:00:00Z +1 year",
            "1997-01-01 00:00 +0000 +1 year",
            "1997-01-01 00:00:00 +0000 +1 year",
            "1997-01-01T00:00:00+0000 +1 year",
            "1997-01-01T00:00:00+00 +1 year",
        ] {
            let actual = crate::parse_datetime(s).unwrap();
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn test_parse_datetime_notz_delta() {
        let expected = ZonedDateTime::now()
            .with()
            .date(date(1998, 1, 1))
            .time(time(0, 0, 0, 0))
            .build()
            .unwrap();

        for s in [
            "1997-01-01 00:00:00.000000000 1 year",
            "Wed Jan  1 00:00:00 1997 1 year",
            "1997-01-01T00:00:00 1 year",
            "1997-01-01 00:00:00 1 year",
            "1997-01-01 00:00 1 year",
        ] {
            let actual = crate::parse_datetime(s).unwrap();
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn test_parse_invalid_datetime_notz_delta() {
        // GNU date does not accept the following formats.
        for s in ["199701010000.00 +1 year", "199701010000 +1 year"] {
            assert!(crate::parse_datetime(s).is_err());
        }
    }

    #[test]
    fn test_parse_date_notz_delta() {
        let expected = ZonedDateTime::now()
            .with()
            .date(date(1998, 1, 1))
            .time(time(0, 0, 0, 0))
            .build()
            .unwrap();

        for s in [
            "1997-01-01 +1 year",
            "19970101 +1 year",
            "01/01/1997 +1 year",
            "01/01/97 +1 year",
        ] {
            let actual = crate::parse_datetime(s).unwrap();
            assert_eq!(actual, expected);
        }
    }

    /// GNU `date` accepts bare `ut` / `UT` as a synonym for UTC (issue #280).
    /// `gmt` and `GMT` already worked; this test covers all four forms.
    #[test]
    fn test_bare_utc_timezone_abbreviations() {
        // All four should parse without error and produce a result in UTC (+00:00).
        for abbr in ["ut", "UT", "gmt", "GMT"] {
            let result = parse_datetime(abbr)
                .unwrap_or_else(|_| panic!("bare timezone '{abbr}' should be accepted"));
            let offset_secs = result.expect_in_range().offset().seconds();
            assert_eq!(offset_secs, 0, "'{abbr}' should resolve to UTC (+0)");
        }
    }

    #[test]
    fn test_weekday_only() {
        let now = ZonedDateTime::now();
        let midnight = Time::new(0, 0, 0, 0).unwrap();
        let today = now.weekday();
        let midnight_today = now.with().time(midnight).build().unwrap();

        for (s, day) in [
            ("sunday", Weekday::Sunday),
            ("monday", Weekday::Monday),
            ("tuesday", Weekday::Tuesday),
            ("wednesday", Weekday::Wednesday),
            ("thursday", Weekday::Thursday),
            ("friday", Weekday::Friday),
            ("saturday", Weekday::Saturday),
        ] {
            let actual = parse_datetime(s).unwrap();
            let delta = day.since(today);
            let expected = midnight_today.checked_add(delta.days()).unwrap();
            assert_eq!(actual, expected);
        }
    }

    mod test_relative {
        use crate::parse_datetime;

        #[test]
        fn test_hence_suffix() {
            let now: jiff::ZonedDateTime = "2026-01-15T12:00:00Z[UTC]".parse().unwrap();
            for relative in [
                "2 months",
                "year",
                "-2 days",
                "next week",
                "0 hours",
                "1.5 seconds",
            ] {
                let expected = crate::parse_datetime_at_date(now.clone(), relative).unwrap();
                for suffix in ["hence", "HENCE"] {
                    assert_eq!(
                        crate::parse_datetime_at_date(now.clone(), format!("{relative} {suffix}"))
                            .unwrap(),
                        expected,
                    );
                }
            }
            assert!(crate::parse_datetime_at_date(now.clone(), "hence").is_err());
            assert!(crate::parse_datetime_at_date(now, "2 days henceforth").is_err());
        }

        #[test]
        fn test_month() {
            assert_eq!(
                parse_datetime("28 feb + 1 month")
                    .expect("parse_datetime")
                    .expect_in_range()
                    .strftime("%m%d")
                    .to_string(),
                "0328"
            );

            // 29 feb 2025 is invalid
            assert!(parse_datetime("29 feb + 1 year").is_err());

            // 29 feb 2025 is an invalid date
            assert!(parse_datetime("29 feb 2025").is_err());

            // because 29 feb 2025 is invalid, 29 feb 2025 + 1 day is invalid
            // arithmetic does not operate on invalid dates
            assert!(parse_datetime("29 feb 2025 + 1 day").is_err());

            // 28 feb 2023 + 1 day = 1 mar
            assert_eq!(
                parse_datetime("28 feb 2023 + 1 day")
                    .unwrap()
                    .expect_in_range()
                    .strftime("%m%d")
                    .to_string(),
                "0301"
            );
        }

        #[test]
        fn month_overflow() {
            assert_eq!(
                parse_datetime("2024-01-31 + 1 month")
                    .unwrap()
                    .expect_in_range()
                    .strftime("%Y-%m-%dT%H:%M:%S")
                    .to_string(),
                "2024-03-02T00:00:00",
            );

            assert_eq!(
                parse_datetime("2024-02-29 + 1 month")
                    .unwrap()
                    .expect_in_range()
                    .strftime("%Y-%m-%dT%H:%M:%S")
                    .to_string(),
                "2024-03-29T00:00:00",
            );
        }
    }

    mod test_gnu {
        use crate::parse_datetime;

        #[test]
        fn gnu_compat() {
            const FMT: &str = "%Y-%m-%d %H:%M:%S";
            let input = "0000-03-02 00:00:00";
            assert_eq!(
                input,
                parse_datetime(input)
                    .unwrap()
                    .expect_in_range()
                    .strftime(FMT)
                    .to_string()
            );

            let input = "2621-03-10 00:00:00";
            assert_eq!(
                input,
                parse_datetime(input)
                    .unwrap()
                    .expect_in_range()
                    .strftime(FMT)
                    .to_string()
            );

            let input = "1038-03-10 00:00:00";
            assert_eq!(
                input,
                parse_datetime(input)
                    .unwrap()
                    .expect_in_range()
                    .strftime(FMT)
                    .to_string()
            );
        }
    }

    #[cfg(test)]
    mod display {
        use jiff::{civil::DateTime, tz::TimeZone};

        use crate::{parse_datetime_at_date, ExtendedDateTime, ParsedDateTime};

        #[test]
        fn in_range_without_nanoseconds() {
            let base = "2024-06-15 08:30:00"
                .parse::<DateTime>()
                .unwrap()
                .to_zoned_datetime(TimeZone::UTC)
                .unwrap();
            let parsed = parse_datetime_at_date(base, "2024-06-15 08:30:00").unwrap();
            assert_eq!(parsed.to_string(), "2024-06-15 08:30:00+00:00");
        }

        #[test]
        fn in_range_with_nanoseconds() {
            let base = "2024-06-15 08:30:00.123456789"
                .parse::<DateTime>()
                .unwrap()
                .to_zoned_datetime(TimeZone::UTC)
                .unwrap();
            // Parsing "now" at a base with subsecond precision preserves it.
            let parsed = parse_datetime_at_date(base, "now").unwrap();
            assert_eq!(parsed.to_string(), "2024-06-15 08:30:00.123456789+00:00");
        }

        #[test]
        fn extended_without_nanoseconds() {
            let dt = ExtendedDateTime::new(
                crate::DateParts {
                    year: 12000,
                    month: 3,
                    day: 15,
                },
                crate::TimeParts {
                    hour: 10,
                    minute: 30,
                    second: 45,
                    nanosecond: 0,
                },
                3600,
            )
            .unwrap();
            assert_eq!(
                ParsedDateTime::Extended(dt).to_string(),
                "12000-03-15 10:30:45+01:00"
            );
        }

        #[test]
        fn extended_with_nanoseconds() {
            let dt = ExtendedDateTime::new(
                crate::DateParts {
                    year: 12000,
                    month: 3,
                    day: 15,
                },
                crate::TimeParts {
                    hour: 10,
                    minute: 30,
                    second: 45,
                    nanosecond: 123456789,
                },
                -18000,
            )
            .unwrap();
            assert_eq!(
                ParsedDateTime::Extended(dt).to_string(),
                "12000-03-15 10:30:45.123456789-05:00"
            );
        }
    }

    mod unix_epoch_second {
        use jiff::{civil::DateTime, tz::TimeZone};

        use crate::{parse_datetime, parse_datetime_at_date, DateParts, ParsedDateTime, TimeParts};

        fn epoch_second(input: &str) -> (i64, i32) {
            let base = "2024-01-01 00:00:00"
                .parse::<DateTime>()
                .unwrap()
                .to_zoned_datetime(TimeZone::UTC)
                .unwrap();
            let parsed = parse_datetime_at_date(base, input).unwrap();
            (parsed.unix_epoch_second(), parsed.subsec_nanosecond())
        }

        #[test]
        fn positive_integer_epoch() {
            let (sec, nsec) = epoch_second("@1690466034");
            assert_eq!(sec, 1690466034);
            assert_eq!(nsec, 0);
        }

        #[test]
        fn positive_fractional_epoch() {
            let (sec, nsec) = epoch_second("@1690466034.5");
            assert_eq!(sec, 1690466034);
            assert_eq!(nsec, 500_000_000);
        }

        #[test]
        fn negative_integer_epoch() {
            let (sec, nsec) = epoch_second("@-1");
            assert_eq!(sec, -1);
            assert_eq!(nsec, 0);
        }

        #[test]
        fn negative_fractional_epoch_floors() {
            // Issue #283: @-1.5 must floor to -2, not truncate to -1.
            let (sec, nsec) = epoch_second("@-1.5");
            assert_eq!(sec, -2, "floor(-1.5) should be -2, not -1");
            assert_eq!(nsec, 500_000_000);
        }

        #[test]
        fn negative_fractional_epoch_large() {
            // From issue #283: @-893375784.554767216
            let (sec, nsec) = epoch_second("@-893375784.554767216");
            assert_eq!(sec, -893375785);
            assert_eq!(nsec, 445_232_784);
        }

        #[test]
        fn zero_epoch() {
            let (sec, nsec) = epoch_second("@0");
            assert_eq!(sec, 0);
            assert_eq!(nsec, 0);
        }

        #[test]
        fn negative_zero_fractional() {
            // @-0.5 should floor to -1
            let (sec, nsec) = epoch_second("@-0.5");
            assert_eq!(sec, -1);
            assert_eq!(nsec, 500_000_000);
        }

        #[test]
        fn extended_values_use_extended_epoch_path() {
            let parsed = parse_datetime("10000-01-01").unwrap();
            // Year 10000 is beyond jiff::ZonedDateTime's representable range, so
            // parse_datetime must route through the ExtendedDateTime branch
            // of both accessors.
            assert!(matches!(parsed, ParsedDateTime::Extended(_)));
            assert_eq!(parsed.subsec_nanosecond(), 0);

            // Year 10000 UTC in seconds since 1970 is well past 2.5e11.
            assert!(parsed.unix_epoch_second() > 250_000_000_000);
        }

        #[test]
        fn manually_constructed_extended_values_use_extended_epoch_path() {
            let ext = crate::ExtendedDateTime::new(
                DateParts {
                    year: 10_000,
                    month: 1,
                    day: 1,
                },
                TimeParts {
                    hour: 12,
                    minute: 34,
                    second: 56,
                    nanosecond: 789_000_000,
                },
                0,
            )
            .unwrap();
            let parsed = ParsedDateTime::Extended(ext.clone());

            assert_eq!(parsed.unix_epoch_second(), ext.unix_seconds());
            assert_eq!(parsed.subsec_nanosecond(), 0);
        }
    }
}
