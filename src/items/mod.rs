// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore multispace0

//! From the GNU docs:
//!
//! > A date is a string, possibly empty, containing many items separated by
//! > whitespace. The whitespace may be omitted when no ambiguity arises. The
//! > empty string means the beginning of today (i.e., midnight). Order of the
//! > items is immaterial. A date string may contain many flavors of items:
//! >  - calendar date items
//! >  - time of day items
//! >  - time zone items
//! >  - combined date and time of day items
//! >  - day of the week items
//! >  - relative items
//! >  - pure numbers.
//!
//! We put all of those in separate modules:
//!  - [`combined`]
//!  - [`date`]
//!  - [`epoch`]
//!  - [`offset`]
//!  - [`pure`]
//!  - [`relative`]
//!  - [`time`]
//!  - [`timezone`]
//!  - [`weekday`]
//!  - [`year`]

// date and time items
mod combined;
mod date;
mod epoch;
mod offset;
mod pure;
mod relative;
mod time;
mod timezone;
mod weekday;
mod year;

// utility modules
mod builder;
mod ordinal;
mod primitive;

pub(crate) mod error;

use std::borrow::Cow;

use crate::ParsedDateTime;
use jiff::ZonedDateTime;
use primitive::space;
use winnow::{
    combinator::{alt, eof, preceded, repeat_till, terminated, trace},
    error::{AddContext, ContextError, ErrMode, StrContext, StrContextValue},
    stream::Stream,
    ModalResult, Parser,
};

use builder::DateTimeBuilder;
use error::Error;

#[derive(PartialEq, Debug)]
enum Item {
    DateTime(combined::DateTime),
    Date(date::Date),
    Time(time::Time),
    Weekday(weekday::Weekday),
    Relative(relative::Relative),
    Offset(offset::Offset),
    /// The military timezone letter `j`, which GNU `date` defines as local
    /// time. It is a timezone item like [`Item::Offset`], but carries no
    /// offset, so it cannot be represented as one.
    LocalZone,
    TimeZone(jiff::tz::TimeZone),
    Pure(String),
}

/// Parse a date and time string and resolve it against the given base date and
/// time, returning a [`ParsedDateTime`] result.
pub(crate) fn parse_at_date<S: AsRef<str> + Clone>(
    base: ZonedDateTime,
    input: S,
) -> Result<ParsedDateTime, Error> {
    match parse(&mut input.as_ref()) {
        Ok(builder) => builder.set_base(base).build(),
        Err(e) => Err(e.into()),
    }
}

pub(crate) fn parse_at_date_with_trace(
    base: ZonedDateTime,
    mut input: &str,
) -> Result<(ParsedDateTime, Option<crate::ParseTrace>), Error> {
    parse(&mut input)?.set_base(base).build_with_trace()
}

/// Parse a date and time string and resolve it against the current local date
/// and time, returning a [`ParsedDateTime`] result.
pub(crate) fn parse_at_local<S: AsRef<str> + Clone>(input: S) -> Result<ParsedDateTime, Error> {
    match parse(&mut input.as_ref()) {
        Ok(builder) => builder.build(), // the builder uses current local date and time if no base is given.
        Err(e) => Err(e.into()),
    }
}

