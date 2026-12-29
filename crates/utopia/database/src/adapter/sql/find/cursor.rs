//! Cursors, orders and pages, the bounded page of a left-joined read, and
//! the vector order of PostgreSQL.
//!
//! PHP: `SQL::applyFindCursor()`, `cursorConditions()`, `cursorEquality()`,
//! `nullableCursorComparison()`, `getVectorCursorCondition()`,
//! `applyFindPage()`, `boundsJoinedSort()` and `sortKeyLength()` (MariaDB,
//! MySQL), `boundedSorts()`, `boundedSortColumn()`, `boundedSortValue()`,
//! `boundedPage()`, `joinFromBoundedPage()`, `isMainSearch()`,
//! `mainOrderPrefix()`, `isMainRowCondition()`, `joinAliasOf()`,
//! `getNullOrder()`, `getVectorOrderRaw()`, `getSqlReadableDistance()` (and
//! PostgreSQL's), `Adapter\SQL\BoundedPage`.

use utopia_query::Compiler as _;
use utopia_query::builder::Statement;
use utopia_query::schema::ColumnType;
use utopia_query::{CursorDirection, Method, OrderDirection};

use super::super::{Engine, Sql};
use super::{
    COLLECTION_GRANTED, Expression, JOIN_DEFINITIONS, JoinAlias, ROW_CONDITION_GROUPS, UNBOUNDED_LIMIT, all_of, any_of,
    from_sub, wrap,
};
use crate::adapter::Adapter as _;
use crate::attribute::Attribute;
use crate::builder::SqlBuilder;
use crate::collection::Collection;
use crate::document;
use crate::error::{Error, Result};
use crate::event::Event;
use crate::permission::PermissionType;
use crate::query::Query;
use crate::storage;
use crate::value::{Array, Value};

/// The collection whose shared-table pages skip the primary key's order
/// ([`Sql::ignores_primary_order`]): a project's users.
pub(crate) const PRIMARY_ORDER_IGNORED: &str = "users";

/// The smallest offset whose page MariaDB and MySQL read as a deferred join
/// ([`Sql::read_deferred_page`]). Below it the page reads its rows directly,
/// as PHP does: it skips too few rows for the second statement to pay.
pub(crate) const DEFERRED_PAGE_OFFSET: i64 = 1_000;

/// The alias of the derived table of a deferred page's ids.
const DEFERRED_PAGE_ALIAS: &str = "page_ids";

/// The column of a deferred page's ids.
const DEFERRED_PAGE_ID: &str = "page_id";

/// How many leading characters MariaDB and MySQL sort and page a text column
/// on (`sortKeyLength()`).
const SORT_KEY_LENGTH: i64 = 256;

/// The column types that `boundedSorts()` bounds when the engine stores them
/// as one of [`BOUNDED_SQL_TYPES`].
const TEXT_TYPES: [ColumnType; 4] =
    [ColumnType::String, ColumnType::Text, ColumnType::MediumText, ColumnType::LongText];

/// The SQL types no index serves the order of.
const BOUNDED_SQL_TYPES: [&str; 3] = ["TEXT", "MEDIUMTEXT", "LONGTEXT"];

/// The order attributes a read sorts and pages on their leading
/// [`SORT_KEY_LENGTH`] characters, and the alias of its main table. None by
/// default.
#[derive(Debug, Clone, Default)]
pub(crate) struct BoundedSorts {
    attributes: Vec<String>,
    alias: String,
}

impl BoundedSorts {
    fn contains(&self, attribute: &str) -> bool {
        self.attributes.iter().any(|bounded| bounded == attribute)
    }
}

/// The main rows a left-joined read's page can come from: the first `rows`
/// main documents in the main order of the read that meet its main
/// conditions and its searches.
///
/// PHP: `Utopia\Database\Adapter\SQL\BoundedPage`.
#[derive(Debug, Clone)]
pub(crate) struct BoundedPage {
    /// The main order attributes.
    pub order_attributes: Vec<String>,
    /// Their directions.
    pub order_types: Vec<OrderDirection>,
    /// How many main rows the page can come from.
    pub rows: i64,
    /// The read's conditions on main attributes, its searches included.
    pub conditions: Vec<Query>,
    /// The read's searches the adapter compiles itself.
    pub adapter_conditions: Vec<Query>,
    /// The positions of the read's own searches among its queries.
    searches: Vec<usize>,
    /// The positions of its adapter searches among the adapter's queries.
    adapter_searches: Vec<usize>,
}

impl BoundedPage {
    /// `withoutSearches($queries)` of the read's queries.
    pub(crate) fn without_searches(&self, queries: &[Query]) -> Vec<Query> {
        queries.iter().enumerate().filter(|(i, _)| !self.searches.contains(i)).map(|(_, q)| q.clone()).collect()
    }

    /// `withoutSearches($adapterFilterQueries)`.
    pub(crate) fn without_adapter_searches(&self, queries: &[Query]) -> Vec<Query> {
        queries.iter().enumerate().filter(|(i, _)| !self.adapter_searches.contains(i)).map(|(_, q)| q.clone()).collect()
    }
}

/// A cursor's value (`$cursor[$attribute]`, `null` when missing).
fn cursor_value(cursor: &Array, attribute: &str) -> Value {
    cursor.get_str(attribute).cloned().unwrap_or(Value::Null)
}

