use appwrite_core::template::{Template, escape_html};
use php_std::datetime::{DateTime, TimeZone, TzInfo};
use php_std::format::number_format;
use php_std::value::Number;
use utopia_database::datetime::Timestamp;

use crate::evaluation::{Comparator, Status};

#[derive(Default)]
pub struct Wording<'a> {
    pub subject: Option<&'a str>,
    pub heading: Option<&'a str>,
    pub summary: Option<&'a str>,
    pub value: Option<Figure<'a>>,
    pub threshold: Option<Figure<'a>>,
    pub progress: Option<Progress<'a>>,
    pub callout: Option<&'a str>,
    pub action: Option<&'a str>,
    pub link: Option<(&'a str, &'a str)>,
    pub budget: bool,
}

pub struct Figure<'a> {
    pub label: &'a str,
    pub value: &'a str,
    pub note: &'a str,
}

pub struct Progress<'a> {
    pub percent: f64,
    pub start: &'a str,
    pub end: &'a str,
}

pub struct Email<'a> {
    pub status: Status,
    pub rule: &'a str,
    pub metric: &'a str,
    pub place: &'a str,
    pub unit: &'a str,
    pub value: f64,
    pub comparator: Comparator,
    pub threshold: f64,
    pub window: Option<i64>,
    pub at: Timestamp,
    pub details: Option<(&'a str, &'a str)>,
    pub url: &'a str,
    pub location: &'a str,
    pub since: Option<Timestamp>,
    pub cooldown: i64,
    pub pause_url: &'a str,
}

