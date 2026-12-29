//! `Appwrite\Task\Validator\Cron`.

use serde_json::Value;
use utopia_validators::object::{Type, Validator};

/// `Cron`: an empty value, or an expression both `CronExpression` and the scheduler accept.
#[derive(Debug, Clone, Copy, Default)]
pub struct Cron;

impl Cron {
    /// The scheduler's parser accepts more than `CronExpression`: what only it accepts is refused
    /// here, and calendar arithmetic is left to the scheduler.
    fn accepts(expression: &str) -> bool {
        if matches!(expression, "" | "0") {
            return true;
        }
        if expression.starts_with('@') {
            return expression.trim() == expression && utopia_schedule::Cron::new(expression).is_ok();
        }
        let fields: Vec<_> = expression.split_ascii_whitespace().take(6).collect();
        let [_, _, day, _, weekday] = fields.as_slice() else {
            return false;
        };
        if (*day == "?" && *weekday == "?")
            || day.contains(['l', 'w'])
            || (day.contains(',') && day.contains(['L', 'W']))
            || day.strip_prefix("L-").is_some_and(|offset| offset.bytes().all(|b| b == b'0'))
            || weekday.split(',').any(|part| part.ends_with('l'))
        {
            return false;
        }
        for item in fields.iter().flat_map(|field| field.split(',')) {
            if let Some((base, step)) = item.split_once('/')
                && (base.bytes().all(|b| b.is_ascii_digit()) || step.starts_with('0') || step.parse::<i64>().is_err())
            {
                return false;
            }
        }
        utopia_schedule::Cron::new(expression).is_ok()
    }
}

impl Validator for Cron {
    fn kind(&self) -> Type {
        Type::String
    }

    fn description(&self) -> String {
        "String must be a valid cron expression".to_owned()
    }

    fn is_valid(&self, value: &Value) -> bool {
        value.as_str().is_some_and(Self::accepts)
    }
}