/// Whether a cursor value is the `string|int|float|bool` a comparison takes.
fn is_comparable(value: &Value) -> bool {
    !matches!(value, Value::Null | Value::Array(_) | Value::Object(_) | Value::Ext(_))
}

/// A cursor value as `Query::lessThan()` / `greaterThan()` take it. `Utopia\Query\Query` is the utopia
/// extension's class, which refuses any other value with a `TypeError` before the statement is built
/// (`crates/extension/src/query/value.rs`, `scalar()`).
fn sequence_value(value: &Value) -> Result<utopia_query::Value> {
    if !is_comparable(value) {
        return Err(Error::new(crate::Kind::TypeError, "Argument must be of type string|int|float|bool"));
    }
    Ok(crate::value::to_query(value))
}

/// Refuses a cursor value `SQL::cursorComparison()` does not take, with PHP's `TypeError`.
fn assert_comparable(value: &Value) -> Result<()> {
    if !is_comparable(value) {
        return Err(Error::new(
            crate::Kind::TypeError,
            format!(
                "Utopia\\Database\\Adapter\\SQL::cursorComparison(): Argument #2 ($value) must be of type string|int|float|bool, {} given, called in /usr/src/code/vendor/utopia-php/database/src/Database/Adapter/SQL.php on line 5940",
                value.debug_type()
            ),
        ));
    }
    Ok(())
}

/// A cursor value cut to what a bounded sort reads of it (`boundedSortValue()`).
fn bounded_sort_value(value: &Value) -> Result<utopia_query::Value> {
    let Value::Str(text) = value else {
        return Ok(crate::value::to_query(value));
    };
    let cut = php_std::mb::mb_substr(text.as_bytes(), 0, Some(SORT_KEY_LENGTH))
        .map_err(|e| Error::new(crate::Kind::ValueError, e.to_string()))?;
    Ok(utopia_query::Value::Str(cut.into()))
}

/// The rows after a cursor value in one order position (`cursorComparison()`).
/// With `bounded`, the expression the read sorts the attribute on, the value
/// is cut to the same length: compared whole, it would skip or repeat rows
/// the sort ties.
fn cursor_comparison(
    attribute: &str,
    value: &Value,
    direction: OrderDirection,
    bounded: Option<String>,
) -> Result<utopia_query::Query> {
    let descending = direction == OrderDirection::Desc;
    if let Some(column) = bounded {
        let operator = if descending { "<" } else { ">" };
        let bindings = utopia_query::list([bounded_sort_value(value)?]);
        return Ok(utopia_query::Query::raw(format!("{column} {operator} ?"), bindings));
    }
    let value = crate::value::to_query(value);
    Ok(if descending {
        utopia_query::Query::less_than(attribute, value)
    } else {
        utopia_query::Query::greater_than(attribute, value)
    })
}

/// The direction an order runs in, flipped before a cursor.
fn directed(order_type: OrderDirection, cursor_direction: CursorDirection) -> OrderDirection {
    if cursor_direction == CursorDirection::Before {
        if order_type == OrderDirection::Asc { OrderDirection::Desc } else { OrderDirection::Asc }
    } else {
        order_type
    }
}

/// The order type at a position (`$orderTypes[$i] ?? Asc`).
fn order_type(order_types: &[OrderDirection], i: usize) -> OrderDirection {
    order_types.get(i).copied().unwrap_or(OrderDirection::Asc)
}

impl Sql {
    /// `getNullOrder()`: the direction the engine sorts null first in.
    pub(crate) fn null_order(&self) -> OrderDirection {
        if self.engine == Engine::Postgres { OrderDirection::Desc } else { OrderDirection::Asc }
    }

    /// `boundsJoinedSort()`: MariaDB and MySQL read a left-joined page from
    /// a derived table of the main rows it can come from.
    pub(crate) fn bounds_joined_sort(&self) -> bool {
        self.engine.is_mariadb_family()
    }

    /// `boundedSorts()`: the orders on attributes, the main collection's or a
    /// joined one's, that MariaDB and MySQL store as `TEXT`, `MEDIUMTEXT` or
    /// `LONGTEXT`. No index serves their order, and MySQL's `NO PAD`
    /// collations sort on a whole value, so one larger than the sort buffer
    /// fails the read ("Out of sort memory"); `PAD SPACE` ones tie values
    /// past `max_sort_length` bytes that a cursor on whole values tells apart.
    pub(crate) fn bounded_sorts(
        &self,
        collection: &Collection,
        order_attributes: &[String],
        joins: &[JoinAlias],
        alias: &str,
    ) -> Result<BoundedSorts> {
        let mut bounded = BoundedSorts { attributes: Vec::new(), alias: alias.to_owned() };
        if !self.engine.is_mariadb_family() || order_attributes.is_empty() {
            return Ok(bounded);
        }
        let declared = collection.attributes()?;
        for order in order_attributes {
            // A joined attribute wins over a main one of the same name, as PHP's map of them has it.
            let joined = order.split_once('.').and_then(|(prefix, key)| {
                let join = joins.iter().rfind(|join| join.alias == prefix)?;
                let Some(Value::Array(definitions)) = collection.get(JOIN_DEFINITIONS) else { return None };
                let Some(Value::Array(definitions)) = definitions.get_str(&join.table) else { return None };
                match definitions.get_str(key) {
                    Some(Value::Ext(crate::value::Ext::Document(definition))) => Some(definition),
                    _ => None,
                }
            });
            let attribute = match joined {
                Some(definition) => Some(Attribute::from_document(definition)?),
                None => declared.iter().rfind(|attribute| attribute.key == *order).cloned(),
            };
            if let Some(attribute) = attribute
                && !attribute.array
                && TEXT_TYPES.contains(&attribute.kind)
                && BOUNDED_SQL_TYPES.contains(&self.attribute_sql_type(&attribute)?.as_str())
            {
                bounded.attributes.push(order.clone());
            }
        }
        Ok(bounded)
    }

