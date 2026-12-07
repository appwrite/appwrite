use std::str::FromStr;
use std::sync::LazyLock;

use php_std::datetime::{DateTime, Modifier};

use super::Trigger;
use crate::Error;
use crate::moment;

/// The relative steps the search takes, parsed once (`modify('+1 minute')`, ...).
static MINUTE: LazyLock<Modifier> = LazyLock::new(|| step(b"+1 minute"));
static HOUR: LazyLock<Modifier> = LazyLock::new(|| step(b"+1 hour"));
static DAY: LazyLock<Modifier> = LazyLock::new(|| step(b"+1 day"));

fn step(modifier: &[u8]) -> Modifier {
    Modifier::parse(modifier).unwrap_or_else(|_| unreachable!("a relative step always parses"))
}

/// The `@` macros and the expressions they stand for.
const MACROS: &[(&str, &str)] = &[
    ("@yearly", "0 0 1 1 *"),
    ("@annually", "0 0 1 1 *"),
    ("@monthly", "0 0 1 * *"),
    ("@weekly", "0 0 * * 0"),
    ("@daily", "0 0 * * *"),
    ("@midnight", "0 0 * * *"),
    ("@hourly", "0 * * * *"),
];

/// The names a field accepts for its values, lowercase like the expression they are read from.
type Names = &'static [(&'static str, i64)];

const MONTHS: Names = &[
    ("jan", 1),
    ("feb", 2),
    ("mar", 3),
    ("apr", 4),
    ("may", 5),
    ("jun", 6),
    ("jul", 7),
    ("aug", 8),
    ("sep", 9),
    ("oct", 10),
    ("nov", 11),
    ("dec", 12),
];

const DAYS: Names = &[("sun", 0), ("mon", 1), ("tue", 2), ("wed", 3), ("thu", 4), ("fri", 5), ("sat", 6)];

/// The characters around an expression that do not count (PHP's `trim()`).
const PADDING: [char; 6] = [' ', '\n', '\r', '\t', '\x0b', '\0'];

/// What separates two fields (PCRE's `\s`).
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t'..='\r')
}

/// Whether `text` is one or more ASCII digits (PHP's `ctype_digit()`).
fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// The number digits spell, saturating like PHP's `(int)` cast.
fn number(digits: &str) -> i64 {
    digits.parse().unwrap_or(i64::MAX)
}

fn invalid(message: String) -> Error {
    Error::InvalidArgument(message)
}

/// How many years ahead the occurrence search scans before declaring the
/// expression impossible. February 29th recurs within 8 years; nothing a
/// five-field expression can say waits longer.
const HORIZON_YEARS: i64 = 9;

/// A Quartz day rule no plain set of days can express.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DayRule {
    /// `L` (offset 0) or `L-n`: `n` days before the last day of the month.
    Last(i64),
    /// `LW`: the last weekday of the month.
    LastWeekday,
    /// `nW`: the weekday nearest the `n`th, never crossing the month.
    Weekday(i64),
    /// `dL`: the last day `d` of the week in the month.
    LastOf(i64),
    /// `d#n`: the `n`th day `d` of the week in the month.
    Nth(i64, i64),
}