/// Parse a date and time string.
///
/// Grammar:
///
/// ```ebnf
/// spec                = [ tz_rule ] ( timestamp | items ) ;
///
/// tz_rule            = "TZ=" , "\"" , ( posix_tz | iana_tz ) , "\"" ;
///
/// timestamp           = "@" , float ;
///
/// items               = item , { item } ;
/// item                = datetime | date | time | relative | weekday | offset | pure ;
///
/// datetime            = date , [ "t" | whitespace ] , iso_time ;
///
/// date                = iso_date | dotted_date | us_date | literal1_date | literal2_date ;
///
/// iso_date            = year , [ iso_date_delim ] , month , [ iso_date_delim ] , day ;
/// iso_date_delim      = optional_whitespace , "-" , optional_whitespace ;
///
/// dotted_date         = day , dotted_date_delim , month , dotted_date_delim , [ year ] ;
/// dotted_date_delim   = optional_whitespace , "." , optional_whitespace ;
///
/// us_date             = month , [ us_date_delim ] , day , [ us_date_delim , year ];
/// us_date_delim       = optional_whitespace , "/" , optional_whitespace ;
///
/// literal1_date       = day , [ literal1_date_delim ] , literal_month , [ literal1_date_delim , year ] ;
/// literal1_date_delim = (optional_whitespace , "-" , optional_whitespace) | optional_whitespace ;
///
/// literal2_date       = literal_month , optional_whitespace , day , [ literal2_date_delim , year ] ;
/// literal2_date_delim = (optional_whitespace , "," , optional_whitespace) | optional_whitespace ;
///
/// year                = dec_uint ;
/// month               = dec_uint ;
/// day                 = dec_uint ;
///
/// literal_month       = "january" | "jan" | "jan."
///                     | "february" | "feb" | "feb."
///                     | "march" | "mar" | "mar."
///                     | "april" | "apr" | "apr."
///                     | "may" | "may."
///                     | "june" | "jun" | "jun."
///                     | "july" | "jul" | "jul."
///                     | "august" | "aug" | "aug."
///                     | "september" | "sept" | "sep" | "sep."
///                     | "october" | "oct" | "oct."
///                     | "november" | "nov" | "nov."
///                     | "december" | "dec" | "dec." ;
///
/// time                = iso_time | meridiem_time ;
///
/// iso_time            = hour24 , [ ":" , minute , [ ":" , second ] ] , [ time_offset ] ;
///
/// meridiem_time       = hour12 , [ ":" , minute , [ ":" , second ] ] , meridiem ;
/// meridiem            = "am" | "pm" | "a.m." | "p.m." ;
///
/// hour24              = dec_uint ;
/// hour12              = dec_uint ;
/// minute              = dec_uint ;
/// second              = dec_uint ;
///
/// time_offset         = ( "+" | "-" ) , dec_uint , [ ":" , dec_uint ] ;
///
/// relative            = [ numeric_ordinal  ] , unit , [ "ago" | "hence" ] | day_shift ;
///
/// unit                = "year" | "years"
///                     | "month" | "months"
///                     | "fortnight" | "fortnights"
///                     | "week" | "weeks"
///                     | "day" | "days"
///                     | "hour" | "hours"
///                     | "minute" | "minutes" | "min" | "mins"
///                     | "second" | "seconds" | "sec" | "secs" ;
///
/// day_shift           = "tomorrow" | "yesterday" | "today" | "now" ;
///
/// weekday             = [ ordinal ] , day , [ "," ] ;
///
/// ordinal             = numeric_ordinal | text_ordinal ;
/// numeric_ordinal     = [ "+" | "-" ] , dec_uint ;
/// text_ordinal        = "last" | "this" | "next" | "first"
///                     | "third" | "fourth" | "fifth" | "sixth"
///                     | "seventh" | "eighth" | "ninth" | "tenth"
///                     | "eleventh" | "twelfth" ;
///
/// day                 = "monday" | "mon" | "mon."
///                     | "tuesday" | "tue" | "tue." | "tues"
///                     | "wednesday" | "wed" | "wed." | "wednes"
///                     | "thursday" | "thu" | "thu." | "thur" | "thurs"
///                     | "friday" | "fri" | "fri."
///                     | "saturday" | "sat" | "sat."
///                     | "sunday" | "sun" | "sun." ;
///
/// offset             = named_zone , [ time_offset ] ;
///
/// pure               = { digit }
///
/// optional_whitespace = { whitespace } ;
/// ```
fn parse(input: &mut &str) -> ModalResult<DateTimeBuilder> {
    trace("parse", alt((parse_timestamp, parse_items))).parse_next(input)
}

