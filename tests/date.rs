// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use jiff::{civil::DateTime, tz::TimeZone};
use rstest::rstest;

mod common;
use common::{check_absolute, check_relative};

// The expected values are produced by GNU date version 8.32
// export LC_TIME=en_US.UTF-8
// export TZ=UTC
// date --rfc-3339=seconds --date="2022-11-14"
//
// Documentation for the date format can be found at:
// https://www.gnu.org/software/coreutils/manual/html_node/Calendar-date-items.html

#[rstest]
#[case::iso8601("2022-11-14", "2022-11-14 00:00:00+00:00")]
#[case::short_year_22("22-11-14", "2022-11-14 00:00:00+00:00")]
#[case::short_year_68("68-11-14", "2068-11-14 00:00:00+00:00")]
#[case::short_year_00("00-11-14", "2000-11-14 00:00:00+00:00")]
#[case::short_year_69("69-11-14", "1969-11-14 00:00:00+00:00")]
#[case::short_year_99("99-11-14", "1999-11-14 00:00:00+00:00")]
#[case::us_style("11/14/2022", "2022-11-14 00:00:00+00:00")]
#[case::us_style_short_year("11/14/22", "2022-11-14 00:00:00+00:00")]
#[case::year_zero("0000-01-01", "0000-01-01 00:00:00+00:00")]
#[case::year_001("001-11-14", "0001-11-14 00:00:00+00:00")]
#[case::year_100("100-11-14", "0100-11-14 00:00:00+00:00")]
#[case::year_999("999-11-14", "0999-11-14 00:00:00+00:00")]
#[case::year_9999("9999-11-14", "9999-11-14 00:00:00+00:00")]
#[case::dotted_date("14.11.2022", "2022-11-14 00:00:00+00:00")]
#[case::dotted_date_spaced("14 . 11 . 2022", "2022-11-14 00:00:00+00:00")]
#[case::dotted_date_short_year("14.11.22", "2022-11-14 00:00:00+00:00")]
#[case::year_10000("10000-12-31", "10000-12-31 00:00:00+00:00")]
#[case::year_100000("100000-12-31", "100000-12-31 00:00:00+00:00")]
#[case::year_1000000("1000000-12-31", "1000000-12-31 00:00:00+00:00")]
#[case::year_10000000("10000000-12-31", "10000000-12-31 00:00:00+00:00")]
#[case::max_date("2147485547-12-31", "2147485547-12-31 00:00:00+00:00")]
#[case::long_month_in_the_middle("14 November 2022", "2022-11-14 00:00:00+00:00")]
#[case::long_month_in_the_middle_lowercase("14 november 2022", "2022-11-14 00:00:00+00:00")]
#[case::long_month_in_the_middle_uppercase("14 NOVEMBER 2022", "2022-11-14 00:00:00+00:00")]
#[case::short_month_in_the_middle("14 nov 2022", "2022-11-14 00:00:00+00:00")]
#[case::short_month_in_the_uppercase("14 NOV 2022", "2022-11-14 00:00:00+00:00")]
#[case::long_month_in_the_middle_hyphened("14-november-2022", "2022-11-14 00:00:00+00:00")]
#[case::long_month_in_the_middle_nospace("14november2022", "2022-11-14 00:00:00+00:00")]
#[case::short_month_in_the_middle_hyphened("14-nov-2022", "2022-11-14 00:00:00+00:00")]
#[case::short_month_in_the_middle_nospace("14nov2022", "2022-11-14 00:00:00+00:00")]
#[case::long_month_at_start("November 14 2022", "2022-11-14 00:00:00+00:00")]
#[case::long_month_at_start_with_comma("November 14, 2022", "2022-11-14 00:00:00+00:00")]
#[case::short_month_at_start("nov 14 2022", "2022-11-14 00:00:00+00:00")]
#[case::long_month_in_the_middle_jan("14 January 2022", "2022-01-14 00:00:00+00:00")]
#[case::long_month_in_the_middle_feb("14 February 2022", "2022-02-14 00:00:00+00:00")]
#[case::long_month_in_the_middle_mar("14 March 2022", "2022-03-14 00:00:00+00:00")]
#[case::long_month_in_the_middle_apr("14 April 2022", "2022-04-14 00:00:00+00:00")]
#[case::long_month_in_the_middle_may("14 May 2022", "2022-05-14 00:00:00+00:00")]
#[case::long_month_in_the_middle_jun("14 June 2022", "2022-06-14 00:00:00+00:00")]
#[case::long_month_in_the_middle_jul("14 July 2022", "2022-07-14 00:00:00+00:00")]
#[case::long_month_in_the_middle_aug("14 August 2022", "2022-08-14 00:00:00+00:00")]
#[case::long_month_in_the_middle_sep("14 September 2022", "2022-09-14 00:00:00+00:00")]
#[case::long_month_in_the_middle_oct("14 October 2022", "2022-10-14 00:00:00+00:00")]
#[case::long_month_in_the_middle_dec("14 December 2022", "2022-12-14 00:00:00+00:00")]
#[case::short_month_in_the_middle_jan("14 jan 2022", "2022-01-14 00:00:00+00:00")]
#[case::short_month_in_the_middle_feb("14 feb 2022", "2022-02-14 00:00:00+00:00")]
#[case::short_month_in_the_middle_mar("14 mar 2022", "2022-03-14 00:00:00+00:00")]
#[case::short_month_in_the_middle_apr("14 apr 2022", "2022-04-14 00:00:00+00:00")]
#[case::short_month_in_the_middle_may("14 may 2022", "2022-05-14 00:00:00+00:00")]
#[case::short_month_in_the_middle_jun("14 jun 2022", "2022-06-14 00:00:00+00:00")]
#[case::short_month_in_the_middle_jul("14 jul 2022", "2022-07-14 00:00:00+00:00")]
#[case::short_month_in_the_middle_aug("14 aug 2022", "2022-08-14 00:00:00+00:00")]
#[case::short_month_in_the_middle_sep("14 sep 2022", "2022-09-14 00:00:00+00:00")]
#[case::short_month_in_the_middle_sept("14 sept 2022", "2022-09-14 00:00:00+00:00")]
#[case::short_month_in_the_middle_oct("14 oct 2022", "2022-10-14 00:00:00+00:00")]
#[case::short_month_in_the_middle_dec("14 dec 2022", "2022-12-14 00:00:00+00:00")]
fn test_absolute_date_numeric(#[case] input: &str, #[case] expected: &str) {
    check_absolute(input, expected);
}

