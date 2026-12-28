use std::fmt;
use std::str::FromStr;

use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset};

use super::Trigger;
use crate::Error;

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

/// Whether `text` is one or more ASCII digits.
fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// The number digits spell, saturating.
fn number(digits: &str) -> i64 {
    digits.parse().unwrap_or(i64::MAX)
}

fn invalid(message: String) -> Error {
    Error::Cron(message)
}

/// How many years ahead the occurrence search scans before declaring the
/// expression impossible. February 29th recurs within 8 years; nothing a
/// five-field expression can say waits longer.
const HORIZON_YEARS: i32 = 9;

/// A Quartz day rule no plain set of days can express.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DayRule {
    /// `L` (offset 0) or `L-n`: `n` days before the last day of the month.
    Last(u8),
    /// `LW`: the last weekday of the month.
    LastWeekday,
    /// `nW`: the weekday nearest the `n`th, never crossing the month.
    Weekday(u8),
    /// `dL`: the last day `d` of the week in the month.
    LastOf(u8),
    /// `d#n`: the `n`th day `d` of the week in the month.
    Nth(u8, u8),
}

/// A recurring trigger described by a five-field cron expression: minute, hour, day of month,
/// month, day of week.
///
/// The portable cron core is supported: `*`, values, ranges (`a-b`), steps (every n-th value
/// over `*` or a range, `a-b/n`), lists (`,`), month and day names (`JAN`, `FRI`), `7` as
/// Sunday, and the `@hourly` … `@yearly` macros. Following vixie cron, a day matches when
/// *either* day field hits if both day-of-month and day-of-week are restricted, and *both*
/// otherwise.
///
/// The Quartz extensions to the two day fields are supported too, also inside a list alongside
/// plain values:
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
/// Occurrences have minute resolution. The expression is read in UTC unless
/// [`Cron::at_offset`] gives it another fixed offset. Invalid and impossible expressions (a
/// date that can never exist, like February 31st) are rejected at construction, not discovered
/// as a silent no-op at evaluation time.
///
/// ```
/// use time::macros::datetime;
/// use utopia_schedule::{Cron, Trigger};
///
/// let cron: Cron = "15,45-50/2 8 * * *".parse()?;
///
/// let due = cron.occurrences_between(datetime!(2026-08-17 00:00 UTC), datetime!(2026-08-18 00:00 UTC));
/// let due: Vec<_> = due.iter().map(|due| (due.hour(), due.minute())).collect();
/// assert_eq!(due, [(8, 15), (8, 45), (8, 47), (8, 49)]);
///
/// assert_eq!(Cron::new("0 0 31 2 *").unwrap_err().to_string(), "Cron expression \"0 0 31 2 *\" never matches a date");
/// # Ok::<(), utopia_schedule::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cron {
    expression: String,
    offset: UtcOffset,
    minutes: u64,
    hours: u64,
    days_of_month: u64,
    months: u64,
    days_of_week: u64,
    rules: Vec<DayRule>,
    day_of_month_restricted: bool,
    day_of_week_restricted: bool,
}

fn has(set: u64, value: u8) -> bool {
    set & (1 << value) != 0
}

/// The smallest member of `set` above `value`.
fn first_above(set: u64, value: u8) -> Option<u8> {
    let above = set & !((2u64 << value) - 1);
    (above != 0).then(|| above.trailing_zeros() as u8)
}

/// The first day of the month after `date`'s.
fn next_month(date: Date) -> Option<Date> {
    let year = if date.month() == Month::December { date.year() + 1 } else { date.year() };
    Date::from_calendar_date(year, date.month().next(), 1).ok()
}

impl Cron {
    /// Parses `expression`; fails with [`Error::Cron`] when it does not parse or never matches a
    /// date.
    pub fn new(expression: &str) -> Result<Self, Error> {
        let lowered = expression.trim().to_ascii_lowercase();
        let normalized = MACROS.iter().find(|(name, _)| *name == lowered).map_or(lowered.as_str(), |(_, to)| to);

        let fields: Vec<&str> = normalized.split_ascii_whitespace().collect();
        let [minute, hour, day_of_month, month, day_of_week] = fields[..] else {
            return Err(invalid(format!("Cron expression \"{expression}\" must have exactly five fields")));
        };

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
            expression: expression.trim().to_owned(),
            offset: UtcOffset::UTC,
            minutes,
            hours,
            days_of_month,
            months,
            days_of_week,
            rules,
            day_of_month_restricted: restricted(day_of_month),
            day_of_week_restricted: restricted(day_of_week),
        };