/// Parse a standalone epoch timestamp (e.g., `@1758724019`).
///
/// GNU `date` specifies that a timestamp item is *complete* and *must not* be
/// combined with any other date/time item.
///
/// Notes:
///
/// - If a timezone rule (`TZ="..."`) appears at the beginning of the input, it
///   has no effect on the epoch value. We intentionally parse and ignore it.
/// - Trailing input (aside from optional whitespaces) is rejected.
fn parse_timestamp(input: &mut &str) -> ModalResult<DateTimeBuilder> {
    // Parse and ignore an optional leading timezone rule.
    let _ = timezone::parse(input);

    trace(
        "parse_timestamp",
        // Expect exactly one timestamp and then EOF (allowing trailing spaces).
        terminated(epoch::parse, preceded(space, eof)),
    )
    .verify_map(|ts| DateTimeBuilder::new().set_timestamp(ts).ok())
    .parse_next(input)
}

/// Parse a sequence of date/time items, honoring an optional leading TZ rule.
///
/// Notes:
///
/// - If a timezone rule (`TZ="..."`) appears at the beginning of the input,
///   parse it first. The timezone rule is case-sensitive.
/// - After the optional timezone rule is parsed, we convert the input to
///   lowercase to allow case-insensitive parsing of the remaining items.
/// - Trailing input (aside from optional whitespaces) is rejected.
fn parse_items(input: &mut &str) -> ModalResult<DateTimeBuilder> {
    // Parse and consume an optional leading timezone rule.
    let tz = timezone::parse(input).map(Item::TimeZone);

    // Convert input to lowercase for case-insensitive parsing.
    let lower: Cow<str> = if input.bytes().any(|b| b.is_ascii_uppercase()) {
        input.to_ascii_lowercase().into()
    } else {
        (*input).into()
    };
    let input = &mut lower.as_ref();

    let (mut items, _): (Vec<Item>, _) = trace(
        "parse_items",
        // Parse zero or more items until EOF (allowing trailing spaces).
        repeat_till(0.., parse_item, preceded(space, eof)),
    )
    .parse_next(input)?;

    if let Ok(tz) = tz {
        items.push(tz);
    }

    items.try_into().map_err(|e| expect_error(input, e))
}

/// Parse an item.
fn parse_item(input: &mut &str) -> ModalResult<Item> {
    // An ISO date is either the start of a combined date and time item or a
    // date item on its own. Parse it once instead of once per alternative.
    let start = input.checkpoint();
    if let Ok(date) = alt((date::iso1, date::iso2)).parse_next(input) {
        let after_date = input.checkpoint();
        match combined::parse_time_after_date(input, date.clone()) {
            Ok(dt) => return Ok(Item::DateTime(dt)),
            Err(ErrMode::Backtrack(_)) => {
                input.reset(&after_date);
                return Ok(Item::Date(date));
            }
            Err(e) => return Err(e),
        }
    }
    input.reset(&start);

    trace(
        "parse_item",
        alt((
            date::parse_non_iso.map(Item::Date),
            time::parse.map(Item::Time),
            relative::parse.map(Item::Relative),
            weekday::parse.map(Item::Weekday),
            offset::parse.map(Item::Offset),
            offset::parse_local.map(|()| Item::LocalZone),
            pure::parse.map(Item::Pure),
        )),
    )
    .parse_next(input)
}

/// Create an error with context for unexpected input.
fn expect_error(input: &mut &str, reason: &'static str) -> ErrMode<ContextError> {
    ErrMode::Cut(ContextError::new()).add_context(
        input,
        &input.checkpoint(),
        StrContext::Expected(StrContextValue::Description(reason)),
    )
}

#[cfg(test)]
mod tests {
    use crate::ParsedDateTime;
    use jiff::{civil::DateTime, tz::TimeZone, ToSpan, ZonedDateTime};

    use super::*;

    fn at_date(builder: DateTimeBuilder, base: ZonedDateTime) -> ZonedDateTime {
        builder.set_base(base).build().unwrap().expect_in_range()
    }

    fn at_utc(builder: DateTimeBuilder) -> ZonedDateTime {
        at_date(builder, ZonedDateTime::now().with_time_zone(TimeZone::UTC))
    }

    fn test_eq_fmt(fmt: &str, input: &str) -> String {
        let input = input.to_ascii_lowercase();
        parse(&mut input.as_str())
            .map(at_utc)
            .map_err(|e| eprintln!("TEST FAILED AT:\n{e}"))
            .expect("parsing failed during tests")
            .strftime(fmt)
            .to_string()
    }