// Any run of ASCII whitespace may separate items, like in GNU date. The
// expected values were verified with GNU date (`date -d 'input'`).
#[rstest]
#[case::vertical_tab_between_date_and_year("Jan 23\x0B2026 1:00AM", "2026-01-23 01:00:00+00:00")]
#[case::form_feed_between_date_and_year("Jan 23\x0C2026 1:00AM", "2026-01-23 01:00:00+00:00")]
#[case::vertical_tab_after_comma("Jan 23,\x0B2026", "2026-01-23 00:00:00+00:00")]
#[case::vertical_tab_before_time("14 nov 2026\x0B1:00AM", "2026-11-14 01:00:00+00:00")]
#[case::vertical_tab_as_iso_separator("2026-01-23\x0B01:00:00", "2026-01-23 01:00:00+00:00")]
fn test_whitespace_between_items(#[case] input: &str, #[case] expected: &str) {
    check_absolute(input, expected);
}

// GNU treats an unmatched opening parenthesis as a comment through the end
// of the input, and comment-only input starts today at midnight.
#[rstest]
#[case::unterminated_after_date("2024-02-29 12:34:56 (unterminated", "2024-02-29 12:34:56+00:00")]
#[case::comment_only("(comment only)", "2000-06-15 00:00:00+00:00")]
#[case::unterminated_comment_only("(comment only", "2000-06-15 00:00:00+00:00")]
#[case::comment_before_date("(ignored) 1997-01-01", "1997-01-01 00:00:00+00:00")]
fn test_comments(#[case] input: &str, #[case] expected: &str) {
    let base = "2000-06-15 12:34:56"
        .parse::<DateTime>()
        .unwrap()
        .to_zoned_datetime(TimeZone::UTC)
        .unwrap();
    check_relative(base, input, expected);
}

#[rstest]
#[case::us_style("11/14", 2022, "2022-11-14 00:00:00+00:00")]
#[case::alphabetical_full_month_in_front("november 14", 2022, "2022-11-14 00:00:00+00:00")]
#[case::alphabetical_full_month_at_back("14 november", 2022, "2022-11-14 00:00:00+00:00")]
#[case::alphabetical_short_month_in_front("nov 14", 2022, "2022-11-14 00:00:00+00:00")]
#[case::alphabetical_short_month_at_back("14 nov", 2022, "2022-11-14 00:00:00+00:00")]
#[case::alphabetical_full_month_in_front("november 14", 2022, "2022-11-14 00:00:00+00:00")]
#[case::alphabetical_full_month_at_back("14 november", 2022, "2022-11-14 00:00:00+00:00")]
#[case::alphabetical_short_month_in_front("nov 14", 2022, "2022-11-14 00:00:00+00:00")]
#[case::alphabetical_short_month_at_back("14 nov", 2022, "2022-11-14 00:00:00+00:00")]
#[case::alphabetical_long_month_at_back_hyphen("14-november", 2022, "2022-11-14 00:00:00+00:00")]
#[case::alphabetical_short_month_at_back_hyphen("14-nov", 2022, "2022-11-14 00:00:00+00:00")]
fn test_date_omitting_year(#[case] input: &str, #[case] year: u32, #[case] expected: &str) {
    let now = format!("{year}-06-01 00:00:00")
        .parse::<DateTime>()
        .unwrap()
        .to_zoned_datetime(TimeZone::UTC)
        .unwrap();
    check_relative(now, input, expected);
}

