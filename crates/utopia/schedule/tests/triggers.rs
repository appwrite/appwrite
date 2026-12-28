//! The triggers' occurrence math: `Cron`, `Interval`, `At` and `Shifted` over explicit windows.

mod common;

use std::time::Duration;

use common::{at, date, time};
use time::OffsetDateTime;
use time::macros::offset;
use utopia_schedule::{At, Cron, Error, Interval, Shifted, Trigger};

/// A trigger's occurrences in `[start, end)`, formatted.
fn between(trigger: &impl Trigger, start: &str, end: &str, format: &str) -> Vec<String> {
    formatted(&trigger.occurrences_between(at(start), at(end)), format)
}

fn formatted(occurrences: &[OffsetDateTime], format: &str) -> Vec<String> {
    let show = |due: &OffsetDateTime| match format {
        "H:i:s" => time(*due),
        "H:i" => time(*due)[..5].to_owned(),
        "Y-m-d" => date(*due),
        "Y-m-d H:i:s" => format!("{} {}", date(*due), time(*due)),
        _ => panic!("no such format: {format}"),
    };
    occurrences.iter().map(show).collect()
}

fn cron(expression: &str) -> Cron {
    Cron::new(expression).unwrap()
}

#[test]
fn a_cron_occurrence_on_the_window_start_belongs_to_the_window() {
    let due = between(&cron("*/15 * * * *"), "2026-08-17 16:00:00", "2026-08-17 16:01:00", "H:i:s");
    assert_eq!(due, ["16:00:00"]);
}

#[test]
fn a_cron_occurrence_on_the_window_end_belongs_to_the_next_window() {
    let due = between(&cron("*/15 * * * *"), "2026-08-17 15:45:00.000001", "2026-08-17 16:00:00", "H:i:s");
    assert!(due.is_empty());
}

#[test]
fn a_cron_boundary_occurrence_survives_a_sub_second_window_start() {
    // The window opens 59 milliseconds before a minute boundary: the exact shape of a tick
    // racing the wall clock.
    let due = between(&cron("*/15 * * * *"), "2026-08-17 15:59:59.941", "2026-08-17 16:00:59.941", "H:i:s");
    assert_eq!(due, ["16:00:00"]);
}

#[test]
fn a_cron_enumerates_every_occurrence_in_a_wide_window() {
    let due = between(&cron("*/15 * * * *"), "2026-08-18 03:00:59.5", "2026-08-18 03:31:00.5", "H:i:s");
    assert_eq!(due, ["03:15:00", "03:30:00"]);
}

#[test]
fn a_cron_reads_lists_ranges_and_steps() {
    let due = between(&cron("15,45-50/2 8 * * *"), "2026-08-17 00:00:00", "2026-08-18 00:00:00", "H:i:s");
    assert_eq!(due, ["08:15:00", "08:45:00", "08:47:00", "08:49:00"]);
}

#[test]
fn a_cron_reads_month_and_day_names_in_any_case() {
    // 2026-08-14 is a Friday, past 09:30 by noon; the 17th is the Monday after.
    let due = between(&cron("30 9 * AUG mon-Fri"), "2026-08-14 12:00:00", "2026-08-18 00:00:00", "Y-m-d H:i:s");
    assert_eq!(due, ["2026-08-17 09:30:00"]);
}

#[test]
fn seven_means_sunday() {
    let (start, end) = ("2026-08-17 00:00:01", "2026-08-31 00:00:00");
    let seven = between(&cron("0 0 * * 7"), start, end, "Y-m-d");
    assert_eq!(seven, between(&cron("0 0 * * 0"), start, end, "Y-m-d"));
    assert_eq!(seven, ["2026-08-23", "2026-08-30"]);
}

#[test]
fn a_cron_expands_macros() {
    let due = between(&cron("@daily"), "2026-08-17 00:00:01", "2026-08-19 00:00:00", "Y-m-d H:i:s");
    assert_eq!(due, ["2026-08-18 00:00:00"]);
    assert_eq!(
        between(&cron("  @Hourly\n"), "2026-08-17 00:00:01", "2026-08-17 02:00:00", "H:i"),
        ["01:00"],
        "padding and case do not matter"
    );
}