    /// `boundedSortColumn()`: what a read sorts and pages `attribute` on, by
    /// its column `key`, when it is one of the `bounded` ones.
    pub(crate) fn bounded_sort_column(&self, attribute: &str, key: &str, bounded: &BoundedSorts) -> Option<String> {
        bounded
            .contains(attribute)
            .then(|| format!("LEFT({}, {SORT_KEY_LENGTH})", self.quote_order_column(key, &bounded.alias)))
    }

    /// `getVectorOrderRaw()`: PostgreSQL's distance of a vector query, the
    /// query's attribute set to its column; `None` elsewhere.
    pub(crate) fn vector_order_raw(&self, query: &mut Query, alias: &str) -> Option<Expression> {
        if self.engine != Engine::Postgres {
            return None;
        }
        let column = storage::column(query.attribute()).to_owned();
        query.set_attribute(column.as_str());
        let attribute = self.quote(&self.filter(&column));
        let quoted_alias = self.quote(alias);

        // `array_map()` keeps the keys: a map is encoded as a JSON object,
        // which the engine then refuses (`Adapter/Postgres.php` line 1842).
        let vector: Array = match query.values().values().next() {
            Some(utopia_query::Value::Array(values)) => values
                .iter()
                .map(|(k, v)| {
                    let v = crate::value::from_query(v);
                    (k.to_owned(), Value::Float(if super::is_numeric(&v) { v.to_double() } else { 0.0 }))
                })
                .collect(),
            _ => Array::new(),
        };
        let vector =
            php_std::json::encode(&Value::Array(vector), php_std::json::Flags::NONE, php_std::json::DEFAULT_DEPTH)
                .unwrap_or_default();

        let expression = match query.method() {
            Method::VectorDot => format!("({quoted_alias}.{attribute} <#> ?::vector)"),
            Method::VectorCosine => format!("({quoted_alias}.{attribute} <=> ?::vector)"),
            Method::VectorEuclidean => format!("({quoted_alias}.{attribute} <-> ?::vector)"),
            _ => return None,
        };
        Some(Expression::new(expression, vec![utopia_query::Value::Str(vector.as_str().into())]))
    }

    /// `getSqlReadableDistance()`: PostgreSQL reads the distance as text.
    pub(crate) fn readable_distance(&self, distance: &str) -> String {
        if self.engine == Engine::Postgres { format!("{distance}::text") } else { distance.to_owned() }
    }