/// A recurring trigger described by a five-field cron expression: minute,
/// hour, day of month, month, day of week.
///
/// The portable cron core is supported: `*`, values, ranges (`a-b`), steps
/// (every n-th value over `*` or a range, `a-b/n`), lists (`,`), month and
/// day names (`JAN`, `FRI`), `7` as Sunday, and the `@hourly` … `@yearly`
/// macros. Following vixie cron, a day matches when *either* day field hits
/// if both day-of-month and day-of-week are restricted, and *both*
/// otherwise.
///
/// The Quartz extensions to the two day fields are supported too, also
/// inside a list alongside plain values:
///
/// | Field | Syntax | Meaning |
/// |---|---|---|
/// | either | `?` | no specific value, same as `*` |
/// | day of month | `L` | last day of the month |
/// | day of month | `L-3` | three days before the last day |
/// | day of month | `LW` | last weekday of the month |
/// | day of month | `15W` | weekday nearest the 15th, never crossing the month |
/// | day of week | `5L` | last Friday of the month |
/// | day of week | `FRI#3` | third Friday of the month |
///
/// Occurrences have minute resolution and keep the window's timezone.
/// Invalid and impossible expressions (a date that can never exist, like
/// February 31st) are rejected at construction, not discovered as a silent
/// no-op at evaluation time. Around daylight-saving transitions, nonexistent
/// local times follow PHP's date normalization.
///
/// ```
/// use php_std::datetime::{DateTime, Timestamp, TzInfo};
/// use utopia_schedule::{Cron, Trigger};
///
/// let at = |s: &str| DateTime::parse(s.as_bytes(), None, &TzInfo::utc(), Timestamp { sec: 0, usec: 0 }).unwrap();
/// let cron = Cron::new("15,45-50/2 8 * * *")?;
///
/// let due = cron.occurrences_between(&at("2026-08-17 00:00:00"), &at("2026-08-18 00:00:00"));
/// let due: Vec<_> = due.iter().map(|d| String::from_utf8(d.format(b"H:i")).unwrap()).collect();
/// assert_eq!(due, ["08:15", "08:45", "08:47", "08:49"]);
///
/// assert_eq!(Cron::new("0 0 31 2 *").unwrap_err().to_string(), "Cron expression \"0 0 31 2 *\" never matches a date");
/// # Ok::<(), utopia_schedule::Error>(())
/// ```
///
/// ```php
/// use Utopia\Schedule\Trigger\Cron;
///
/// $cron = new Cron('15,45-50/2 8 * * *');
///
/// $due = $cron->occurrencesBetween(new DateTimeImmutable('2026-08-17 00:00:00'), new DateTimeImmutable('2026-08-18 00:00:00'));
/// echo implode(', ', array_map(fn ($d) => $d->format('H:i'), $due)), "\n"; // 08:15, 08:45, 08:47, 08:49
///
/// try {
///     new Cron('0 0 31 2 *');
/// } catch (InvalidArgumentException $e) {
///     echo $e->getMessage(), "\n"; // Cron expression "0 0 31 2 *" never matches a date
/// }
/// ```
///
/// PHP: `Utopia\Schedule\Trigger\Cron`.
#[derive(Debug, Clone)]
pub struct Cron {
    minutes: u64,
    hours: u64,
    days_of_month: u64,
    months: u64,
    days_of_week: u64,
    rules: Vec<DayRule>,
    day_of_month_restricted: bool,
    day_of_week_restricted: bool,
}

fn has(set: u64, value: i64) -> bool {
    (0..64).contains(&value) && set & (1 << value) != 0
}

/// The smallest member of `set` above `value`.
fn first_above(set: u64, value: i64) -> Option<i64> {
    let above = if value < 0 {
        set
    } else if value >= 63 {
        0
    } else {
        set & !((2u64 << value) - 1)
    };
    (above != 0).then(|| i64::from(above.trailing_zeros()))
}

impl Cron {
    /// Parses `expression`; fails with [`Error::InvalidArgument`] when it
    /// does not parse or never matches a date.
    ///
    /// PHP: `new Cron($expression)`.
    pub fn new(expression: &str) -> Result<Self, Error> {
        let lowered = expression.trim_matches(PADDING).to_ascii_lowercase();
        let normalized = MACROS.iter().find(|(name, _)| *name == lowered).map_or(lowered.as_str(), |(_, to)| to);

        // Fields are separated by runs of whitespace; whitespace `trim()` leaves at an end
        // (a form feed) makes an empty sixth field.
        let fields: Vec<&str> = normalized.split(is_space).filter(|field| !field.is_empty()).collect();
        let [minute, hour, day_of_month, month, day_of_week] = fields[..] else {
            return Err(invalid(format!("Cron expression \"{expression}\" must have exactly five fields")));
        };
        if normalized.starts_with(is_space) || normalized.ends_with(is_space) {
            return Err(invalid(format!("Cron expression \"{expression}\" must have exactly five fields")));
        }

        let minutes = parse_field(minute, 0, 59, &[])?;
        let hours = parse_field(hour, 0, 23, &[])?;
        let months = parse_field(month, 1, 12, MONTHS)?;
        let (days_of_month, mut rules) = parse_day_field(day_of_month, 1, 31, &[], false)?;
        let (mut days_of_week, week_rules) = parse_day_field(day_of_week, 0, 7, DAYS, true)?;
        if days_of_week & (1 << 7) != 0 {
            // Both 0 and 7 mean Sunday.
            days_of_week = (days_of_week & !(1 << 7)) | 1;
        }
        rules.extend(week_rules);

        let restricted = |field: &str| field != "*" && field != "?";
        let cron = Cron {
            minutes,
            hours,
            days_of_month,
            months,
            days_of_week,
            rules,
            day_of_month_restricted: restricted(day_of_month),
            day_of_week_restricted: restricted(day_of_week),
        };

        if cron.next_match(&moment::now()).is_none() {
            return Err(invalid(format!("Cron expression \"{expression}\" never matches a date")));
        }
        Ok(cron)
    }

