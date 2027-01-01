/// Validated schedule inputs. A cron expression and a positive interval are mutually exclusive.
pub(crate) struct Schedule {
    pub cron: String,
    pub interval: i64,
}

impl Schedule {
    pub fn create(cron: String, interval: i64) -> Option<Self> {
        if !cron.is_empty() && interval != 0 {
            return None;
        }
        Some(Self { cron, interval })
    }

    /// Older clients omit the interval. Keep it unless a new cron expression replaces it.
    pub fn update(self, cron: Option<String>, interval: Option<i64>) -> Option<Self> {
        // Update uses PHP empty(), which treats the string "0" as empty. Create uses !== ''.
        let replaces_interval = !matches!(cron.as_deref(), None | Some("" | "0"));
        if replaces_interval && interval.unwrap_or_default() != 0 {
            return None;
        }
        let interval = interval.unwrap_or(if replaces_interval { 0 } else { self.interval });
        let cron = cron.unwrap_or_else(|| if interval == 0 { self.cron } else { String::new() });
        Some(Self { cron, interval })
    }
}