    /// `getVectorCursorCondition()`: the rows after a vector cursor, by
    /// distance and then by the order attributes.
    #[expect(
        clippy::too_many_arguments,
        reason = "independent inputs; bundling them into a struct is an API change, outside the lint policy"
    )]
    pub(crate) fn vector_cursor_condition(
        &self,
        vector: &Expression,
        distance: f64,
        order_attributes: &[String],
        order_types: &[OrderDirection],
        cursor: &Array,
        cursor_direction: CursorDirection,
        alias: &str,
        join_aliases: &[String],
        nullable: bool,
    ) -> Result<Expression> {
        let distance = php_std::json::encode(&Value::Float(distance), php_std::json::Flags::THROW_ON_ERROR, 512)
            .map_err(|e| Error::new(crate::Kind::Json, e.to_string()))?;
        let distance = utopia_query::Value::Str(distance.as_str().into());
        let distance_operator = if cursor_direction == CursorDirection::Before { "<" } else { ">" };
        let mut clauses = vec![format!("({}) {distance_operator} ?", vector.sql)];
        let mut bindings = vector.bindings.clone();
        bindings.push(distance.clone());

        for (index, attribute) in order_attributes.iter().enumerate() {
            if !cursor.contains_key(&super::key(attribute)) {
                return Err(Error::query(format!("Vector cursor is missing order attribute '{attribute}'")));
            }
            let mut parts = vec![format!("({}) = ?", vector.sql)];
            let mut clause_bindings = vector.bindings.clone();
            clause_bindings.push(distance.clone());

            for previous in &order_attributes[..index] {
                if !cursor.contains_key(&super::key(previous)) {
                    return Err(Error::query(format!("Vector cursor is missing order attribute '{previous}'")));
                }
                let column = self.quote_order_column(&self.qualify_order_attribute(previous, join_aliases), alias);
                let value = cursor_value(cursor, previous);
                if nullable && value == Value::Null {
                    parts.push(format!("{column} IS NULL"));
                    continue;
                }
                parts.push(format!("{column} = ?"));
                clause_bindings.push(crate::value::to_query(&value));
            }

            let direction = directed(order_type(order_types, index), cursor_direction);
            let operator = if direction == OrderDirection::Desc { "<" } else { ">" };
            let column = self.quote_order_column(&self.qualify_order_attribute(attribute, join_aliases), alias);
            let value = cursor_value(cursor, attribute);
            if nullable && value == Value::Null {
                if direction != self.null_order() {
                    continue;
                }
                parts.push(format!("{column} IS NOT NULL"));
            } else if nullable && direction != self.null_order() {
                parts.push(format!("COALESCE({column} {operator} ?, TRUE)"));
                clause_bindings.push(crate::value::to_query(&value));
            } else {
                parts.push(format!("{column} {operator} ?"));
                clause_bindings.push(crate::value::to_query(&value));
            }
            clauses.push(format!("({})", parts.join(" AND ")));
            bindings.extend(clause_bindings);
        }

        Ok(Expression::new(format!("({})", clauses.join(" OR ")), bindings))
    }

    /// `applyFindCursor()`: the rows after the cursor, in the order's
    /// direction.
    #[expect(
        clippy::too_many_arguments,
        reason = "independent inputs; bundling them into a struct is an API change, outside the lint policy"
    )]
    pub(crate) fn apply_find_cursor(
        &self,
        builder: &mut SqlBuilder,
        order_attributes: &[String],
        order_types: &[OrderDirection],
        cursor: &Array,
        cursor_direction: CursorDirection,
        join_aliases: &[String],
        nullable: bool,
        bounded: &BoundedSorts,
    ) -> Result<()> {
        if cursor.is_empty() {
            return Ok(());
        }
        let conditions = self.cursor_conditions(
            order_attributes,
            order_types,
            cursor,
            cursor_direction,
            join_aliases,
            nullable,
            bounded,
        )?;
        if conditions.is_empty() {
            return Ok(());
        }
        builder.filter(vec![any_of(conditions).into_inner()]);
        Ok(())
    }

    /// `cursorConditions()`: one condition per order position.
    #[expect(
        clippy::too_many_arguments,
        reason = "independent inputs; bundling them into a struct is an API change, outside the lint policy"
    )]
    fn cursor_conditions(
        &self,
        order_attributes: &[String],
        order_types: &[OrderDirection],
        cursor: &Array,
        cursor_direction: CursorDirection,
        join_aliases: &[String],
        nullable: bool,
        bounded: &BoundedSorts,
    ) -> Result<Vec<Query>> {
        let mut conditions = Vec::new();
        for (i, original) in order_attributes.iter().enumerate() {
            let kind = order_type(order_types, i);
            if kind == OrderDirection::Random {
                continue;
            }
            let direction = directed(kind, cursor_direction);
            let internal = self.qualify_order_attribute(original, join_aliases);

            if !nullable && order_attributes.len() == 1 && i == 0 && original == crate::document::SEQUENCE {
                let value = sequence_value(&cursor_value(cursor, original))?;
                conditions.push(wrap(if direction == OrderDirection::Desc {
                    utopia_query::Query::less_than(internal, value)
                } else {
                    utopia_query::Query::greater_than(internal, value)
                }));
                break;
            }

            let mut and = Vec::new();
            for previous in &order_attributes[..i] {
                and.push(self.cursor_equality(previous, cursor, join_aliases, nullable, bounded)?);
            }

            let value = cursor_value(cursor, original);
            let column = self.bounded_sort_column(original, &internal, bounded);
            if nullable {
                match self.nullable_cursor_comparison(&internal, &value, direction, column)? {
                    Some(comparison) => and.push(comparison),
                    None => continue,
                }
            } else {
                assert_comparable(&value)?;
                and.push(wrap(cursor_comparison(&internal, &value, direction, column)?));
            }
            conditions.push(all_of(and));
        }
        Ok(conditions)
    }

    /// `cursorEquality()`: the rows tied with the cursor on an attribute.
    fn cursor_equality(
        &self,
        attribute: &str,
        cursor: &Array,
        join_aliases: &[String],
        nullable: bool,
        bounded: &BoundedSorts,
    ) -> Result<Query> {
        let column = self.qualify_order_attribute(attribute, join_aliases);
        let value = cursor_value(cursor, attribute);
        if nullable && value == Value::Null {
            return Ok(wrap(utopia_query::Query::is_null(column)));
        }
        if let Some(column) = self.bounded_sort_column(attribute, &column, bounded) {
            let bindings = utopia_query::list([bounded_sort_value(&value)?]);
            return Ok(wrap(utopia_query::Query::raw(format!("{column} = ?"), bindings)));
        }
        Ok(wrap(utopia_query::Query::equal(column, vec![crate::value::to_query(&value)])))
    }

    /// `nullableCursorComparison()`: the rows after a cursor value in one
    /// order position, nulls placed as the engine sorts them.
    fn nullable_cursor_comparison(
        &self,
        attribute: &str,
        value: &Value,
        direction: OrderDirection,
        bounded: Option<String>,
    ) -> Result<Option<Query>> {
        let nulls_first = direction == self.null_order();
        if *value == Value::Null {
            return Ok(nulls_first.then(|| wrap(utopia_query::Query::is_not_null(attribute))));
        }
        let comparison = cursor_comparison(attribute, value, direction, bounded)?;
        if nulls_first {
            return Ok(Some(wrap(comparison)));
        }
        Ok(Some(wrap(utopia_query::Query::or([comparison, utopia_query::Query::is_null(attribute)]))))
    }

    /// The engine's random order, as SQL.
    fn random_order(&self) -> Result<String> {
        let mut dialect = self.dialect_builder();
        let query = utopia_query::Query::order_random();
        crate::each_builder!(&mut dialect, b => b.compile_order(&query)).map_err(crate::query::query_error)
    }

    /// `applyFindPage()`: the order, limit and offset; after a union, the
    /// union read as one table (ordered by the columns its halves project).
    #[expect(
        clippy::too_many_arguments,
        reason = "independent inputs; bundling them into a struct is an API change, outside the lint policy"
    )]
    pub(crate) fn apply_find_page(
        &self,
        builder: &mut SqlBuilder,
        order_attributes: &[String],
        order_types: &[OrderDirection],
        limit: Option<i64>,
        offset: Option<i64>,
        cursor_direction: CursorDirection,
        after_union: bool,
        join_aliases: &[String],
        bounded: &BoundedSorts,
    ) -> Result<()> {
        let limit = if limit.is_none() && offset.is_some() { Some(UNBOUNDED_LIMIT) } else { limit };

        if after_union {
            let quote = self.identifier_quote();
            let random = self.random_order()?;
            let types: Vec<OrderDirection> = (0..order_attributes.len()).map(|i| order_type(order_types, i)).collect();
            builder_after_build(builder, move |result: Statement| {
                let mut sql = result.query.clone();
                let mut bindings = result.bindings.clone();
                let mut order_parts = Vec::new();
                for (i, kind) in types.iter().enumerate() {
                    if *kind == OrderDirection::Random {
                        order_parts.push(random.clone());
                        sql = format!("SELECT * FROM ({}) AS {quote}{}{quote}", result.query, super::FOJ_ROWS_ALIAS);
                        continue;
                    }
                    let direction = directed(*kind, cursor_direction);
                    order_parts.push(format!(
                        "{quote}{}{i}{quote}{}",
                        super::super::row::FOJ_ORDER_ALIAS_PREFIX,
                        if direction == OrderDirection::Desc { " DESC" } else { " ASC" }
                    ));
                }
                if !order_parts.is_empty() {
                    sql.push_str(" ORDER BY ");
                    sql.push_str(&order_parts.join(", "));
                }
                if let Some(limit) = limit {
                    sql.push_str(" LIMIT ?");
                    bindings.push(utopia_query::Value::Int(limit));
                }
                if let Some(offset) = offset {
                    sql.push_str(" OFFSET ?");
                    bindings.push(utopia_query::Value::Int(offset));
                }
                let mut statement = result;
                statement.query = sql;
                statement.bindings = bindings;
                Ok(statement)
            });
            return Ok(());
        }

        // The builder emits raw orders before its own, so once one order is raw every order is, to keep their places.
        let raw = order_attributes.iter().any(|attribute| bounded.contains(attribute));
        for (i, original) in order_attributes.iter().enumerate() {
            let kind = order_type(order_types, i);
            if kind == OrderDirection::Random {
                if raw {
                    let random = self.random_order()?;
                    crate::each_builder!(&mut *builder, b => { b.order_by_raw(random, Vec::<utopia_query::Value>::new()); });
                } else {
                    builder.sort_random();
                }
                continue;
            }
            let internal = self.qualify_order_attribute(original, join_aliases);
            if raw {
                let column = self
                    .bounded_sort_column(original, &internal, bounded)
                    .unwrap_or_else(|| self.quote_order_column(&internal, &bounded.alias));
                let descending = directed(kind, cursor_direction) == OrderDirection::Desc;
                let order = format!("{column} {}", if descending { "DESC" } else { "ASC" });
                crate::each_builder!(&mut *builder, b => { b.order_by_raw(order, Vec::<utopia_query::Value>::new()); });
                continue;
            }
            if directed(kind, cursor_direction) == OrderDirection::Desc {
                builder.sort_desc(&internal);
            } else {
                builder.sort_asc(&internal);
            }
        }
        if let Some(limit) = limit {
            builder.limit(limit);
        }
        if let Some(offset) = offset {
            builder.offset(offset);
        }
        Ok(())
    }

    /// Whether a read reads its page as a deferred join
    /// ([`Sql::read_deferred_page`]): on MariaDB and MySQL, under shared
    /// tables, a limited page at least [`DEFERRED_PAGE_OFFSET`] rows in of
    /// a read with no queries (filters, searches, selections or joins; a
    /// cursor is kept), ordered by `$sequence` alone. That order is total,
    /// and the `(_tenant, _id)` index holds it, so the page's ids come from
    /// that index alone. Other reads keep the plan PHP's statement gets.
    pub(crate) fn defers_page(
        &self,
        queries: &[Query],
        order_attributes: &[String],
        order_types: &[OrderDirection],
        limit: Option<i64>,
        offset: Option<i64>,
    ) -> bool {
        self.engine.is_mariadb_family()
            && self.shared_tables()
            && queries.is_empty()
            && limit.is_some()
            && offset.is_some_and(|o| o >= DEFERRED_PAGE_OFFSET)
            && order_attributes.len() == 1
            && order_attributes[0] == document::SEQUENCE
            && order_type(order_types, 0) != OrderDirection::Random
    }

    /// Reads the page of `page`, a read [`Sql::defers_page`] accepts with
    /// its tenant, permissions, cursor, order, limit and offset applied, as
    /// a deferred join: the page's `_id`s first, from the `(_tenant, _id)`
    /// index alone, then the rows of those ids, joined in that order
    /// (`STRAIGHT_JOIN`) and sorted again. A direct read looks every row it
    /// skips up by its primary key, or scans the primary key past every
    /// other tenant's rows, so a deep page costs the rows before it; here
    /// it costs index entries. The order is total, so the page holds the
    /// same rows in the same order. Not in PHP, which reads every page
    /// directly.
    ///
    /// The ids name the index in an optimizer hint, which MySQL needs to
    /// read them in order instead of sorting the tenant's ids from a
    /// smaller index; a hint is a comment to an engine without it, or a
    /// warning when a table lacks the index. The join's order keeps both
    /// engines from reading the tenant's rows to meet the ids, which they
    /// otherwise do for a page they estimate to hold its offset's rows. The
    /// profiler records the direct statement, PHP's.
    pub(crate) async fn read_deferred_page(
        &self,
        mut page: SqlBuilder,
        name: &str,
        alias: &str,
        order_attributes: &[String],
        order_types: &[OrderDirection],
        cursor_direction: CursorDirection,
    ) -> Result<Vec<Array>> {
        let (table, main) = (self.table(name), self.quote(alias));
        let (id, ids_alias, page_id) = (
            self.quote(storage::column(document::SEQUENCE)),
            self.quote(DEFERRED_PAGE_ALIAS),
            self.quote(DEFERRED_PAGE_ID),
        );
        let profiled = page.build().map_err(crate::query::query_error)?;
        let hint = format!("INDEX({main} {})", self.quote(storage::INDEX_TENANT_ID));
        match &mut page {
            SqlBuilder::MySql(b) => b.hint(&hint).map(|_| ()),
            SqlBuilder::MariaDb(b) => b.hint(&hint).map(|_| ()),
            _ => Ok(()),
        }
        .map_err(crate::query::query_error)?;
        page.select_raw(&format!("{main}.{id} AS {page_id}"), Vec::new());
        let ids = page.build().map_err(crate::query::query_error)?;

        let mut rows = self.simple_builder(name, alias)?;
        self.apply_find_page(
            &mut rows,
            order_attributes,
            order_types,
            None,
            None,
            cursor_direction,
            false,
            &[],
            &BoundedSorts::default(),
        )?;
        let mut statement = rows.build().map_err(crate::query::query_error)?;
        let from = format!("SELECT * FROM {table} AS {main} ");
        let Some(rest) = statement.query.strip_prefix(&from) else {
            return Err(Error::database("Unexpected deferred page statement"));
        };
        statement.query = format!(
            "SELECT {main}.* FROM ({}) AS {ids_alias} STRAIGHT_JOIN {table} AS {main} ON {main}.{id} = \
             {ids_alias}.{page_id} {rest}",
            ids.query
        );
        statement.bindings = ids.bindings.into_iter().chain(statement.bindings).collect();
        self.run_select_as(&statement, &profiled, Event::DocumentFind, name).await
    }

    /// Whether MariaDB and MySQL read a page without the primary key's order
    /// ([`Sql::ignore_primary_order`]): a bounded page of a shared table of
    /// [`PRIMARY_ORDER_IGNORED`] whose order leads with `$sequence` and that
    /// has no full-text search among `queries`.
    ///
    /// That is the read the hint was written for (#16721), the `GET
    /// /v1/users` list: every tenant's users in one table, read a page at a
    /// time by `$sequence`, where a small `LIMIT` led the engines to walk
    /// the primary key through every other tenant's rows first. Every other
    /// read runs PHP's statement: on a table that is mostly one tenant's,
    /// the hint turns a filter no index covers from a primary-key scan into
    /// a `(_tenant, _id)` walk with a lookup per row, about three times
    /// slower, and a read without a bound gains nothing from it. A search
    /// (`MATCH ... AGAINST`) is read from the full-text index and sorted,
    /// with or without the hint, so it runs PHP's statement too.
    pub(crate) fn ignores_primary_order(
        &self,
        collection: &str,
        queries: &[Query],
        order_attributes: &[String],
        limit: Option<i64>,
    ) -> bool {
        self.engine.is_mariadb_family()
            && self.shared_tables()
            && collection == PRIMARY_ORDER_IGNORED
            && limit.is_some_and(|limit| limit < UNBOUNDED_LIMIT)
            && order_attributes.first().is_some_and(|a| a == document::SEQUENCE)
            && !queries.iter().any(|query| searches_fulltext(query))
    }

    /// Keeps the page of `statement`, a read of `name` as `alias` that
    /// [`Sql::ignores_primary_order`] accepts, from being read in the
    /// primary key's order (`IGNORE INDEX FOR ORDER BY (PRIMARY)`). With a
    /// small limit MariaDB and MySQL pick that order over the
    /// `(_tenant, _id)` index, estimating the tenant's rows spread evenly
    /// through the table, and scan every other tenant's rows before the
    /// tenant's: a tenant whose rows came last, as a migration's do, waits
    /// seconds for its first page. Without it they read the tenant's rows
    /// from an index that starts with `_tenant` and ends with `_id`. The
    /// hint orders nothing, so the rows are the same. Not in PHP: callers
    /// hand the profiler the statement without it.
    pub(crate) fn ignore_primary_order(&self, statement: &mut Statement, name: &str, alias: &str) {
        let from = format!("FROM {} AS {}", self.table(name), self.quote(alias));
        statement.query = statement.query.replacen(&from, &format!("{from} IGNORE INDEX FOR ORDER BY (PRIMARY)"), 1);
    }

    /// The index a locking read of `queries` must use on MariaDB and MySQL
    /// (`lockingIndex()`). InnoDB locks every row it examines, and for many
    /// ids the optimizer prefers an index on the tenant or a scan of the
    /// table: the read then locks rows no id asked for, in shared tables
    /// also those of other tenants.
    pub(crate) fn locking_index(&self, queries: &[Query]) -> Option<&'static str> {
        if !matches!(self.engine, Engine::MariaDb | Engine::MySql) {
            return None;
        }
        let equals = |keys: [&str; 2]| {
            queries.iter().any(|query| query.method() == Method::Equal && keys.contains(&query.attribute()))
        };
        if equals([document::SEQUENCE, storage::SEQUENCE]) {
            Some("PRIMARY")
        } else if equals([document::ID, storage::UID]) {
            Some(storage::UID)
        } else {
            None
        }
    }

    /// Reads `statement`, a read of `name` as `alias`, through `index`
    /// (`FORCE INDEX`).
    pub(crate) fn force_index(&self, statement: &mut Statement, name: &str, alias: &str, index: &str) {
        let from = format!("FROM {} AS {}", self.table(name), self.quote(alias));
        statement.query = statement.query.replacen(&from, &format!("{from} FORCE INDEX ({})", self.quote(index)), 1);
    }

    /// `boundedPage()`: the main rows a left-joined read ordered by a
    /// unique main prefix can take its page from, or `None` when its rows
    /// are not bounded so.
    #[expect(
        clippy::too_many_arguments,
        reason = "independent inputs; bundling them into a struct is an API change, outside the lint policy"
    )]
    pub(crate) fn bounded_page(
        &self,
        collection: &Collection,
        queries: &[Query],
        adapter_filter_queries: &[Query],
        joins: &[JoinAlias],
        order_attributes: &[String],
        order_types: &[OrderDirection],
        limit: Option<i64>,
        offset: Option<i64>,
        cursor: &Array,
    ) -> Result<Option<BoundedPage>> {
        let Some(limit) = limit else {
            return Ok(None);
        };
        let reach = offset.unwrap_or(0) + i64::from(!cursor.is_empty());
        if limit > i64::MAX - reach {
            return Ok(None);
        }

        let join_aliases = super::aliases_of(joins);
        let Some((main_attributes, main_types)) = main_order_prefix(order_attributes, order_types, &join_aliases)
        else {
            return Ok(None);
        };

        let mut conditions = Vec::new();
        let mut searches = Vec::new();
        for (i, query) in queries.iter().enumerate() {
            let method = query.method();
            if method == Method::Select {
                continue;
            }
            if method.is_join() {
                if method != Method::LeftJoin {
                    return Ok(None);
                }
                continue;
            }
            if is_main_search(query, &join_aliases) {
                searches.push(i);
            } else if !is_main_row_condition(query, &join_aliases) {
                return Ok(None);
            }
            conditions.push(query.clone());
        }

        let mut adapter_conditions = Vec::new();
        let mut adapter_searches = Vec::new();
        for (i, query) in adapter_filter_queries.iter().enumerate() {
            if !is_main_search(query, &join_aliases) {
                return Ok(None);
            }
            adapter_conditions.push(query.clone());
            adapter_searches.push(i);
        }

        self.remap_dotted_query_attributes(&mut conditions, joins, collection)?;

        Ok(Some(BoundedPage {
            order_attributes: main_attributes,
            order_types: main_types,
            rows: limit + reach,
            conditions,
            adapter_conditions,
            searches,
            adapter_searches,
        }))
    }

    /// `joinFromBoundedPage()`: the read joins from a derived table of the
    /// main rows its page can come from.
    #[expect(
        clippy::too_many_arguments,
        reason = "independent inputs; bundling them into a struct is an API change, outside the lint policy"
    )]
    pub(crate) async fn join_from_bounded_page(
        &self,
        builder: &mut SqlBuilder,
        collection: &Collection,
        bound: &BoundedPage,
        cursor: &Array,
        cursor_direction: CursorDirection,
        join_aliases: &[String],
        name: &str,
        alias: &str,
        roles: &[String],
        for_permission: PermissionType,
        authorize: bool,
    ) -> Result<()> {
        let mut page = self.simple_builder(name, alias)?;
        page.select(vec![format!("{alias}.*")]);
        page.filter(super::inners(&bound.conditions));
        self.apply_filters(&mut page, &bound.adapter_conditions, name, alias).await?;

        if authorize
            && !matches!(collection.get(COLLECTION_GRANTED), Some(Value::Bool(true)))
            && super::filters_per_document(collection)
        {
            let hook = self.permission_hook(
                name,
                roles.to_vec(),
                for_permission.as_str(),
                &format!("{alias}.{}", storage::UID),
            )?;
            super::add_hook(&mut page, hook.into())?;
        }

        let bounded = self.bounded_sorts(collection, &bound.order_attributes, &[], alias)?;

        if !cursor.is_empty() {
            let mut conditions = self.cursor_conditions(
                &bound.order_attributes,
                &bound.order_types,
                cursor,
                cursor_direction,
                join_aliases,
                true,
                &bounded,
            )?;
            let equalities = bound
                .order_attributes
                .iter()
                .map(|attribute| self.cursor_equality(attribute, cursor, join_aliases, true, &bounded))
                .collect::<Result<_>>()?;
            conditions.push(all_of(equalities));
            page.filter(vec![any_of(conditions).into_inner()]);
        }

        self.apply_find_page(
            &mut page,
            &bound.order_attributes,
            &bound.order_types,
            Some(bound.rows),
            None,
            cursor_direction,
            false,
            &[],
            &bounded,
        )?;

        from_sub(builder, page, alias);
        Ok(())
    }
}

