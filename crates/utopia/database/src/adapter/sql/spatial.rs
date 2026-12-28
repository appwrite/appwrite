//! Spatial values: WKT, and the engines' binary forms.
//!
//! PHP: `Adapter\SQL\Wkt::encode()`, `SQL::convertArrayToWkt()`,
//! `getSpatialGeometryFromText()` (and SQLite's), `getSpatialAxisOrder()`,
//! and `encode()` / `decode()` (the decoding is [`crate::adapter::geometry`]'s).

use utopia_query::schema::ColumnType;

use super::{Engine, Sql};
use crate::adapter::geometry::decode_geometry;
use crate::adapter::{Adapter, Geometry};
use crate::capability::Capability;
use crate::database;
use crate::error::{Error, Result};
use crate::validator::spatial::Spatial as SpatialValidator;
use crate::value::{Array, ArrayKey, Value};

/// `$value[$i]`: an array's element, a string's byte, else `null`.
fn at(value: &Value, i: i64) -> Value {
    match value {
        Value::Array(a) => a.get(&ArrayKey::Int(i)).cloned().unwrap_or(Value::Null),
        Value::Str(s) => {
            let bytes = s.as_bytes();
            usize::try_from(i)
                .ok()
                .and_then(|i| bytes.get(i))
                .map_or(Value::Null, |b| Value::Str(crate::value::Str::from(vec![*b])))
        }
        _ => Value::Null,
    }
}

/// `"{$value}"`.
fn text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        other => crate::value::to_text(other),
    }
}

/// `Wkt::points()`: `x y` pairs joined by `, `.
fn points(value: &Value) -> String {
    let Value::Array(points) = value else {
        return String::new();
    };
    points.values().map(|p| format!("{} {}", text(&at(p, 0)), text(&at(p, 1)))).collect::<Vec<_>>().join(", ")
}

/// `is_numeric()`.
fn is_numeric(value: &Value) -> bool {
    match value {
        Value::Int(_) | Value::Float(_) => true,
        Value::Str(s) => php_std::value::numeric_bytes_ex(s.as_bytes()).is_some(),
        _ => false,
    }
}

/// `Adapter\SQL\Wkt::encode()`: the well-known text of a spatial value of
/// `kind` (a polygon may be given as one ring).
///
/// Fails ([`crate::Kind::Structure`]) for a value that is not a valid
/// geometry of the type, ([`crate::Kind::Database`]) for a type that is not
/// spatial.
pub(crate) fn wkt(value: &Value, kind: ColumnType) -> Result<String> {
    let validator = SpatialValidator::new(kind.as_str());
    if !validator.is_valid(value) {
        return Err(Error::structure(validator.description()));
    }
    match kind {
        ColumnType::Point => Ok(format!("POINT({} {})", text(&at(value, 0)), text(&at(value, 1)))),
        ColumnType::Linestring => Ok(format!("LINESTRING({})", points(value))),
        ColumnType::Polygon => {
            let first = at(value, 0);
            let single_ring = matches!(&first, Value::Array(a) if a.len() == 2)
                && is_numeric(&at(&first, 0))
                && is_numeric(&at(&first, 1));
            let rings: Vec<String> = if single_ring {
                vec![format!("({})", points(value))]
            } else {
                match value {
                    Value::Array(rings) => rings.values().map(|ring| format!("({})", points(ring))).collect(),
                    _ => Vec::new(),
                }
            };
            Ok(format!("POLYGON({})", rings.join(", ")))
        }
        other => Err(Error::database(format!("Unknown spatial type: {}", other.as_str()))),
    }
}

/// Whether a value is a list (`array_is_list()`).
fn is_list(array: &Array) -> bool {
    array.is_list()
}

/// `x y` of a point checked to be two numbers.
fn checked_point(point: &Value, message: &str) -> Result<String> {
    match point {
        Value::Array(p) if p.len() == 2 && is_numeric(&at(point, 0)) && is_numeric(&at(point, 1)) => {
            Ok(format!("{} {}", text(&at(point, 0)), text(&at(point, 1))))
        }
        _ => Err(Error::database(message.to_owned())),
    }
}

impl Sql {
    /// `convertArrayToWkt()`: `POINT(x y)`, `LINESTRING(...)` or
    /// `POLYGON((...), ...)` of a coordinate array.
    pub(crate) fn convert_array_to_wkt(geometry: &Array) -> Result<String> {
        if geometry.is_empty() || !is_list(geometry) {
            return Err(Error::database("Unrecognized geometry array format"));
        }
        let value = Value::Array(geometry.clone());
        let first = at(&value, 0);
        if geometry.len() == 2 && is_numeric(&first) && is_numeric(&at(&value, 1)) {
            return Ok(format!("POINT({} {})", text(&first), text(&at(&value, 1))));
        }
        if let Value::Array(p0) = &first
            && p0.len() == 2
            && is_numeric(&at(&first, 0))
        {
            let points = geometry
                .values()
                .map(|p| checked_point(p, "Invalid point format in geometry array"))
                .collect::<Result<Vec<_>>>()?;
            return Ok(format!("LINESTRING({})", points.join(", ")));
        }
        if matches!(&first, Value::Array(_)) && matches!(at(&first, 0), Value::Array(p00) if p00.len() == 2) {
            let mut rings = Vec::new();
            for ring in geometry.values() {
                let Value::Array(ring) = ring else {
                    return Err(Error::database("Invalid ring format in polygon geometry"));
                };
                let points = ring
                    .values()
                    .map(|p| checked_point(p, "Invalid point format in polygon ring"))
                    .collect::<Result<Vec<_>>>()?;
                rings.push(format!("({})", points.join(", ")));
            }
            return Ok(format!("POLYGON({})", rings.join(", ")));
        }
        Err(Error::database("Unrecognized geometry array format"))
    }

    /// `getSpatialGeometryFromText()`: `ST_GeomFromText(wkt, srid[, axis
    /// order])`; SQLite has no such function and takes the placeholder.
    pub(crate) fn spatial_geometry_from_text(&self, placeholder: &str, srid: Option<i64>) -> String {
        if self.engine == Engine::Sqlite {
            return placeholder.to_owned();
        }
        let srid = srid.unwrap_or(database::DEFAULT_SRID);
        let mut sql = format!("ST_GeomFromText({placeholder}, {srid}");
        if self.supports(Capability::SpatialAxisOrder) {
            sql.push_str(", ");
            sql.push_str(self.spatial_axis_order());
        }
        sql.push(')');
        sql
    }

    /// `getSpatialAxisOrder()`: the data is long-lat.
    pub(crate) fn spatial_axis_order(&self) -> &'static str {
        "'axis-order=long-lat'"
    }

    /// `encode()`: the WKT of a spatial value.
    pub(crate) fn encode(&self, value: &Value, kind: ColumnType) -> Result<String> {
        wkt(value, kind)
    }

    /// `decode()`: the coordinates of a value the engine returned for a
    /// spatial column (Postgres: hex EWKB or WKT; MariaDB and MySQL:
    /// SRID-prefixed WKB or WKT).
    pub(crate) fn decode(&self, value: &[u8], kind: ColumnType) -> Result<Value> {
        decode_geometry(self.geometry(), value, kind)
    }

    /// The form this engine returns geometries in.
    pub(crate) fn geometry(&self) -> Geometry {
        if self.engine == Engine::Postgres { Geometry::Postgres } else { Geometry::MariaDb }
    }
}