    fn assert_extended_datetime(input: &str, base: ZonedDateTime, expected: &str) {
        let parsed = parse_at_date(base, input).unwrap();
        assert!(
            matches!(parsed, ParsedDateTime::Extended(_)),
            "expected extended datetime, got in-range for: {input}"
        );
        assert_eq!(parsed.to_string(), expected, "{input}");
    }

    fn expect_extended_datetime(parsed: ParsedDateTime) -> crate::ExtendedDateTime {
        match parsed {
            ParsedDateTime::Extended(dt) => dt,
            ParsedDateTime::InRange(z) => panic!("expected extended datetime, got in-range: {z}"),
        }
    }

    #[test]
    fn date_and_time() {
        assert_eq!(
            "2022-12-12",
            test_eq_fmt("%Y-%m-%d", "   10:10   2022-12-12    ")
        );

        //               format,  expected output, input
        assert_eq!("2024-01-02", test_eq_fmt("%Y-%m-%d", "2024-01-02"));

        // https://github.com/uutils/coreutils/issues/6662
        assert_eq!("2005-01-02", test_eq_fmt("%Y-%m-%d", "2005-01-01 +1 day"));

        // https://github.com/uutils/coreutils/issues/6644
        assert_eq!("Jul 16", test_eq_fmt("%b %d", "Jul 16"));
        assert_eq!("0718061449", test_eq_fmt("%m%d%H%M%S", "Jul 18 06:14:49"));
        assert_eq!(
            "07182024061449",
            test_eq_fmt("%m%d%Y%H%M%S", "Jul 18, 2024 06:14:49")
        );
        assert_eq!(
            "07182024061449",
            test_eq_fmt("%m%d%Y%H%M%S", "Jul 18 06:14:49 2024")
        );

        // https://github.com/uutils/coreutils/issues/5177
        assert_eq!(
            "2023-07-27T13:53:54+00:00",
            test_eq_fmt("%Y-%m-%dT%H:%M:%S%:z", "@1690466034")
        );

        assert_eq!(
            "2023-07-27T13:53:54+00:00",
            test_eq_fmt("%Y-%m-%dT%H:%M:%S%:z", " @1690466034 ")
        );

        // https://github.com/uutils/coreutils/issues/6398
        // TODO: make this work
        // assert_eq!("1111 1111 00", test_eq_fmt("%m%d %H%M %S", "11111111"));

        assert_eq!(
            "2024-07-17 06:14:49 +00:00",
            test_eq_fmt("%Y-%m-%d %H:%M:%S %:z", "Jul 17 06:14:49 2024 GMT"),
        );

        assert_eq!(
            "2024-07-17 06:14:49.567 +00:00",
            test_eq_fmt("%Y-%m-%d %H:%M:%S%.f %:z", "Jul 17 06:14:49.567 2024 GMT"),
        );

        assert_eq!(
            "2024-07-17 06:14:49.567 +00:00",
            test_eq_fmt("%Y-%m-%d %H:%M:%S%.f %:z", "Jul 17 06:14:49,567 2024 GMT"),
        );

        assert_eq!(
            "2024-07-17 06:14:49 -03:00",
            test_eq_fmt("%Y-%m-%d %H:%M:%S %:z", "Jul 17 06:14:49 2024 BRT"),
        );
    }

    #[test]
    fn date_and_time_ampm() {
        // https://github.com/uutils/parse_datetime/issues/282
        assert_eq!("12:00", test_eq_fmt("%H:%M", "2024-06-15 12:00 PM"));
        assert_eq!("11:30", test_eq_fmt("%H:%M", "2024-06-15 11:30am"));
        assert_eq!("15:00", test_eq_fmt("%H:%M", "2024-06-15 3:00 PM"));
    }

    #[test]
    fn empty() {
        let result = parse(&mut "");
        assert!(result.is_ok());
    }

    #[test]
    fn whitespace_only() {
        let result = parse(&mut "\x0B \x0C");
        assert!(result.is_ok());
    }

    #[test]
    fn invalid() {
        let result = parse(&mut "2025-05-19 2024-05-20 06:14:49");
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("date cannot appear more than once"));