/// `$builder->afterBuild($callback)`.
fn builder_after_build(
    builder: &mut SqlBuilder,
    callback: impl Fn(Statement) -> utopia_query::Result<Statement> + Send + Sync + Clone + 'static,
) {
    crate::each_builder!(builder, b => { b.after_build(callback); });
}

/// `isMainSearch()`: a search on a main attribute.
fn is_main_search(query: &Query, join_aliases: &[String]) -> bool {
    matches!(query.method(), Method::Search | Method::NotSearch)
        && join_alias_of(query.attribute(), join_aliases).is_none()
}

/// `mainOrderPrefix()`: the leading main attributes of an order, when they
/// hold a unique one and joined attributes follow them.
fn main_order_prefix(
    order_attributes: &[String],
    order_types: &[OrderDirection],
    join_aliases: &[String],
) -> Option<(Vec<String>, Vec<OrderDirection>)> {
    let mut attributes = Vec::new();
    let mut types = Vec::new();
    let mut unique = false;
    let mut joined = false;
    for (position, attribute) in order_attributes.iter().enumerate() {
        let kind = order_type(order_types, position);
        if kind == OrderDirection::Random {
            return None;
        }
        if join_alias_of(attribute, join_aliases).is_some() {
            joined = true;
            break;
        }
        attributes.push(attribute.clone());
        types.push(kind);
        unique = unique || attribute == crate::document::SEQUENCE || attribute == crate::document::ID;
    }
    if !unique || !joined || attributes.is_empty() {
        return None;
    }
    Some((attributes, types))
}