#[test]
fn restricted_day_fields_combine_with_or() {
    // Vixie cron: "the 13th, or any Friday", not "Friday the 13th".
    let due = between(&cron("0 0 13 * 5"), "2026-08-01 00:00:01", "2026-08-15 00:00:00", "Y-m-d");
    assert_eq!(due, ["2026-08-07", "2026-08-13", "2026-08-14"]);
}

#[test]
fn a_leap_day_fires_on_leap_years_only() {
    let due = between(&cron("0 12 29 2 *"), "2026-03-01 00:00:00", "2029-01-01 00:00:00", "Y-m-d H:i:s");
    assert_eq!(due, ["2028-02-29 12:00:00"]);
}

#[test]
fn a_cron_reads_the_quartz_day_extensions() {
    let cases: [(&str, &[&str]); 9] = [
        ("0 0 L * *", &["2026-01-31", "2026-02-28", "2026-03-31"]),
        ("0 0 L-2 * *", &["2026-01-29", "2026-02-26", "2026-03-29"]),
        // The 31st of March is a Tuesday; the other two months end on a weekend.
        ("0 0 LW * *", &["2026-01-30", "2026-02-27", "2026-03-31"]),
        // The 15th falls on a Sunday in February and March.
        ("0 0 15W * *", &["2026-01-15", "2026-02-16", "2026-03-16"]),
        // Never steps back into the previous month.
        ("0 0 1W * *", &["2026-01-01", "2026-02-02", "2026-03-02"]),
        ("0 0 ? * 5L", &["2026-01-30", "2026-02-27", "2026-03-27"]),
        // 7 is Sunday here, not Quartz's Saturday.
        ("0 0 ? * 7L", &["2026-01-25", "2026-02-22", "2026-03-29"]),
        ("0 0 ? * FRI#3", &["2026-01-16", "2026-02-20", "2026-03-20"]),
        ("0 0 1,L * ?", &["2026-01-01", "2026-01-31", "2026-02-01", "2026-02-28", "2026-03-01", "2026-03-31"]),
    ];
    for (expression, expected) in cases {
        let due = between(&cron(expression), "2026-01-01 00:00:00", "2026-04-01 00:00:00", "Y-m-d");
        assert_eq!(due, expected, "{expression}");
    }
}

#[test]
fn a_question_mark_reads_as_any_day() {
    let (start, end) = ("2026-01-01 00:00:00", "2026-01-08 00:00:00");
    assert_eq!(
        between(&cron("0 0 ? * *"), start, end, "Y-m-d H:i:s"),
        between(&cron("0 0 * * *"), start, end, "Y-m-d H:i:s")
    );
}

#[test]
fn a_cron_rejects_malformed_and_impossible_expressions() {
    let cases = [
        ("not a cron", "Cron expression \"not a cron\" must have exactly five fields"),
        ("* * * *", "Cron expression \"* * * *\" must have exactly five fields"),
        ("* * * * * *", "Cron expression \"* * * * * *\" must have exactly five fields"),
        ("", "Cron expression \"\" must have exactly five fields"),
        ("61 * * * *", "Cron value \"61\" is out of range 0-59"),
        ("* 24 * * *", "Cron value \"24\" is out of range 0-23"),
        ("*/0 * * * *", "Invalid cron step \"*/0\""),
        ("*/x * * * *", "Invalid cron step \"*/x\""),
        // Steps need * or a range.
        ("5/10 * * * *", "Invalid cron step \"5/10\""),
        ("5-1 * * * *", "Invalid cron range \"5-1\""),
        ("* * * FOO *", "Invalid cron value \"foo\""),
        ("*,, * * * *", "Invalid cron value \"\""),
        // A day-of-month offset past any month.
        ("* * L-31 * *", "Cron value \"l-31\" is out of range L-1-L-30"),
        // The weekday nearest a day that cannot exist.
        ("* * 32W * *", "Cron value \"32w\" is out of range 1-31"),
        // There is no sixth Monday.
        ("* * * * 1#6", "Cron value \"1#6\" is out of range 1-5 nth days of week"),
        ("* * * * 8L", "Cron value \"8\" is out of range 0-7"),
        // A bare L means nothing in day of week.
        ("* * * * L", "Invalid cron value \"l\""),
        ("0 0 31 2 *", "Cron expression \"0 0 31 2 *\" never matches a date"),
    ];
    for (expression, message) in cases {
        match Cron::new(expression) {
            Err(Error::Cron(found)) => assert_eq!(found, message, "{expression:?}"),
            other => panic!("{expression:?} must be rejected, got {other:?}"),
        }
    }
}