        if cron.next_match(OffsetDateTime::now_utc()).is_none() {
            return Err(invalid(format!("Cron expression \"{expression}\" never matches a date")));
        }
        Ok(cron)
    }

    /// The expression, read on the wall clock `offset` from UTC instead of in UTC.
    ///
    /// The offset is fixed: it does not follow a region's daylight saving time.
    pub fn at_offset(mut self, offset: UtcOffset) -> Self {
        self.offset = offset;
        self
    }

    /// The expression as it was given.
    pub fn expression(&self) -> &str {
        &self.expression
    }

    /// The first matching minute at or after `from`, or `None` when nothing matches within the
    /// search horizon.
    fn next_match(&self, from: OffsetDateTime) -> Option<OffsetDateTime> {
        // Occurrences are whole minutes: round any sub-minute part up.
        let local = from.to_offset(self.offset);
        let whole = local.replace_second(0).ok()?.replace_nanosecond(0).ok()?;
        let local = if whole == local { whole } else { whole.checked_add(time::Duration::MINUTE)? };

        let (mut date, mut hour, mut minute) = (local.date(), local.hour(), local.minute());
        let horizon = date.year() + HORIZON_YEARS;

        // Each pass either returns or advances the coarsest mismatching field, so sparse
        // expressions skip months at a time instead of stepping minute by minute.
        while date.year() <= horizon {
            if !has(self.months, u8::from(date.month())) {
                (date, hour, minute) = (next_month(date)?, 0, 0);
            } else if !self.day_matches(date) {
                (date, hour, minute) = (date.next_day()?, 0, 0);
            } else if !has(self.hours, hour) {
                match first_above(self.hours, hour) {
                    Some(next) => (hour, minute) = (next, 0),
                    None => (date, hour, minute) = (date.next_day()?, 0, 0),
                }
            } else if !has(self.minutes, minute) {
                match first_above(self.minutes, minute) {
                    Some(next) => minute = next,
                    None if hour < 23 => (hour, minute) = (hour + 1, 0),
                    None => (date, hour, minute) = (date.next_day()?, 0, 0),
                }
            } else {
                let time = Time::from_hms(hour, minute, 0).ok()?;
                return Some(PrimitiveDateTime::new(date, time).assume_offset(self.offset));
            }
        }
        None
    }

    fn day_matches(&self, date: Date) -> bool {
        let weekday = date.weekday().number_days_from_sunday();
        let last = date.month().length(date.year());
        if self.rules.iter().any(|rule| rule.matches(date, last, weekday)) {
            return true;
        }

        let day_of_month = has(self.days_of_month, date.day());
        let day_of_week = has(self.days_of_week, weekday);
        // Vixie cron: two restricted day fields combine with OR, so "0 0 13 * 5" means the 13th
        // *or* any Friday, not Friday the 13th.
        if self.day_of_month_restricted && self.day_of_week_restricted {
            day_of_month || day_of_week
        } else {
            day_of_month && day_of_week
        }
    }
}

impl DayRule {
    /// Whether `date`, in a month of `last` days and on `weekday` (Sunday is 0), is the day the
    /// rule names.
    fn matches(self, date: Date, last: u8, weekday: u8) -> bool {
        let day = date.day();
        match self {
            DayRule::Last(offset) => day + offset == last,
            DayRule::LastWeekday => day == nearest_weekday(date, last, last),
            DayRule::Weekday(target) => target <= last && day == nearest_weekday(date, target, last),
            DayRule::LastOf(of) => weekday == of && day + 7 > last,
            DayRule::Nth(of, nth) => weekday == of && (day - 1) / 7 + 1 == nth,
        }
    }
}

/// The weekday nearest `day` inside `date`'s month of `last` days: a Saturday shifts back, a
/// Sunday forward, and neither leaves the month.
fn nearest_weekday(date: Date, day: u8, last: u8) -> u8 {
    match date.replace_day(day).map(|target| target.weekday().number_days_from_sunday()) {
        Ok(6) if day > 1 => day - 1,
        Ok(6) => day + 2,
        Ok(0) if day < last => day + 1,
        Ok(0) => day - 2,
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
        return Ok(Some(DayRule::Last(offset as u8)));
    }
    if let Some(day) = part.strip_suffix('w').filter(|day| is_digits(day)) {
        let day = number(day);
        if !(1..=31).contains(&day) {
            return Err(invalid(format!("Cron value \"{part}\" is out of range 1-31")));
        }
        return Ok(Some(DayRule::Weekday(day as u8)));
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
        return Ok(Some(DayRule::Nth(day_of_week_value(day)?, nth as u8)));
    }
    Ok(None)
}

fn day_of_week_value(text: &str) -> Result<u8, Error> {
    let day = value(text, DAYS)?;
    if !(0..=7).contains(&day) {
        return Err(invalid(format!("Cron value \"{text}\" is out of range 0-7")));
    }
    // Both 0 and 7 mean Sunday.
    Ok((day % 7) as u8)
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

impl fmt::Display for Cron {
    /// Writes the expression.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.expression)
    }
}

impl Trigger for Cron {
    /// Every matching minute inside `[start, end)`.
    fn occurrences_between(&self, start: OffsetDateTime, end: OffsetDateTime) -> Vec<OffsetDateTime> {
        let next = |due: &OffsetDateTime| self.next_match(due.checked_add(time::Duration::MINUTE)?);
        std::iter::successors(self.next_match(start), next).take_while(|due| *due < end).collect()
    }

    /// Always: a cron expression keeps firing.
    fn recurring(&self) -> bool {
        true
    }
}