/// `isMainRowCondition()`: whether a condition reads only main attributes.
fn is_main_row_condition(query: &utopia_query::Query, join_aliases: &[String]) -> bool {
    let method = query.method();
    if matches!(method, Method::Search | Method::NotSearch)
        || (!method.is_filter() && !method.is_spatial() && !method.is_json() && !ROW_CONDITION_GROUPS.contains(&method))
    {
        return false;
    }
    if join_alias_of(query.attribute(), join_aliases).is_some() {
        return false;
    }
    for value in query.values().values() {
        match value {
            utopia_query::Value::Ext(utopia_query::Object::Query(child)) => {
                if !is_main_row_condition(child, join_aliases) {
                    return false;
                }
            }
            utopia_query::Value::Str(s)
                if matches!(method, Method::Exists | Method::NotExists)
                    && join_alias_of(&String::from_utf8_lossy(s.as_bytes()), join_aliases).is_some() =>
            {
                return false;
            }
            _ => {}
        }
    }
    true
}

/// `joinAliasOf()`: the join alias an attribute is qualified by.
fn join_alias_of<'a>(attribute: &str, join_aliases: &'a [String]) -> Option<&'a str> {
    let (prefix, _) = attribute.split_once('.')?;
    join_aliases.iter().find(|a| *a == prefix).map(String::as_str)
}