// Without a comma, a number after month and day that is followed by a unit
// starts a relative item. It is not the year. Checked with GNU date 9.12.
#[rstest]
#[case::days_ago("Dec 7 2 days ago", "2026-12-05 00:00:00+00:00")]
#[case::days("Dec 7 3 days", "2026-12-10 00:00:00+00:00")]
#[case::week("Dec 25 1 week", "2027-01-01 00:00:00+00:00")]
#[case::hour("Dec 7 1 hour", "2026-12-07 01:00:00+00:00")]
#[case::seconds("Dec 7 90 seconds", "2026-12-07 00:01:30+00:00")]
#[case::fortnights("Dec 7 2 fortnights", "2027-01-04 00:00:00+00:00")]
#[case::year_then_days_ago("Dec 7 2026 2 days ago", "2026-12-05 00:00:00+00:00")]
#[case::year_is_a_unit_count("Dec 7 2026 hours", "2027-03-01 10:00:00+00:00")]
#[case::comma_keeps_the_year("Dec 7, 2 days ago", "0002-12-06 00:00:00+00:00")]
#[case::day_first_keeps_the_year("7 Dec 2 days ago", "0002-12-06 00:00:00+00:00")]
fn test_month_day_then_number_and_unit(#[case] input: &str, #[case] expected: &str) {
    let base = "2026-12-07 12:00:00"
        .parse::<DateTime>()
        .unwrap()
        .to_zoned_datetime(TimeZone::UTC)
        .unwrap();
    check_relative(base, input, expected);
}

#[rstest]
#[case::tz_prefix_est5("TZ=\"EST5\" 1970-01-01 00:00", "1970-01-01 00:00:00-05:00")]
#[case::tz_prefix_pst8("TZ=\"PST8\" 1970-01-01 00:00", "1970-01-01 00:00:00-08:00")]
#[case::tz_prefix_utc("TZ=\"UTC\" 1970-01-01 12:00", "1970-01-01 12:00:00+00:00")]
#[case::tz_prefix_europe_paris(
    r#"TZ="Europe/Paris" 2025-01-02 03:04:05"#,
    "2025-01-02 03:04:05+01:00"
)]
fn test_tz_prefix_with_base_date(#[case] input: &str, #[case] expected: &str) {
    let base = "2020-06-15 12:00:00"
        .parse::<DateTime>()
        .unwrap()
        .to_zoned_datetime(TimeZone::UTC)
        .unwrap();
    check_relative(base, input, expected);
}

// Test leap year overflow: Feb 29 + years → non-leap year should overflow to March 1
// This matches GNU date behavior
#[rstest]
#[case::feb29_1996_plus_1year("1996-02-29 00:00:00", "1 year", "1997-03-01 00:00:00+00:00")]
#[case::feb29_2020_plus_1year("2020-02-29 00:00:00", "1 year", "2021-03-01 00:00:00+00:00")]
#[case::feb29_2000_plus_1year("2000-02-29 00:00:00", "1 year", "2001-03-01 00:00:00+00:00")]
// Edge case: 0 years should return the same date
#[case::zero_years("2024-01-15 12:30:45", "0 years", "2024-01-15 12:30:45+00:00")]
#[case::zero_years_feb29("2020-02-29 00:00:00", "0 years", "2020-02-29 00:00:00+00:00")]
fn test_leap_year_overflow(#[case] base: &str, #[case] input: &str, #[case] expected: &str) {
    let now = base
        .parse::<DateTime>()
        .unwrap()
        .to_zoned_datetime(TimeZone::UTC)
        .unwrap();
    check_relative(now, input, expected);
}

// Test month arithmetic with day overflow
// Matches GNU date behavior: when adding months causes day clamping,
// overflow to next month (e.g., Jan 31 + 1 month = March 2/3, not Feb 28/29)
#[rstest]
#[case::jan31_plus_1month_leap("2024-01-31 00:00:00", "1 month", "2024-03-02 00:00:00+00:00")]
#[case::jan31_plus_1month_nonleap("2023-01-31 00:00:00", "1 month", "2023-03-03 00:00:00+00:00")]
#[case::mar31_plus_1month("2024-03-31 00:00:00", "1 month", "2024-05-01 00:00:00+00:00")]
#[case::may31_plus_1month("2024-05-31 00:00:00", "1 month", "2024-07-01 00:00:00+00:00")]
#[case::rel_2b("1997-01-19 08:17:48", "7 months ago", "1996-06-19 08:17:48+00:00")]
// Edge case: 0 months should return the same date
#[case::zero_months("2024-01-31 12:30:45", "0 months", "2024-01-31 12:30:45+00:00")]
#[case::zero_months_feb29("2020-02-29 00:00:00", "0 months", "2020-02-29 00:00:00+00:00")]
fn test_month_overflow(#[case] base: &str, #[case] input: &str, #[case] expected: &str) {
    let now = base
        .parse::<DateTime>()
        .unwrap()
        .to_zoned_datetime(TimeZone::UTC)
        .unwrap();
    check_relative(now, input, expected);
}