impl Email<'_> {
    pub fn subject(&self, status: Status) -> String {
        let label = if status == Status::Firing { "Firing" } else { "Resolved" };
        let suffix = if self.place.is_empty() { String::new() } else { format!(" · {}", self.place) };
        format!("[{label}] {}{suffix}", self.rule)
    }

    pub fn heading(&self) -> String {
        let crossed = if self.status == Status::Firing { "is" } else { "is no longer" };
        format!("{} {crossed} {} {}", self.metric, self.comparator.phrase(), quantity(self.threshold, self.unit))
    }

    pub fn summary(&self) -> String {
        let value = quantity(self.value, self.unit);
        let threshold = quantity(self.threshold, self.unit);
        let phrase = self.comparator.phrase();
        let period = self.window.map(|window| format!(" in {}", period(window))).unwrap_or_default();
        if self.status == Status::Ok {
            return format!(
                "{} is back to {value}{period}, no longer {phrase} the {threshold} threshold.",
                self.metric
            );
        }
        let comparison = match self.ratio() {
            Some(ratio) => format!("{ratio} the {threshold} threshold"),
            None => format!("{phrase} the {threshold} threshold"),
        };
        format!("{} reached {value}{period}, {comparison}.", self.metric)
    }

    pub fn render(&self, template: Template, timezone: Option<&TimeZone>) -> String {
        self.render_with(template, timezone, &Wording::default())
    }

    pub fn render_with(&self, template: Template, timezone: Option<&TimeZone>, wording: &Wording<'_>) -> String {
        let firing = self.status == Status::Firing;
        let (border, background, color, status) = if wording.budget {
            ("#fedf89", "#fffaeb", "#93370d", "")
        } else if firing {
            ("#fecdca", "#fff1f2", "#b42318", "Firing")
        } else {
            ("#abefc6", "#ecfdf3", "#067647", "Resolved")
        };
        let pill = if status.is_empty() {
            String::new()
        } else {
            format!(
                "<td style=\"padding: 3px 10px; border-radius: 999px; border: 1px solid {border}; background-color: {background}; color: {color}; font-size: 12px; font-weight: 600; line-height: 18px; white-space: nowrap;\">&#9679;&nbsp;{status}</td><td style=\"width: 10px;\"></td>"
            )
        };
        let location = if self.location.is_empty() {
            String::new()
        } else {
            format!(
                "<p style=\"margin: 4px 0 0; color: #6c6c75; font-size: 14px; line-height: 20px;\">{}</p>",
                escape_html(self.location)
            )
        };
        let value_label =
            self.window.map(|window| format!("In {}", period(window))).unwrap_or_else(|| "Latest reading".to_owned());
        let value = quantity(self.value, self.unit);
        let value_note = if firing {
            let comparison = self.ratio().unwrap_or_else(|| capitalized(self.comparator.phrase()));
            format!("{comparison} the threshold")
        } else {
            "Back within the threshold".to_owned()
        };
        let (value_label, value, value_note) = match (self.status, self.since) {
            (Status::Ok, Some(since)) => (
                "Firing for".to_owned(),
                short_length((self.at.unix() - since.unix()).max(60)),
                format!("{} to {} UTC", date(since, None, b"H:i"), date(self.at, None, b"H:i")),
            ),
            _ => (value_label, value, value_note),
        };
        let threshold = format!("{} {}", self.comparator.symbol(), quantity(self.threshold, self.unit));
        let threshold_note = self
            .window
            .map(|window| format!("Summed over {}", length(window)))
            .unwrap_or_else(|| "Compared with the latest reading".to_owned());

        let value =
            wording.value.as_ref().map_or(Figure { label: &value_label, value: &value, note: &value_note }, |figure| {
                Figure { label: figure.label, value: figure.value, note: figure.note }
            });
        let threshold = wording.threshold.as_ref().map_or(
            Figure { label: "Threshold", value: &threshold, note: &threshold_note },
            |figure| Figure { label: figure.label, value: figure.value, note: figure.note },
        );
        let mut rows = if wording.budget { String::new() } else { row("Monitor", self.rule) };
        if let Some((label, value)) = self.details {
            rows.push_str(&row(label, value));
        }
        if firing && !wording.budget {
            let next = if self.cooldown > 0 {
                format!("On recovery, or in {} if still firing", length(self.cooldown))
            } else {
                "On recovery".to_owned()
            };
            rows.push_str(&row("Next email", &next));
        }
        let (label, url) = wording.link.unwrap_or(("Pause this monitor", if firing { self.pause_url } else { "" }));
        let link = if !url.is_empty() && !label.is_empty() {
            format!(
                "<td style=\"padding-left: 16px; vertical-align: middle;\"><a rel=\"noopener\" target=\"_blank\" href=\"{}\" style=\"color: #19191c; font-size: 14px; text-decoration: underline;\">{}</a></td>",
                escape_html(url),
                escape_html(label)
            )
        } else {
            String::new()
        };
        let callout = wording
            .callout
            .map(|text| {
                format!(
                    "<p style=\"margin: 32px 0 12px; color: #414146; font-size: 14px; line-height: 20px;\">{}</p>",
                    escape_html(text)
                )
            })
            .unwrap_or_default();
        let meter = wording.progress.as_ref().map(|progress| progress.render(color)).unwrap_or_default();

        template
            .param("{{location}}", &location, false)
            .param("{{statusPill}}", &pill, false)
            .param("{{statusSpacing}}", if status.is_empty() { "-12px" } else { "16px" }, true)
            .param("{{changedAt}}", &date(self.at, timezone, b"M j, Y, H:i T"), true)
            .param("{{callout}}", &callout, false)
            .param("{{valueLabel}}", value.label, true)
            .param("{{value}}", value.value, true)
            .param("{{valueColor}}", if firing { color } else { "#19191c" }, true)
            .param("{{valueNote}}", value.note, true)
            .param("{{thresholdLabel}}", threshold.label, true)
            .param("{{threshold}}", threshold.value, true)
            .param("{{thresholdNote}}", threshold.note, true)
            .param("{{meter}}", &meter, false)
            .param("{{rows}}", &rows, false)
            .param("{{url}}", self.url, true)
            .param("{{action}}", wording.action.unwrap_or("View alert"), true)
            .param("{{link}}", &link, false)
            .render()
    }

    fn ratio(&self) -> Option<String> {
        if !matches!(self.comparator, Comparator::Greater | Comparator::GreaterOrEqual) || self.threshold <= 0.0 {
            return None;
        }
        let ratio = self.value / self.threshold;
        (ratio >= 2.0).then(|| {
            let number = if ratio < 10.0 { decimal(ratio, 1) } else { formatted(ratio, 0) };
            format!("{number}×")
        })
    }
}