#[cfg(all(test, feature = "sqlite"))]
mod tests {
    use utopia_query::{Method, Value as Q};

    use super::super::super::driver::{Config, Connection};
    use super::super::super::{Engine, Sql};
    use crate::query::Query;

    /// `getVectorOrderRaw()` maps the vector with `array_map()`, which keeps
    /// the keys: a map is bound as a JSON object (`Adapter/Postgres.php`
    /// line 1842), a list as a JSON array.
    #[utopia_async::test]
    async fn a_vector_order_keeps_the_vectors_keys() {
        let connection = Connection::connect(Config::memory()).await.unwrap();
        let sql = Sql::new(Engine::Postgres, connection);
        let binding = |vector: Q| {
            let values = std::iter::once(vector).collect();
            let mut query = Query::from(utopia_query::Query::new(Method::VectorCosine, "emb", values, ""));
            sql.vector_order_raw(&mut query, "t").unwrap().bindings
        };
        let map: utopia_query::Array = [(php_std::ArrayKey::from("a"), Q::Int(1))].into_iter().collect();
        assert_eq!(binding(Q::Array(map)), [Q::Str("{\"a\":1}".into())]);
        let list = utopia_query::Array::from_list(vec![Q::Int(1), Q::Str("x".into())]);
        assert_eq!(binding(Q::Array(list)), [Q::Str("[1,0]".into())]);
    }
}

/// Whether `query`, or a query nested in it, is a full-text search
/// (`search` or `notSearch`).
fn searches_fulltext(query: &utopia_query::Query) -> bool {
    matches!(query.method(), Method::Search | Method::NotSearch) || query.nested().any(searches_fulltext)
}