// Test negative year operations with leap year edge cases
#[rstest]
#[case::feb29_minus_1year("2020-02-29 00:00:00", "1 year ago", "2019-03-01 00:00:00+00:00")]
#[case::feb29_minus_4years("2020-02-29 00:00:00", "4 years ago", "2016-02-29 00:00:00+00:00")]
#[case::march1_minus_1year("2021-03-01 00:00:00", "1 year ago", "2020-03-01 00:00:00+00:00")]
fn test_negative_year_operations(#[case] base: &str, #[case] input: &str, #[case] expected: &str) {
    let now = base
        .parse::<DateTime>()
        .unwrap()
        .to_zoned_datetime(TimeZone::UTC)
        .unwrap();
    check_relative(now, input, expected);
}

// Test negative month operations with day overflow
#[rstest]
#[case::march31_minus_1month("2024-03-31 00:00:00", "1 month ago", "2024-03-02 00:00:00+00:00")]
#[case::march31_minus_1month_nonleap(
    "2023-03-31 00:00:00",
    "1 month ago",
    "2023-03-03 00:00:00+00:00"
)]
#[case::may31_minus_1month("2024-05-31 00:00:00", "1 month ago", "2024-05-01 00:00:00+00:00")]
#[case::jan31_minus_1month("2024-01-31 00:00:00", "1 month ago", "2023-12-31 00:00:00+00:00")]
fn test_negative_month_operations(#[case] base: &str, #[case] input: &str, #[case] expected: &str) {
    let now = base
        .parse::<DateTime>()
        .unwrap()
        .to_zoned_datetime(TimeZone::UTC)
        .unwrap();
    check_relative(now, input, expected);
}

// Test chained operations (multiple relative adjustments in one parse)
// These ensure that year and month overflow logic works correctly when combined
#[rstest]
// Feb 29, 2020 + 1 year = March 1, 2021; + 1 month = April 1, 2021
#[case::feb29_plus_year_plus_month(
    "2020-02-29 00:00:00",
    "1 year 1 month",
    "2021-04-01 00:00:00+00:00"
)]
// Jan 31, 2024 + 1 month = March 2, 2024; + 1 year = March 2, 2025
#[case::jan31_plus_month_plus_year(
    "2024-01-31 00:00:00",
    "1 month 1 year",
    "2025-03-02 00:00:00+00:00"
)]
// Jan 31 + 2 months + 1 day
#[case::jan31_plus_2months_1day(
    "2024-01-31 00:00:00",
    "2 months 1 day",
    "2024-04-01 00:00:00+00:00"
)]
// Feb 29 - 1 year + 1 month (March 1, 2019 + 1 month = April 1, 2019)
#[case::feb29_minus_year_plus_month(
    "2020-02-29 00:00:00",
    "1 year ago 1 month",
    "2019-04-01 00:00:00+00:00"
)]
// Multiple operations with days
#[case::complex_chain(
    "2024-01-31 12:30:45",
    "1 year 2 months 3 days 4 hours",
    "2025-04-03 16:30:45+00:00"
)]
fn test_chained_operations(#[case] base: &str, #[case] input: &str, #[case] expected: &str) {
    let now = base
        .parse::<DateTime>()
        .unwrap()
        .to_zoned_datetime(TimeZone::UTC)
        .unwrap();
    check_relative(now, input, expected);
}