impl Progress<'_> {
    fn render(&self, color: &str) -> String {
        let percent = self.percent.clamp(0.0, 100.0).round() as u8;
        let fill = if percent == 0 {
            String::new()
        } else {
            format!(
                "<td style=\"width: {percent}%; height: 8px; background-color: {color}; border-radius: 99px; font-size: 0; line-height: 0;\">&nbsp;</td>"
            )
        };
        let rest =
            if percent == 100 { "" } else { "<td style=\"height: 8px; font-size: 0; line-height: 0;\">&nbsp;</td>" };
        format!(
            "<tr><td colspan=\"2\" style=\"padding: 12px 20px 14px; border-top: 1px solid #e8e9f0;\">\
<table role=\"presentation\" border=\"0\" cellspacing=\"0\" cellpadding=\"0\" style=\"width: 100%; background-color: #ececf1; border-radius: 99px;\"><tr>{fill}{rest}</tr></table>\
<table role=\"presentation\" border=\"0\" cellspacing=\"0\" cellpadding=\"0\" style=\"width: 100%; margin-top: 6px; color: #6c6c75; font-size: 12px; line-height: 16px;\"><tr>\
<td style=\"text-align: left;\">{}</td><td style=\"text-align: center;\"></td><td style=\"text-align: right;\">{}</td></tr></table></td></tr>",
            escape_html(self.start),
            escape_html(self.end)
        )
    }
}

fn row(label: &str, value: &str) -> String {
    format!(
        "<tr><td style=\"padding: 10px 16px 10px 0; border-top: 1px solid #e8e9f0; color: #6c6c75; width: 34%; white-space: nowrap;\">{}</td><td style=\"padding: 10px 0; border-top: 1px solid #e8e9f0; color: #19191c; word-break: break-word;\">{}</td></tr>",
        escape_html(label),
        escape_html(value)
    )
}

fn date(at: Timestamp, timezone: Option<&TimeZone>, format: &[u8]) -> String {
    let Ok(mut date) = DateTime::new(at.format().as_bytes(), None, &TzInfo::utc()) else {
        return String::new();
    };
    date.set_timezone(&timezone.cloned().unwrap_or_else(TimeZone::utc));
    String::from_utf8_lossy(&date.format(format)).into_owned()
}

fn formatted(value: f64, decimals: i64) -> String {
    String::from_utf8_lossy(&number_format(Number::Float(value), decimals, b".", b",")).into_owned()
}

fn decimal(value: f64, decimals: i64) -> String {
    formatted(value, decimals).trim_end_matches('0').trim_end_matches('.').to_owned()
}

pub fn quantity(value: f64, unit: &str) -> String {
    match unit {
        "bytes" => {
            let units = ["B", "KB", "MB", "GB", "TB", "PB"];
            let mut amount = value;
            let mut index = 0;
            while amount.abs() >= 1_000.0 && index < units.len() - 1 {
                amount /= 1_000.0;
                index += 1;
            }
            format!("{} {}", decimal(amount, 2), units[index])
        }
        "percent" => format!("{}%", decimal(value, 2)),
        "usd" => format!("${}", formatted(value, 2)),
        "mbSeconds" => format!("{} GB-hours", decimal(value / 3_600_000.0, 4)),
        unit => {
            let unit = if value == 1.0 { unit.strip_suffix('s').unwrap_or(unit) } else { unit };
            format!("{} {unit}", decimal(value, 2))
        }
    }
}

fn span(seconds: i64) -> (i64, &'static str) {
    for (unit, length) in [("day", 86_400), ("hour", 3_600), ("minute", 60)] {
        if seconds >= length && seconds % length == 0 {
            return (seconds / length, unit);
        }
    }
    (seconds, "second")
}

fn length(seconds: i64) -> String {
    let (count, unit) = span(seconds);
    format!("{count} {unit}{}", if count == 1 { "" } else { "s" })
}

fn period(seconds: i64) -> String {
    let (count, unit) = span(seconds);
    if count == 1 { format!("the last {unit}") } else { format!("the last {count} {unit}s") }
}

fn short_length(mut seconds: i64) -> String {
    let mut parts = Vec::new();
    for (unit, length) in [("d", 86_400), ("h", 3_600), ("m", 60)] {
        if seconds >= length {
            parts.push(format!("{} {unit}", seconds / length));
            seconds %= length;
        }
    }
    parts.truncate(2);
    parts.join(" ")
}

pub fn capitalized(text: &str) -> String {
    let mut text = text.to_owned();
    if let Some(first) = text.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    text
}