    /// The first matching minute at or after `from`, or `None` when nothing
    /// matches within the search horizon.
    fn next_match(&self, from: &DateTime) -> Option<DateTime> {
        // Occurrences are whole minutes: round any sub-minute part up.
        let rounded;
        let from = if from.fields().5 > 0 || from.microsecond() > 0 {
            rounded = from.modified_by(&MINUTE);
            &rounded
        } else {
            from
        };
        let (_, _, _, h, i, _) = from.fields();
        let mut candidate = from.with_time(h, i, 0, 0);
        let horizon = candidate.fields().0 + HORIZON_YEARS;

        // Each pass either returns or advances the coarsest mismatching
        // field, so sparse expressions skip months at a time instead of
        // stepping minute by minute.
        loop {
            let (year, month, ..) = candidate.fields();
            if year > horizon {
                return None;
            }

            if !has(self.months, month) {
                candidate = if month == 12 {
                    candidate.with_date(year + 1, 1, 1).with_time(0, 0, 0, 0)
                } else {
                    candidate.with_date(year, month + 1, 1).with_time(0, 0, 0, 0)
                };
                continue;
            }

            if !self.day_matches(&candidate) {
                candidate = candidate.with_time(0, 0, 0, 0).modified_by(&DAY);
                continue;
            }

            let hour = candidate.fields().3;
            if !has(self.hours, hour) {
                candidate = match first_above(self.hours, hour) {
                    None => candidate.with_time(0, 0, 0, 0).modified_by(&DAY),
                    Some(next) => candidate.with_time(next, 0, 0, 0),
                };
                continue;
            }

            let minute = candidate.fields().4;
            if !has(self.minutes, minute) {
                candidate = match first_above(self.minutes, minute) {
                    None => candidate.with_time(hour, 0, 0, 0).modified_by(&HOUR),
                    Some(next) => candidate.with_time(hour, next, 0, 0),
                };
                continue;
            }

            return Some(candidate);
        }
    }

    fn day_matches(&self, candidate: &DateTime) -> bool {
        let (_, _, day, ..) = candidate.fields();
        let weekday = candidate.day_of_week();
        let day_of_month = has(self.days_of_month, day);
        let day_of_week = has(self.days_of_week, weekday);

        if !self.rules.is_empty() {
            let last = candidate.days_in_month();
            if self.rules.iter().any(|rule| rule_matches(*rule, candidate, day, last, weekday)) {
                return true;
            }
        }

        // Vixie cron: two restricted day fields combine with OR, so
        // "0 0 13 * 5" means the 13th *or* any Friday, not Friday the 13th.
        if self.day_of_month_restricted && self.day_of_week_restricted {
            day_of_month || day_of_week
        } else {
            day_of_month && day_of_week
        }
    }
}

fn rule_matches(rule: DayRule, candidate: &DateTime, day: i64, last: i64, weekday: i64) -> bool {
    match rule {
        DayRule::Last(offset) => day == last - offset,
        DayRule::LastWeekday => day == nearest_weekday(candidate, last, last),
        DayRule::Weekday(target) => target <= last && day == nearest_weekday(candidate, target, last),
        DayRule::LastOf(of) => weekday == of && day + 7 > last,
        DayRule::Nth(of, nth) => weekday == of && (day - 1).div_euclid(7) + 1 == nth,
    }
}

/// The weekday nearest `day` inside `candidate`'s month: a Saturday shifts
/// back, a Sunday forward, and neither leaves the month.
fn nearest_weekday(candidate: &DateTime, day: i64, last: i64) -> i64 {
    let (year, month, ..) = candidate.fields();
    let target = candidate.with_date(year, month, day);
    match target.day_of_week() {
        6 => {
            if day > 1 {
                day - 1
            } else {
                day + 2
            }
        }
        0 => {
            if day < last {
                day + 1
            } else {
                day - 2
            }
        }
        _ => day,
    }
}

/// A day field, split into the plain value set and the Quartz rules that no
/// set can express. `?` reads as `*`.
fn parse_day_field(field: &str, min: i64, max: i64, names: Names, week: bool) -> Result<(u64, Vec<DayRule>), Error> {
    let field = if field == "?" { "*" } else { field };
    let mut plain = Vec::new();
    let mut rules = Vec::new();
    for part in field.split(',') {
        let rule = if week { day_of_week_rule(part)? } else { day_of_month_rule(part)? };
        match rule {
            Some(rule) => rules.push(rule),
            None => plain.push(part),
        }
    }
    let set = if plain.is_empty() { 0 } else { parse_field(&plain.join(","), min, max, names)? };
    Ok((set, rules))
}