// Test multiple month additions
// Verifies correct handling when adding multiple months at once
#[rstest]
// Jan 31 + 2 months: Jan 31 -> March 31 (no clamping, month has 31 days)
#[case::jan31_plus_2months("2024-01-31 00:00:00", "2 months", "2024-03-31 00:00:00+00:00")]
// Jan 31 + 3 months: Jan 31 -> April 30 (clamps), overflow to May 1
#[case::jan31_plus_3months("2024-01-31 00:00:00", "3 months", "2024-05-01 00:00:00+00:00")]
// Jan 31 + 6 months: Jan 31 -> July 31 (no overflow)
#[case::jan31_plus_6months("2024-01-31 00:00:00", "6 months", "2024-07-31 00:00:00+00:00")]
// Jan 31 + 7 months: Jan 31 -> Aug 31 (no overflow)
#[case::jan31_plus_7months("2024-01-31 00:00:00", "7 months", "2024-08-31 00:00:00+00:00")]
// Aug 31 + 6 months: Aug 31 -> Feb 28 (2025 non-leap), overflow to March 3
#[case::aug31_plus_6months("2024-08-31 00:00:00", "6 months", "2025-03-03 00:00:00+00:00")]
// May 31 - 3 months: May 31 -> Feb 29 (2024 leap), overflow to March 2
#[case::may31_minus_3months_leap(
    "2024-05-31 00:00:00",
    "3 months ago",
    "2024-03-02 00:00:00+00:00"
)]
// Oct 31 - 8 months: Oct 31 -> Feb 29 (2024 leap), overflow to March 2
#[case::oct31_minus_8months_leap(
    "2024-10-31 00:00:00",
    "8 months ago",
    "2024-03-02 00:00:00+00:00"
)]
fn test_multiple_month_skip(#[case] base: &str, #[case] input: &str, #[case] expected: &str) {
    let now = base
        .parse::<DateTime>()
        .unwrap()
        .to_zoned_datetime(TimeZone::UTC)
        .unwrap();
    check_relative(now, input, expected);
}

// Test embedded timezone handling (cross-TZ-mishandled)
// When TZ="..." is specified in input with a base date, apply the timezone to the base
// https://bugs.debian.org/851934#10
//
// NOTE: These tests were added without implementation changes.
// The timezone handling was already working correctly from previous commits.
// These tests document and verify the expected behavior for this edge case.
#[rstest]
#[case::utc_explicit(r#"TZ="UTC0" 1970-01-01 00:00"#, "1970-01-01 00:00:00+00:00")]
#[case::with_time(r#"TZ="EST5" 1970-01-01 12:30:45"#, "1970-01-01 12:30:45-05:00")]
#[case::iana_timezone(
    r#"TZ="America/New_York" 1970-01-01 00:00"#,
    "1970-01-01 00:00:00-05:00"
)]
// Bug #851934: timezone conversion case
// Parse date in Australia/Perth (AWST, UTC+8) and output should reflect that timezone
// Input: 2016-08-15 07:00 in Australia/Perth -> expected: 2016-08-15 07:00:00+08:00
#[case::perth_to_london(
    r#"TZ="Australia/Perth" 2016-08-15 07:00"#,
    "2016-08-15 07:00:00+08:00"
)]
// Full posix rules, with DST rules or a quoted name.
#[case::posix_rule_summer(
    r#"TZ="CET-1CEST,M3.5.0,M10.5.0/3" 2026-07-01 12:00"#,
    "2026-07-01 12:00:00+02:00"
)]
#[case::posix_rule_winter(
    r#"TZ="CET-1CEST,M3.5.0,M10.5.0/3" 2026-01-15 12:00"#,
    "2026-01-15 12:00:00+01:00"
)]
#[case::posix_rule_southern(
    r#"TZ="NZST-12NZDT,M9.5.0,M4.1.0/3" 2026-01-15 12:00"#,
    "2026-01-15 12:00:00+13:00"
)]
#[case::posix_dst_name_without_rule(
    r#"TZ="EST5EDT" 2026-07-01 12:00"#,
    "2026-07-01 12:00:00-04:00"
)]
#[case::posix_quoted_name(r#"TZ="<+03>-3" 2026-07-01 12:00"#, "2026-07-01 12:00:00+03:00")]
fn test_embedded_timezone(#[case] input: &str, #[case] expected: &str) {
    check_absolute(input, expected);
}

// Zone abbreviations must resolve to the offsets GNU date assigns them,
// not to other real meanings of the same letters, e.g. BST as Bangladesh
// Standard Time rather than British Summer Time.
#[rstest]
#[case::bst("2026-06-15 12:00 BST", "2026-06-15 12:00:00+01:00")]
#[case::gst("2026-06-15 12:00 GST", "2026-06-15 12:00:00+10:00")]
#[case::ast("2026-06-15 12:00 AST", "2026-06-15 12:00:00-04:00")]
#[case::adt("2026-06-15 12:00 ADT", "2026-06-15 12:00:00-03:00")]
#[case::sst("2026-06-15 12:00 SST", "2026-06-15 12:00:00-12:00")]
fn test_zone_abbreviation_offsets(#[case] input: &str, #[case] expected: &str) {
    check_absolute(input, expected);
}