#[test]
fn a_cron_parses_from_a_string() {
    let parsed: Cron = "*/15 * * * *".parse().unwrap();
    assert_eq!(between(&parsed, "2026-08-17 16:00:00", "2026-08-17 16:01:00", "H:i"), ["16:00"]);
    assert!("nope".parse::<Cron>().is_err());
}

#[test]
fn windows_tile_at_every_sub_second_split_phase() {
    // Two adjacent windows split anywhere inside the two seconds around a slot select the
    // boundary occurrence exactly once: the property that makes tick phase irrelevant.
    let cron = cron("*/5 * * * *");
    let (before, after) = (at("2026-08-17 15:59:00"), at("2026-08-17 16:01:00"));
    let boundary = at("2026-08-17 16:00:00");
    for step in 0..=54 {
        let split = before + Duration::from_secs(59) + Duration::from_millis(step * 37);
        let mut selected = cron.occurrences_between(before, split);
        selected.extend(cron.occurrences_between(split, after));
        let count = selected.iter().filter(|due| **due == boundary).count();
        assert_eq!(count, 1, "a split {} ms past 15:59:59 must select 16:00:00 exactly once", step * 37);
    }
}

#[test]
fn a_cron_reads_its_expression_at_a_fixed_offset() {
    // 09:30 on the wall clock five hours behind UTC is 14:30 UTC, and the day follows that wall
    // clock too: Monday there starts at 05:00 UTC.
    let cron = cron("30 9 * * mon").at_offset(offset!(-5));
    let due = cron.occurrences_between(at("2026-08-16 00:00:00"), at("2026-08-24 00:00:00"));
    assert_eq!(formatted(&due, "Y-m-d H:i:s"), ["2026-08-17 09:30:00"]);
    assert_eq!(due, [at("2026-08-17 14:30:00")]);

    let midnight = self::cron("0 0 * * mon").at_offset(offset!(+5:30));
    let due = midnight.occurrences_between(at("2026-08-16 00:00:00"), at("2026-08-17 00:00:00"));
    assert_eq!(due, [at("2026-08-16 18:30:00")]);
}

#[test]
fn a_cron_shows_and_keeps_its_expression() {
    let cron = cron("  */15 * * * *  ");
    assert_eq!(cron.expression(), "*/15 * * * *");
    assert_eq!(cron.to_string(), "*/15 * * * *");
}

#[test]
fn interval_occurrences_sit_on_the_epoch_grid() {
    let interval = Interval::new(Duration::from_secs(900)).unwrap();
    assert_eq!(between(&interval, "2026-08-17 16:07:00", "2026-08-17 16:35:00", "H:i:s"), ["16:15:00", "16:30:00"]);
}

#[test]
fn an_interval_anchor_sets_the_phase() {
    let interval = Interval::new(Duration::from_secs(900)).unwrap().anchored_at(at("2026-08-17 16:07:30"));
    assert_eq!(between(&interval, "2026-08-17 16:08:00", "2026-08-17 16:40:00", "H:i:s"), ["16:22:30", "16:37:30"]);
}

