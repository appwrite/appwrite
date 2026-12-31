//! A cursor value the order compares against must be a scalar: PHP builds
//! the comparison in `SQL::cursorComparison()`, which refuses a missing (null)
//! or list value with a `TypeError`. An order on `$sequence` alone compares with
//! the utopia extension's `Query::greaterThan()` / `lessThan()`, whose
//! message differs.

#![cfg(feature = "sqlite")]

use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::adapter::{Adapter, Find};
use utopia_database::value::{Array, ArrayKey, Value};
use utopia_database::{Collection, Kind};
use utopia_query::OrderDirection;

/// PHP's message, without the call's file and line.
fn refused(given: &str) -> String {
    format!(
        "Utopia\\Database\\Adapter\\SQL::cursorComparison(): Argument #2 ($value) must be of type string|int|float|bool, {given} given, called in "
    )
}

async fn find(attribute: &str, cursor: Value, order: OrderDirection) -> utopia_database::Error {
    let adapter = Sql::connect(Engine::Sqlite, utopia_database::adapter::sql::driver::Config::memory()).await.unwrap();
    let collection = Collection::create("f", "f", vec![], vec![], None, true, Array::new()).unwrap();
    let mut values = Array::new();
    values.set(ArrayKey::from(attribute), cursor);
    let options = Find {
        order_attributes: vec![attribute.to_owned()],
        order_types: vec![order],
        cursor: values,
        ..Find::default()
    };
    adapter.find(&collection, vec![], options).await.unwrap_err()
}

#[utopia_async::test]
async fn a_null_or_list_cursor_value_is_a_type_error() {
    let error = find("title", Value::Null, OrderDirection::Asc).await;
    assert_eq!(error.kind(), Kind::TypeError);
    assert!(error.message().starts_with(&refused("null")), "{error:?}");
    let error = find("title", Value::Array(Array::from_list(vec![Value::Int(1)])), OrderDirection::Desc).await;
    assert!(error.message().starts_with(&refused("array")), "{error:?}");
    let error = find("$sequence", Value::Null, OrderDirection::Asc).await;
    assert_eq!(error.kind(), Kind::TypeError);
    assert_eq!(error.message(), "Argument must be of type string|int|float|bool");
}