// GNU date's time-zone item documentation covers this abbreviation syntax.
// The Australian names and offsets come from the IANA Time Zone Database's
// "Australian miscellany" table:
// https://data.iana.org/time-zones/tzdb/australasia
#[rstest]
#[case::aest("2026-06-15 12:00 AEST", "2026-06-15 12:00:00+10:00")]
#[case::aedt("2026-06-15 12:00 AEDT", "2026-06-15 12:00:00+11:00")]
#[case::acst("2026-06-15 12:00 ACST", "2026-06-15 12:00:00+09:30")]
#[case::acdt("2026-06-15 12:00 ACDT", "2026-06-15 12:00:00+10:30")]
#[case::awst("2026-06-15 12:00 AWST", "2026-06-15 12:00:00+08:00")]
fn test_australian_zone_abbreviation_offsets(#[case] input: &str, #[case] expected: &str) {
    check_absolute(input, expected);
}

// A named abbreviation matching the base IANA zone keeps that zone when a
// relative adjustment crosses a daylight-saving transition.
#[test]
fn test_named_zone_keeps_base_zone_across_dst() {
    let base = "2026-01-01 00:00:00"
        .parse::<DateTime>()
        .unwrap()
        .to_zoned_datetime(TimeZone::get("America/New_York").unwrap())
        .unwrap();

    let parsed = parse_datetime::parse_datetime_at_date(base, "2026-03-07 12:00 EST 3 days")
        .unwrap()
        .expect_in_range();

    assert_eq!(parsed.datetime().to_string(), "2026-03-10T13:00:00");
    assert_eq!(parsed.offset().seconds(), -4 * 3600);
    assert_eq!(parsed.strftime("%Z").to_string(), "EDT");
}

#[test]
fn test_named_zone_preserves_month_overflow() {
    let base = "2026-01-01 00:00:00"
        .parse::<DateTime>()
        .unwrap()
        .to_zoned_datetime(TimeZone::get("America/New_York").unwrap())
        .unwrap();

    let parsed = parse_datetime::parse_datetime_at_date(base, "2026-01-31 EST +1 month")
        .unwrap()
        .expect_in_range();

    assert_eq!(parsed.datetime().to_string(), "2026-03-03T00:00:00");
    assert_eq!(parsed.offset().seconds(), -5 * 3600);
}

// Regression test for uutils/coreutils#12555.
// A fixed offset (e.g. the "UTC" keyword) must anchor the instant *before*
// relative adjustments are applied. Otherwise, when the base zone observes DST,
// adding a large relative offset drifts the wall-clock across a DST boundary
// and re-anchoring at the fixed offset bakes in the extra hour.
// "1970-01-01 UTC + N seconds" must equal exactly N seconds after the epoch,
// regardless of the base zone's DST rules.
#[test]
fn test_utc_keyword_plus_relative_seconds_across_dst() {
    // Base in a DST-observing zone (Europe/Berlin); the value only matters as
    // the default zone for interpreting the date, not the result.
    let base = "2020-06-15 12:00:00"
        .parse::<DateTime>()
        .unwrap()
        .to_zoned_datetime(TimeZone::get("Europe/Berlin").unwrap())
        .unwrap();

    // A timestamp landing in summer (CEST, UTC+2) while the epoch base is in
    // winter (CET, UTC+1), so the DST offset differs between base and result.
    let seconds = 1_780_318_971_i64;
    let input = format!("1970-01-01 UTC {seconds} seconds");

    let parsed = parse_datetime::parse_datetime_at_date(base, input)
        .unwrap()
        .expect_in_range();
    assert_eq!(parsed.timestamp().as_second(), seconds);
}

#[test]
fn test_large_offset_keeps_offset_application_order() {
    let base = "2026-03-29 12:00:00"
        .parse::<DateTime>()
        .unwrap()
        .to_zoned_datetime(TimeZone::get("Europe/Berlin").unwrap())
        .unwrap();
    let parsed = parse_datetime::parse_datetime_at_date(base.clone(), "m+24 +0 days")
        .unwrap()
        .expect_in_range();

    assert_eq!(parsed.datetime().to_string(), "2026-03-28T22:00:00");
    assert_eq!(parsed.offset().seconds(), 23 * 3600);
    let parsed = parse_datetime::parse_datetime_at_date(base, "2026-03-29 12:00 m+24")
        .unwrap()
        .expect_in_range();

    assert_eq!(parsed.datetime().to_string(), "2026-03-28T22:00:00");
    assert_eq!(parsed.offset().seconds(), 23 * 3600);
}