#[test]
fn an_interval_occurrence_on_the_window_start_belongs_to_the_window() {
    let interval = Interval::new(Duration::from_secs(60)).unwrap();
    assert_eq!(between(&interval, "2026-08-17 16:07:00", "2026-08-17 16:07:30", "H:i:s"), ["16:07:00"]);
}

#[test]
fn an_interval_rejects_a_sub_second_cadence() {
    for every in [Duration::ZERO, Duration::from_millis(999)] {
        assert!(matches!(Interval::new(every), Err(Error::Interval)), "{every:?}");
    }
}

#[test]
fn an_at_fires_inside_its_window_only() {
    let once = At::new(at("2026-08-17 16:00:30"));
    assert_eq!(between(&once, "2026-08-17 16:00:00", "2026-08-17 16:01:00", "H:i:s"), ["16:00:30"]);
    assert!(between(&once, "2026-08-17 16:01:00", "2026-08-17 16:02:00", "H:i:s").is_empty());
    assert!(!once.recurring());
}

#[test]
fn an_at_catching_up_is_due_at_the_start_of_the_window_that_missed_it() {
    let once = At::new(at("2026-08-17 16:00:30")).catch_up();
    assert_eq!(between(&once, "2026-08-17 16:00:00", "2026-08-17 16:01:00", "H:i:s"), ["16:00:30"]);
    assert_eq!(between(&once, "2026-08-17 16:01:00", "2026-08-17 16:02:00", "H:i:s"), ["16:01:00"]);
    assert!(between(&once, "2026-08-17 15:00:00", "2026-08-17 16:00:00", "H:i:s").is_empty(), "never early");
}

#[test]
fn a_delay_is_anchored_to_when_it_was_scheduled() {
    let before = OffsetDateTime::now_utc();
    let delayed = At::after(Duration::from_secs(30));
    let after = OffsetDateTime::now_utc();
    assert!((before + Duration::from_secs(30)..=after + Duration::from_secs(30)).contains(&delayed.time()));
}

#[test]
fn shifted_moves_every_occurrence() {
    let shifted = Shifted::later(cron("*/15 * * * *"), Duration::from_secs(40));
    assert_eq!(between(&shifted, "2026-08-18 03:00:00", "2026-08-18 03:16:00", "H:i:s"), ["03:00:40", "03:15:40"]);
}

#[test]
fn shifted_occurrences_still_tile_across_consecutive_windows() {
    // Boundaries that fall between the true minute and the shifted one.
    let shifted = Shifted::later(cron("* * * * *"), Duration::from_secs(30));
    let edges = ["03:00:15", "03:01:15", "03:02:15", "03:03:15"];
    let seen: Vec<String> = edges
        .windows(2)
        .flat_map(|w| between(&shifted, &format!("2026-08-18 {}", w[0]), &format!("2026-08-18 {}", w[1]), "H:i:s"))
        .collect();
    assert_eq!(seen, ["03:00:30", "03:01:30", "03:02:30"]);
}

#[test]
fn shifted_keeps_the_kind_of_schedule_it_wraps() {
    assert!(Shifted::later(cron("* * * * *"), Duration::from_secs(5)).recurring());
    assert!(!Shifted::later(At::new(at("2026-08-18 03:00:00")), Duration::from_secs(5)).recurring());
}

#[test]
fn shifted_by_nothing_changes_nothing() {
    let (start, end) = ("2026-08-18 03:00:00", "2026-08-18 03:02:00");
    assert_eq!(
        between(&Shifted::later(cron("* * * * *"), Duration::from_secs(0)), start, end, "H:i:s"),
        between(&cron("* * * * *"), start, end, "H:i:s")
    );
}

#[test]
fn shifted_accepts_a_negative_shift() {
    let shifted = Shifted::earlier(cron("0 * * * *"), Duration::from_secs(10));
    assert_eq!(between(&shifted, "2026-08-18 02:59:00", "2026-08-18 03:00:00", "H:i:s"), ["02:59:50"]);
}