        let result = parse(&mut "2025-05-19 2024-05-20");
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("date cannot appear more than once"));

        let result = parse(&mut "06:14:49 06:14:49");
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("time cannot appear more than once"));

        let result = parse(&mut "2025-05-19 +00:00 +01:00");
        assert!(result.is_err());

        let result = parse(&mut "m1y");
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("time offset cannot appear more than once"));

        let result = parse(&mut "2025-05-19 abcdef");
        assert!(result.is_err());

        let result = parse(&mut "@1690466034 2025-05-19");
        assert!(result.is_err());

        let result = parse(&mut "2025-05-19 @1690466034");
        assert!(result.is_err());

        // Pure number as year (large years are accepted).
        let result = parse(&mut "jul 18 12:30 10000");
        assert!(result.is_ok());
        let built = result.unwrap().build().unwrap();
        let dt = expect_extended_datetime(built);
        assert_eq!(dt.year, 10000);

        // Pure number as time (too long).
        let result = parse(&mut "01:02 12345");
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("pure number must be 1-4 digits when interpreted as time"));

        // Pure number as time (repeated time).
        let result = parse(&mut "01:02 1234");
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("time cannot appear more than once"));

        // Pure number as time (invalid hour).
        let result = parse(&mut "jul 18 2025 2400");
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("invalid hour in pure number"));

        // Pure number as time (invalid minute).
        let result = parse(&mut "jul 18 2025 2360");
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("invalid minute in pure number"));
    }

    #[test]
    fn negative_base_year_with_yearless_date_errors() {
        let base = DateTime::new(-1, 1, 1, 0, 0, 0, 0)
            .unwrap()
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap();
        let result = parse_at_date(base, "11/14");
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("base year must be non-negative"));
    }

    #[test]
    fn boundary_rollover_from_9999_falls_back_to_extended() {
        let base = "2000-01-01 00:00:00"
            .parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap();
        assert_extended_datetime("9999-12-31 +1 day", base, "10000-01-01 00:00:00+00:00");
    }

    #[test]
    fn boundary_year_9999_absolute_date_parses() {
        let base = "2000-01-01 00:00:00"
            .parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap();
        assert_extended_datetime("9999-12-31", base, "9999-12-31 00:00:00+00:00");
    }

    #[test]
    fn boundary_year_9999_with_time_parses() {
        let base = "2000-01-01 00:00:00"
            .parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap();
        assert_extended_datetime("9999-12-31 12:00", base, "9999-12-31 12:00:00+00:00");
    }

    #[test]
    fn boundary_year_9999_with_utc_timezone_parses() {
        let base = "2000-01-01 00:00:00"
            .parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap();
        assert_extended_datetime("9999-12-31 12:00 UTC", base, "9999-12-31 12:00:00+00:00");
    }

    #[test]
    fn boundary_year_9999_with_explicit_offset_parses() {
        let base = "2000-01-01 00:00:00"
            .parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap();
        assert_extended_datetime("9999-12-31 12:00 +01:00", base, "9999-12-31 12:00:00+01:00");
    }

    #[test]
    fn large_year_relative_parity_months_and_years() {
        let base = "2000-01-01 00:00:00"
            .parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap();

        assert_extended_datetime(
            "10000-01-31 +2 months",
            base.clone(),
            "10000-03-31 00:00:00+00:00",
        );
        assert_extended_datetime(
            "10000-01-31 +3 months",
            base.clone(),
            "10000-05-01 00:00:00+00:00",
        );
        assert_extended_datetime(
            "10000-08-31 +6 months",
            base.clone(),
            "10001-03-03 00:00:00+00:00",
        );
        assert_extended_datetime(
            "10000-05-31 3 months ago",
            base.clone(),
            "10000-03-02 00:00:00+00:00",
        );
        assert_extended_datetime("10000-02-29 +1 year", base, "10001-03-01 00:00:00+00:00");
    }

    #[test]
    fn rejects_year_above_gnu_max() {
        assert!(parse_at_local("2147485548-01-01").is_err());
    }

    #[test]
    fn large_year_can_return_in_range_after_relative() {
        let base = "2000-01-01 00:00:00"
            .parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap();
        let result = parse_at_date(base, "10000-01-01 -1000 years").unwrap();
        let z = result.expect_in_range();
        assert_eq!(
            z.strftime("%Y-%m-%d %H:%M:%S%:z").to_string(),
            "9000-01-01 00:00:00+00:00"
        );
    }

    #[test]
    fn large_year_can_return_in_range_after_relative_with_named_timezone_rule() {
        let base = "2000-01-01 00:00:00"
            .parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap();
        let result = parse_at_date(base, "TZ=\"Europe/Paris\" 10000-01-01 -1000 years").unwrap();
        let z = result.expect_in_range();
        assert_eq!(
            z.strftime("%Y-%m-%d %H:%M:%S%:z").to_string(),
            "9000-01-01 00:00:00+01:00"
        );
    }

    #[test]
    fn large_year_time_with_explicit_offset_is_extended() {
        let base = "2000-01-01 00:00:00"
            .parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap();
        let dt =
            expect_extended_datetime(parse_at_date(base, "10000-01-01 12:34:56+02:00").unwrap());
        assert_eq!((dt.year, dt.month, dt.day), (10000, 1, 1));
        assert_eq!((dt.hour, dt.minute, dt.second), (12, 34, 56));
        assert_eq!(dt.offset_seconds, 2 * 3600);
    }

    #[test]
    fn parse_at_date_returns_error_for_invalid_input() {
        let base = "2000-01-01 00:00:00"
            .parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap();
        let result = parse_at_date(base, "not-a-date");
        assert!(result.is_err());
    }

    #[test]
    #[should_panic(expected = "expected extended datetime")]
    fn assert_extended_datetime_panics_for_in_range_input() {
        let base = "2000-01-01 00:00:00"
            .parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap();
        assert_extended_datetime("2001-01-01", base, "2001-01-01 00:00:00+00:00");
    }

    #[test]
    #[should_panic(expected = "ParsedDateTime is not representable as jiff::ZonedDateTime")]
    fn expect_in_range_panics_for_extended_input() {
        let base = "2000-01-01 00:00:00"
            .parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap();
        let parsed = parse_at_date(base, "10000-01-01").unwrap();
        let _ = parsed.expect_in_range();
    }

    #[test]
    fn relative_weekday() {
        // Jan 1 2025 is a Wed
        let now = "2025-01-01 00:00:00"
            .parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap();

        assert_eq!(
            at_date(parse(&mut "last wed").unwrap(), now.clone()),
            now.checked_sub(7.days()).unwrap()
        );
        assert_eq!(at_date(parse(&mut "this wed").unwrap(), now.clone()), now);
        assert_eq!(
            at_date(parse(&mut "next wed").unwrap(), now.clone()),
            now.checked_add(7.days()).unwrap()
        );
        assert_eq!(
            at_date(parse(&mut "last thu").unwrap(), now.clone()),
            now.checked_sub(6.days()).unwrap()
        );
        assert_eq!(
            at_date(parse(&mut "this thu").unwrap(), now.clone()),
            now.checked_add(1.days()).unwrap()
        );
        assert_eq!(
            at_date(parse(&mut "next thu").unwrap(), now.clone()),
            now.checked_add(1.days()).unwrap()
        );
        assert_eq!(
            at_date(parse(&mut "1 wed").unwrap(), now.clone()),
            now.checked_add(7.days()).unwrap()
        );
        assert_eq!(
            at_date(parse(&mut "1 thu").unwrap(), now.clone()),
            now.checked_add(1.days()).unwrap()
        );
        assert_eq!(
            at_date(parse(&mut "2 wed").unwrap(), now.clone()),
            now.checked_add(14.days()).unwrap()
        );
        assert_eq!(
            at_date(parse(&mut "2 thu").unwrap(), now.clone()),
            now.checked_add(8.days()).unwrap()
        );
    }

    #[test]
    fn relative_date_time() {
        let now = ZonedDateTime::now().with_time_zone(TimeZone::UTC);

        let result = at_date(parse(&mut "2 days ago").unwrap(), now.clone());
        assert_eq!(result, now.checked_sub(2.days()).unwrap());
        assert_eq!(result.hour(), now.hour());
        assert_eq!(result.minute(), now.minute());
        assert_eq!(result.second(), now.second());

        let result = at_date(parse(&mut "2 days 3 days ago").unwrap(), now.clone());
        assert_eq!(result, now.checked_sub(1.days()).unwrap());
        assert_eq!(result.hour(), now.hour());
        assert_eq!(result.minute(), now.minute());
        assert_eq!(result.second(), now.second());

        let result = at_date(parse(&mut "2025-01-01 2 days ago").unwrap(), now.clone());
        assert_eq!(result.hour(), 0);
        assert_eq!(result.minute(), 0);
        assert_eq!(result.second(), 0);

        let result = at_date(parse(&mut "3 weeks").unwrap(), now.clone());
        assert_eq!(result, now.checked_add(21.days()).unwrap());
        assert_eq!(result.hour(), now.hour());
        assert_eq!(result.minute(), now.minute());
        assert_eq!(result.second(), now.second());

        let result = at_date(parse(&mut "2025-01-01 3 weeks").unwrap(), now);
        assert_eq!(result.hour(), 0);
        assert_eq!(result.minute(), 0);
        assert_eq!(result.second(), 0);
    }

    #[test]
    fn offset_followed_by_relative() {
        let base = "2000-01-01 12:00:00"
            .parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap();

        // Both read "+8 years" as a relative item, not as an offset of +8.
        for input in ["UTC +8 years", "+8 years"] {
            let result = parse_at_date(base.clone(), input).unwrap();
            assert_eq!(result.to_string(), "2008-01-01 12:00:00+00:00", "{input}");
        }
    }

    #[test]
    fn comments_and_ignored_signs() {
        let base = "2000-06-15 12:34:56"
            .parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap();

        for (input, expected) in [
            ("", "2000-06-15 00:00:00+00:00"),
            ("(foo)", "2000-06-15 00:00:00+00:00"),
            ("(foo", "2000-06-15 00:00:00+00:00"),
            ("1997-01-01 (foo) 10:00", "1997-01-01 10:00:00+00:00"),
            ("1997-01-01 (a (b)) 10:00", "1997-01-01 10:00:00+00:00"),
            ("(foo) 1997-01-01", "1997-01-01 00:00:00+00:00"),
            ("+ (c) 1997-01-01", "1997-01-01 00:00:00+00:00"),
            ("- (c) 1997-01-01", "1997-01-01 00:00:00+00:00"),
            ("1997-01-01 (x) + 1 day", "1997-01-02 00:00:00+00:00"),
        ] {
            let result = parse_at_date(base.clone(), input).unwrap();
            assert_eq!(result.to_string(), expected, "{input}");
        }

        // Like GNU, a hyphen followed by a digit is a sign, not ignored.
        assert!(parse_at_date(base.clone(), "- 1997-01-01").is_err());
    }

    #[test]
    fn pure() {
        let now = ZonedDateTime::now().with_time_zone(TimeZone::UTC);

        // Pure number as year.
        let result = at_date(parse(&mut "jul 18 12:30 2025").unwrap(), now.clone());
        assert_eq!(result.year(), 2025);

        // Pure number as time.
        let result = at_date(parse(&mut "1230").unwrap(), now.clone());
        assert_eq!(result.hour(), 12);
        assert_eq!(result.minute(), 30);

        let result = at_date(parse(&mut "123").unwrap(), now.clone());
        assert_eq!(result.hour(), 1);
        assert_eq!(result.minute(), 23);

        let result = at_date(parse(&mut "12").unwrap(), now.clone());
        assert_eq!(result.hour(), 12);
        assert_eq!(result.minute(), 0);

        let result = at_date(parse(&mut "1").unwrap(), now.clone());
        assert_eq!(result.hour(), 1);
        assert_eq!(result.minute(), 0);
    }

    #[test]
    fn timezone_rule() {
        let parse_build = |mut s| parse(&mut s).unwrap().build().unwrap();

        for (input, expected) in [
            (
                r#"TZ="Europe/Paris" 2025-01-02"#,
                "2025-01-02 00:00:00[Europe/Paris]"
                    .parse::<ZonedDateTime>()
                    .unwrap(),
            ),
            (
                r#"TZ="Europe/Paris" 2025-01-02 03:04:05"#,
                "2025-01-02 03:04:05[Europe/Paris]"
                    .parse::<ZonedDateTime>()
                    .unwrap(),
            ),
        ] {
            assert_eq!(parse_build(input), expected, "{input}");
        }
    }
    /// `j` is a time zone item, so it participates in the same duplicate check
    /// as a numeric offset. GNU rejects all three of these as a repeated zone.
    #[test]
    fn military_j_is_a_timezone_item() {
        // Parses on its own, attached or spaced, in either case.
        for input in ["j", "8j", "8 j", "8J", "j 8"] {
            assert!(parse(&mut &*input).is_ok(), "`{input}` should parse");
        }

        for input in ["8j utc", "8 utc j", "8 j j"] {
            let result = parse(&mut &*input);
            assert!(result.is_err(), "`{input}` should be rejected");
            assert!(
                result
                    .unwrap_err()
                    .to_string()
                    .contains("time offset cannot appear more than once"),
                "`{input}` should report a repeated time offset"
            );
        }

        // A bare numeric offset is not an item on its own (the grammar requires
        // a named zone), so this is rejected by the parser rather than by the
        // duplicate check. GNU rejects it too.
        assert!(parse(&mut "j +05:00").is_err());
    }

    /// A numeric offset after a time of day is a time zone correction, even
    /// when a relative item follows it. GNU `date` reads
    /// `2026-08-27 12:00 +3 hours` as the zone `+03:00` plus a bare `hours`
    /// (which means one hour), i.e. 10:00 UTC.
    #[test]
    fn numeric_offset_before_relative_item() {
        for (expected, input) in [
            ("2026-08-27 10:00:00", "2026-08-27 12:00 +3 hours"),
            ("2026-08-27 10:00:00", "2026-08-27 12:00 +3 hour"),
            ("2026-08-27 10:00:00", "2026-08-27 12:00 +3hours"),
            ("2026-08-27 10:00:00", "2026-08-27 12:00 + 3 hours"),
            ("2026-08-27 10:00:00", "2026-08-27 12:00 +03 hours"),
            ("2026-08-27 10:00:00", "2026-08-27 12:00 +0300 hours"),
            ("2026-08-27 10:00:00", "2026-08-27 12:00:00 +3 hours"),
            ("2026-08-27 10:05:00", "2026-08-27 12:00 +3 hours 5 minutes"),
            ("2026-08-27 08:00:00", "2026-08-27 12:00 +3 hours ago"),
            ("2026-08-28 09:00:00", "2026-08-27 12:00 +3 days"),
            ("2026-08-27 09:01:00", "2026-08-27 12:00 +3 minutes"),
            ("2026-08-27 16:00:00", "2026-08-27 12:00 -3 hours"),
            ("2026-08-27 00:00:00", "2026-08-27 12:00 +13 hours"),
            // A named zone already fills the zone slot, so the numeric value
            // stays a relative item.
            ("2026-08-27 15:00:00", "2026-08-27 12:00 utc +3 hours"),
            // Without a time of day there is no zone slot to fill either.
            ("2026-08-27 03:00:00", "2026-08-27 +3 hours"),
            // A fractional number is never a zone correction.
            ("2026-08-27 12:00:01", "2026-08-27 12:00 +1.5 seconds"),
        ] {
            let parsed = parse(&mut &*input)
                .map(at_utc)
                .expect("parsing failed during tests")
                .with_time_zone(TimeZone::UTC);
            assert_eq!(
                expected,
                parsed.strftime("%Y-%m-%d %H:%M:%S").to_string(),
                "{input}"
            );
        }

        // `+30` is not a valid zone correction, and GNU rejects the whole
        // input rather than falling back to a relative item.
        assert!(parse(&mut "2026-08-27 12:00 +30 hours").is_err());
    }
}