// The military time zone letter `j`.
//
// Every other military letter (`a`-`i`, `k`-`y`, and `z` for UTC) denotes a
// fixed offset from UTC. GNU `date` defines `j` as *local* time instead, so it
// follows the base zone's DST rules rather than pinning an offset:
//
//   $ TZ=America/New_York date -d '8j'           # 2026-08-25 08:00 -0400
//   $ TZ=America/New_York date -d '2026-01-01 j' # 2026-01-01 00:00 -0500
//   $ TZ=America/New_York date -d '8z'           # 2026-08-25 04:00 -0400
//
// Verified against GNU coreutils 9.4.
#[rstest]
// Winter: New York is on EST (UTC-5).
#[case::est("2026-01-15 12:00:00", -5 * 3600)]
// Summer: the same zone is on EDT (UTC-4). A fixed offset could not do this.
#[case::edt("2026-07-15 12:00:00", -4 * 3600)]
fn test_military_j_is_local_time(#[case] base: &str, #[case] expected_offset: i32) {
    let base = base
        .parse::<DateTime>()
        .unwrap()
        .to_zoned_datetime(TimeZone::get("America/New_York").unwrap())
        .unwrap();

    let parsed = parse_datetime::parse_datetime_at_date(base.clone(), "8j")
        .unwrap()
        .expect_in_range();

    assert_eq!(parsed.hour(), 8, "`8j` should be 08:00 local");
    assert_eq!(
        parsed.offset().seconds(),
        expected_offset,
        "`8j` should take the base zone's offset"
    );

    // `z` is UTC, so it must *not* follow the base zone. This is what
    // distinguishes `j` from every other military letter.
    let utc = parse_datetime::parse_datetime_at_date(base, "8z")
        .unwrap()
        .expect_in_range();
    assert_eq!(utc.offset().seconds(), 0, "`8z` should be UTC");
}

#[rstest]
#[case::bare("j")]
#[case::attached("8j")]
#[case::uppercase("8J")]
#[case::spaced("8 j")]
#[case::leading("j 8")]
fn test_military_j_accepted(#[case] input: &str) {
    assert!(
        parse_datetime::parse_datetime(input).is_ok(),
        "`{input}` should parse"
    );
}

#[rstest]
// `j` is a time zone item, so a second one is a repeated zone, as in GNU.
#[case::j_then_utc("8j utc")]
#[case::utc_then_j("8 utc j")]
#[case::j_twice("8 j j")]
#[case::j_then_numeric("j +05:00")]
// The whole alphabetic word is matched, so `j` never steals a prefix.
#[case::doubled_letter("jj")]
#[case::doubled_letter_after_number("8 jj")]
fn test_military_j_rejected(#[case] input: &str) {
    assert!(
        parse_datetime::parse_datetime(input).is_err(),
        "`{input}` should be rejected, as GNU date does"
    );
}

// A relative item keeps the base time of day, even when combined with a time
// zone item. Only a date, a weekday, or a lone zone item resets it to
// midnight:
//
//   $ TZ=America/New_York date -d 'j 1 day'   # tomorrow, current time of day
//   $ TZ=America/New_York date -d 'utc 1 day' # ditto, in UTC
//   $ TZ=America/New_York date -d 'j'         # today at 00:00
//   $ TZ=America/New_York date -d 'j monday'  # next monday at 00:00
//
// Verified against GNU coreutils 9.7.
#[rstest]
#[case::local_zone_and_relative("j 1 day", "2026-08-30 11:30:45")]
#[case::relative_then_local_zone("5 minutes j", "2026-08-29 11:35:45")]
#[case::offset_and_relative("utc 1 day", "2026-08-30 11:30:45")]
#[case::relative_then_offset("5 minutes utc", "2026-08-29 11:35:45")]
#[case::timezone_rule_and_relative("TZ=\"Europe/Paris\" 1 day", "2026-08-30 17:30:45")]
// Without a relative item, a zone item still truncates to midnight.
#[case::local_zone_alone("j", "2026-08-29 00:00:00")]
#[case::local_zone_and_weekday("j monday", "2026-08-31 00:00:00")]
#[case::offset_alone("utc", "2026-08-29 00:00:00")]
fn test_zone_item_keeps_time_of_day_with_relative(#[case] input: &str, #[case] expected: &str) {
    let base = "2026-08-29 11:30:45"
        .parse::<DateTime>()
        .unwrap()
        .to_zoned_datetime(TimeZone::get("America/New_York").unwrap())
        .unwrap();

    let parsed = parse_datetime::parse_datetime_at_date(base, input)
        .unwrap()
        .expect_in_range();

    assert_eq!(
        parsed.datetime().to_string(),
        expected.parse::<DateTime>().unwrap().to_string(),
        "`{input}` should resolve to {expected} in its own zone"
    );
}

