// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use jiff::{
    civil::{date, time, Weekday},
    tz::TimeZone,
    ZonedDateTime,
};
use parse_datetime::{
    parse_datetime_at_date, parse_datetime_at_date_with_trace, OffsetSource, ParseTrace,
};

fn base() -> ZonedDateTime {
    date(2024, 1, 1)
        .at(12, 30, 0, 0)
        .to_zoned_datetime(TimeZone::UTC)
        .unwrap()
}

fn trace(input: &str) -> ParseTrace {
    let (parsed, trace) = parse_datetime_at_date_with_trace(base(), input).unwrap();
    assert_eq!(parsed, parse_datetime_at_date(base(), input).unwrap());
    let trace = trace.unwrap();
    let last = trace
        .adjustments
        .last()
        .map_or(&trace.start, |step| &step.after);
    assert_eq!(parsed.as_zoned(), Some(last), "{input}");
    trace
}

#[test]
fn records_normalized_dates_after_each_adjustment() {
    let trace = trace("2024-01-31 00:00 1 month 1 fortnight 45 minutes ago");
    assert!(trace.has_date && trace.has_time);
    assert_eq!(trace.start.datetime(), date(2024, 1, 31).at(0, 0, 0, 0));
    let steps = &trace.adjustments;
    assert_eq!(steps.len(), 3);
    assert_eq!(steps[0].span.get_months(), 1);
    assert_eq!(steps[0].after.date(), date(2024, 3, 2));
    assert_eq!(steps[1].span.get_days(), 14);
    assert_eq!(steps[1].after.date(), date(2024, 3, 16));
    assert_eq!(steps[2].span.get_minutes(), -45);
    assert_eq!(
        steps[2].after.datetime(),
        date(2024, 3, 15).at(23, 15, 0, 0)
    );
}

#[test]
fn keeps_the_base_time_and_signed_fraction_for_relative_input() {
    let trace = trace("0.25 seconds ago");
    assert!(!trace.has_date && !trace.has_time);
    assert_eq!(trace.start, base());
    let step = &trace.adjustments[0];
    assert_eq!(step.span.get_nanoseconds(), -250_000_000);
    assert_eq!(step.after.time(), time(12, 29, 59, 750_000_000));
}

#[test]
fn records_the_weekday_even_when_an_explicit_date_overrides_it() {
    let next = trace("next Friday");
    assert_eq!(next.weekday, Some((Weekday::Friday, 1)));
    assert_eq!(next.start.date(), date(2024, 1, 5));

    let explicit = trace("Fri, 2024-01-01");
    assert_eq!(explicit.weekday, Some((Weekday::Friday, 0)));
    assert_eq!(explicit.start.date(), date(2024, 1, 1));
    assert!(explicit.has_date && !explicit.has_time);
    assert!(explicit.adjustments.is_empty());
}

#[test]
fn distinguishes_an_attached_offset_from_a_separate_zone() {
    for (input, source) in [
        ("12:30+05:30", Some(OffsetSource::Time)),
        ("12:30 UTC", Some(OffsetSource::Zone)),
        ("12:30", None),
    ] {
        let trace = trace(input);
        assert!(!trace.has_date && trace.has_time);
        assert_eq!(trace.offset, source, "{input}");
    }
}

#[test]
fn follows_the_input_zone_across_a_dst_change() {
    let trace = trace(r#"TZ="America/New_York" 2024-03-09 12:00 1 day"#);
    let step = &trace.adjustments[0];
    assert_eq!(step.span.get_days(), 1);
    assert_eq!(trace.start.offset().seconds(), -5 * 3600);
    assert_eq!(step.after.offset().seconds(), -4 * 3600);
    assert_eq!(step.after.time(), trace.start.time());
}

#[test]
fn keeps_the_trace_when_year_9999_resolves_in_range() {
    let trace = trace("9999-01-31 +1 day");
    assert_eq!(trace.start.date(), date(9999, 1, 31));
    assert_eq!(trace.adjustments.len(), 1);
    let step = &trace.adjustments[0];
    assert_eq!(step.span.get_days(), 1);
    assert_eq!(step.after.date(), date(9999, 2, 1));
}

#[test]
fn extended_fallback_discards_the_partial_trace_even_when_the_result_fits() {
    let (result, trace) =
        parse_datetime_at_date_with_trace(base(), "9999-12-28 +1 day +1 year -1 year").unwrap();
    assert_eq!(result.as_zoned().unwrap().date(), date(9999, 12, 29));
    assert!(trace.is_none());
}

#[test]
fn timestamps_and_extended_dates_have_no_calendar_trace() {
    for input in ["@-0.25", "10000-01-01", "9999-12-31 +1 day"] {
        let (date, trace) = parse_datetime_at_date_with_trace(base(), input).unwrap();
        assert_eq!(date, parse_datetime_at_date(base(), input).unwrap());
        assert!(trace.is_none(), "{input}");
    }
}

#[test]
fn tracing_preserves_parse_and_resolution_errors() {
    for input in ["invalid", "2024-02-30", "2024-01-01 999999999 years"] {
        let expected = parse_datetime_at_date(base(), input).unwrap_err();
        let actual = parse_datetime_at_date_with_trace(base(), input).unwrap_err();
        assert_eq!(actual, expected, "{input}");
    }
}
