//! The bounds of integer, big integer and float columns: `Attributes/{Integer,BigInt,Float}/Create.php`
//! and the ranges of `Attributes/Action.php`'s `updateAttribute()`.

use appwrite_core::database::documents::Attributes;
use appwrite_core::database::formats::{BIGINT_RANGE, FLOAT_RANGE, INT_RANGE};
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, Result};
use php_std::types::ArrayKey;
use php_std::value::Number;
use utopia_database::attribute::Format;
use utopia_database::value::{Array, to_long, to_plain};
use utopia_database::{Document, Value};
use utopia_http::Response;
use utopia_validators::object::{self, Type, Validator};

use super::columns::{Column, add};
use crate::Api;

/// The number column to create.
pub(in crate::http) struct New {
    pub key: String,
    pub required: bool,
    pub min: Option<Number>,
    pub max: Option<Number>,
    pub default: Option<Number>,
    pub array: bool,
    pub description: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::http) enum Kind {
    Integer,
    BigInteger,
    Float,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Integer => "integer",
            Self::BigInteger => "bigint",
            Self::Float => "double",
        }
    }

    fn format(self) -> &'static str {
        match self {
            Self::Integer => INT_RANGE,
            Self::BigInteger => BIGINT_RANGE,
            Self::Float => FLOAT_RANGE,
        }
    }

    /// The bounds of a column that names none.
    fn edges(self) -> (Number, Number) {
        match self {
            Self::Float => (Number::Float(-f64::MAX), Number::Float(f64::MAX)),
            _ => (Number::Int(i64::MIN), Number::Int(i64::MAX)),
        }
    }

    fn size(self, min: Number, max: Number) -> i64 {
        match self {
            Self::Integer => integer_size(min, max),
            Self::BigInteger => 8,
            Self::Float => 0,
        }
    }
}

pub(in crate::http) async fn create(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: &str,
    group: &str,
    kind: Kind,
    new: New,
) -> Result<Response> {
    let New { key, required, min, max, default, array, description } = new;
    let edges = kind.edges();
    let (min, max) = (min.unwrap_or(edges.0), max.unwrap_or(edges.1));
    let default = self::default(default);
    check(api, kind, min, max, &default)?;
    let column = Column {
        key,
        kind: kind.name(),
        size: kind.size(min, max),
        required,
        default,
        array,
        format: Some(format(kind, min, max)?),
        filters: Vec::new(),
        description,
    };
    add(context, api, database_id, group, column).await
}

/// The range an update leaves a number column with.
pub(super) struct Range {
    pub format: Format,
    /// The size an integer column needs for its bounds, when that is more than it has.
    pub size: Option<i64>,
}

/// The new range of `column`, a bound left out keeping the stored one; `None` for a column without a range.
pub(super) fn range(
    api: Api,
    column: &Document,
    min: Option<Number>,
    max: Option<Number>,
    default: &Value,
) -> Result<Option<Range>> {
    let kind = match column.string_or_empty("format").as_str() {
        INT_RANGE => Kind::Integer,
        BIGINT_RANGE => Kind::BigInteger,
        FLOAT_RANGE => Kind::Float,
        _ => return Ok(None),
    };
    let options = column.array("formatOptions");
    let stored = |name: &str, edge: Number| match options.get_str(name) {
        None | Some(Value::Null) => edge,
        Some(bound) if kind == Kind::Float => Number::Float(to_plain(bound).to_double()),
        Some(bound) => Number::Int(to_long(bound)),
    };
    let edges = kind.edges();
    let min = min.unwrap_or_else(|| stored("min", edges.0));
    let max = max.unwrap_or_else(|| stored("max", edges.1));
    check(api, kind, min, max, default)?;
    // Widened, never narrowed: that would truncate stored values.
    let widens = kind == Kind::Integer && !column.get("array").is_some_and(Value::truthy);
    let size = integer_size(min, max);
    let has = column.get("size").map_or(4, to_long);
    Ok(Some(Range { format: format(kind, min, max)?, size: (widens && size > has).then_some(size) }))
}

fn check(api: Api, kind: Kind, min: Number, max: Number, default: &Value) -> Result<()> {
    if exceeds(min, max) {
        let message = "Minimum value must be lesser than maximum value";
        return Err(Error::with_message(api.column_value_invalid(), message));
    }
    let validator = object::Range::with_format(min, max, if kind == Kind::Float { Type::Float } else { Type::Integer });
    if !matches!(default, Value::Null) && !validator.is_valid(&to_plain(default).to_json()) {
        return Err(Error::with_message(api.column_value_invalid(), validator.description()));
    }
    Ok(())
}

fn exceeds(min: Number, max: Number) -> bool {
    match (min, max) {
        (Number::Int(min), Number::Int(max)) => min > max,
        _ => double(min) > double(max),
    }
}

fn double(number: Number) -> f64 {
    match number {
        Number::Int(number) => number as f64,
        Number::Float(number) => number,
    }
}

/// `getIntegerSize()`: the bytes of a column that holds both bounds.
fn integer_size(min: Number, max: Number) -> i64 {
    let fits = |bound| matches!(bound, Number::Int(bound) if i32::try_from(bound).is_ok());
    // A minimum past the largest, or a maximum below the smallest, 4 byte value leaves the other bound out too.
    if fits(min) && fits(max) { 4 } else { 8 }
}

fn format(kind: Kind, min: Number, max: Number) -> Result<Format> {
    let mut options = Array::default();
    options.set(ArrayKey::Str("min".into()), value(min));
    options.set(ArrayKey::Str("max".into()), value(max));
    Ok(Format::new(kind.format(), options)?)
}

/// The default as the column stores it.
pub(in crate::http) fn default(number: Option<Number>) -> Value {
    number.map_or(Value::Null, value)
}

fn value(number: Number) -> Value {
    match number {
        Number::Int(number) => Value::Int(number),
        Number::Float(number) => Value::Float(number),
    }
}