// A weekday is ignored when an explicit date is given, as in GNU date
// (checked against coreutils 9.12, base Thursday 2026-10-01).
#[rstest]
#[case::mismatching_named_month("Wednesday August 17 2026", "2026-08-17 00:00:00")]
#[case::matching_named_month("Monday August 17 2026", "2026-08-17 00:00:00")]
#[case::abbreviated_with_comma("Wed, Aug 17 2026", "2026-08-17 00:00:00")]
#[case::day_month_with_comma("Wednesday, 17 August 2026", "2026-08-17 00:00:00")]
#[case::named_month_without_year("Wed Aug 17", "2026-08-17 00:00:00")]
#[case::iso_date("Wed 2026-08-17", "2026-08-17 00:00:00")]
#[case::iso_date_then_weekday("2026-08-17 Wed", "2026-08-17 00:00:00")]
#[case::us_date("Wed 08/17/2026", "2026-08-17 00:00:00")]
#[case::date_and_time("Wed 2026-08-17 10:30", "2026-08-17 10:30:00")]
#[case::time_before_date("Wed 10:30 2026-08-17", "2026-08-17 10:30:00")]
#[case::iso_datetime("2026-08-17T10:30:00 Wed", "2026-08-17 10:30:00")]
#[case::next_weekday("next Friday Sep 25 2026", "2026-09-25 00:00:00")]
#[case::next_other_weekday("next Sunday Sep 25 2026", "2026-09-25 00:00:00")]
#[case::last_weekday("last Wed 2026-08-17", "2026-08-17 00:00:00")]
#[case::ordinal_weekday("third Wed 2026-08-17", "2026-08-17 00:00:00")]
#[case::numeric_ordinal_weekday("2 Wed 2026-08-17", "2026-08-17 00:00:00")]
#[case::date_output_format("Sun Sep 25 12:00:00 AM UTC 2026", "2026-09-25 00:00:00")]
// Relative items still apply on top of the given date.
#[case::relative_day("Wed 2026-08-17 +1 day", "2026-08-18 00:00:00")]
#[case::relative_week("Wed 2026-08-17 next week", "2026-08-24 00:00:00")]
// Without a date, the weekday is still honoured.
#[case::weekday_alone("Wed", "2026-10-07 00:00:00")]
#[case::weekday_and_time("Wed 10:30", "2026-10-07 10:30:00")]
#[case::weekday_and_relative("Wed +1 day", "2026-10-08 00:00:00")]
fn test_weekday_ignored_with_explicit_date(#[case] input: &str, #[case] expected: &str) {
    let base = "2026-10-01 12:00:00"
        .parse::<DateTime>()
        .unwrap()
        .to_zoned_datetime(TimeZone::UTC)
        .unwrap();

    let parsed = parse_datetime::parse_datetime_at_date(base, input)
        .unwrap()
        .expect_in_range();

    assert_eq!(
        parsed.datetime().to_string(),
        expected.parse::<DateTime>().unwrap().to_string(),
        "`{input}` should resolve to {expected}"
    );
}

// Wall-clock times in a DST gap (New York skips 02:00-03:00 on 2024-03-10,
// Sao Paulo skipped midnight on 2018-11-04). Verified against GNU date 9.7.
#[rstest]
#[case::time_in_gap(r#"TZ="America/New_York" 2024-03-10 02:30"#)]
#[case::gap_start(r#"TZ="America/New_York" 2024-03-10 02:00"#)]
#[case::midnight_in_gap(r#"TZ="America/Sao_Paulo" 2018-11-04"#)]
fn test_local_time_in_dst_gap_is_invalid(#[case] input: &str) {
    assert!(parse_datetime::parse_datetime(input).is_err(), "{input}");
}

#[rstest]
// A time with its own zone is not moved by the local zone's gap.
#[case::utc(
    r#"TZ="America/New_York" 2024-03-10 02:30 UTC"#,
    "2024-03-10 02:30:00+00:00"
)]
#[case::z(
    r#"TZ="America/New_York" 2024-03-10T02:30:00Z"#,
    "2024-03-10 02:30:00+00:00"
)]
#[case::z_without_t(
    r#"TZ="America/New_York" 2024-03-10 02:30Z"#,
    "2024-03-10 02:30:00+00:00"
)]
#[case::numeric_offset(
    r#"TZ="America/New_York" 2024-03-10 02:30 +00:00"#,
    "2024-03-10 02:30:00+00:00"
)]
// Next to the gap, and in the repeated hour, local times still work.
#[case::after_gap(
    r#"TZ="America/New_York" 2024-03-10 03:00"#,
    "2024-03-10 03:00:00-04:00"
)]
#[case::fold(
    r#"TZ="America/New_York" 2024-11-03 01:30"#,
    "2024-11-03 01:30:00-04:00"
)]
fn test_dst_gap_neighbours(#[case] input: &str, #[case] expected: &str) {
    check_absolute(input, expected);
}

#[test]
fn test_relative_item_moves_past_dst_gap() {
    // GNU moves a relative result that lands in the gap forward.
    let parsed = parse_datetime::parse_datetime(r#"TZ="America/Sao_Paulo" 2018-11-03 +1 day"#)
        .unwrap()
        .expect_in_range();
    assert_eq!(
        parsed.to_string(),
        "2018-11-04T01:00:00-02:00[America/Sao_Paulo]"
    );
}