/// `L`, `L-n`, `LW` or `nW`, or `None` when the part is a plain value.
fn day_of_month_rule(part: &str) -> Result<Option<DayRule>, Error> {
    if part == "l" {
        return Ok(Some(DayRule::Last(0)));
    }
    if part == "lw" {
        return Ok(Some(DayRule::LastWeekday));
    }
    if let Some(offset) = part.strip_prefix("l-").filter(|offset| is_digits(offset)) {
        let offset = number(offset);
        if offset > 30 {
            return Err(invalid(format!("Cron value \"{part}\" is out of range L-1-L-30")));
        }
        return Ok(Some(DayRule::Last(offset)));
    }
    if let Some(day) = part.strip_suffix('w').filter(|day| is_digits(day)) {
        let day = number(day);
        if !(1..=31).contains(&day) {
            return Err(invalid(format!("Cron value \"{part}\" is out of range 1-31")));
        }
        return Ok(Some(DayRule::Weekday(day)));
    }
    Ok(None)
}

/// `dL` or `d#n`, or `None` when the part is a plain value.
fn day_of_week_rule(part: &str) -> Result<Option<DayRule>, Error> {
    if let Some(day) = part.strip_suffix('l').filter(|day| !day.is_empty()) {
        return Ok(Some(DayRule::LastOf(day_of_week_value(day)?)));
    }
    if let Some((day, nth)) = part.rsplit_once('#').filter(|(day, nth)| !day.is_empty() && is_digits(nth)) {
        let nth = number(nth);
        if !(1..=5).contains(&nth) {
            return Err(invalid(format!("Cron value \"{part}\" is out of range 1-5 nth days of week")));
        }
        return Ok(Some(DayRule::Nth(day_of_week_value(day)?, nth)));
    }
    Ok(None)
}

fn day_of_week_value(text: &str) -> Result<i64, Error> {
    let day = value(text, DAYS)?;
    if !(0..=7).contains(&day) {
        return Err(invalid(format!("Cron value \"{text}\" is out of range 0-7")));
    }
    // Both 0 and 7 mean Sunday.
    Ok(day % 7)
}

/// The set of values a plain field lists, as bits.
fn parse_field(field: &str, min: i64, max: i64, names: Names) -> Result<u64, Error> {
    let mut set = 0u64;
    for part in field.split(',') {
        let (range, step) = match part.split_once('/') {
            Some((range, step)) if is_digits(step) && number(step) >= 1 => (range, number(step)),
            Some(_) => return Err(invalid(format!("Invalid cron step \"{part}\""))),
            None => (part, 1),
        };

        let (low, high) = if range == "*" {
            (min, max)
        } else if let Some((low, high)) = range.split_once('-') {
            let (low, high) = (value(low, names)?, value(high, names)?);
            if low > high {
                return Err(invalid(format!("Invalid cron range \"{part}\"")));
            }
            (low, high)
        } else {
            if step > 1 {
                // Steps apply to * or to a range, as in vixie cron.
                return Err(invalid(format!("Invalid cron step \"{part}\"")));
            }
            let single = value(range, names)?;
            (single, single)
        };

        if low < min || high > max {
            return Err(invalid(format!("Cron value \"{part}\" is out of range {min}-{max}")));
        }

        // A step past the range (`*/100`) selects the low end only.
        let step = usize::try_from(step).unwrap_or(usize::MAX);
        for value in (low..=high).step_by(step) {
            set |= 1 << value;
        }
    }
    Ok(set)
}

/// A number, or one of the field's names.
fn value(text: &str, names: Names) -> Result<i64, Error> {
    if is_digits(text) {
        return Ok(number(text));
    }
    names
        .iter()
        .find(|(name, _)| *name == text)
        .map(|(_, value)| *value)
        .ok_or_else(|| invalid(format!("Invalid cron value \"{text}\"")))
}

impl FromStr for Cron {
    type Err = Error;

    /// Parses an expression, as [`Cron::new`] does.
    fn from_str(expression: &str) -> Result<Self, Error> {
        Self::new(expression)
    }
}

impl Trigger for Cron {
    /// Every matching minute inside `[start, end)`, in `start`'s timezone.
    fn occurrences_between(&self, start: &DateTime, end: &DateTime) -> Vec<DateTime> {
        let mut occurrences = Vec::new();
        let mut due = self.next_match(start);
        while let Some(current) = due {
            if current >= *end {
                break;
            }
            due = self.next_match(&current.modified_by(&MINUTE));
            occurrences.push(current);
        }
        occurrences
    }

    /// Always: a cron expression keeps firing.
    fn recurring(&self) -> bool {
        true
    }
}
