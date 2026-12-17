//! ClickHouse Format receives PHP iterables. Keep the row order (including
//! duplicate generator keys) and let Zend invoke JSON and string callbacks.
use ext_php_rs::args::Arg;
use ext_php_rs::builders::FunctionBuilder;
use ext_php_rs::flags::DataType;
use ext_php_rs::types::{ZendHashTable, ZendIterator, Zval};
use ext_php_rs::zend::{ClassEntry, ExecuteData, ce};
use php_std::json::{self, Flags};
use utopia_query::builder::Format;

use crate::classes::{
    engine::{self, Key},
    leaf,
};
use crate::ffi::{convert_to_object, zend_iterator_dtor};
use crate::panic::guarded;

pub(super) fn serialize_method() -> FunctionBuilder<'static> {
    FunctionBuilder::new("serialize", guarded!(serialize))
        .arg(Arg::new("rows", DataType::Mixed))
        .arg(Arg::new("columns", DataType::Array).allow_null().default("null"))
        .required_args(1)
        .returns(DataType::String, false, false)
}

pub(super) fn declare_rows(class: &ClassEntry) {
    // The same Traversable|array type as ClickHouse::bulkInsert().
    if let Some(info) = engine::arg_info(class, "serialize") {
        engine::set_class_type(&mut info[1], "Traversable");
        info[1].type_.type_mask |= engine::MAY_BE_ARRAY | (1 << 21);
    }
}

fn serialize(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(rows) = leaf::value_arg(ex, "Utopia\\Query\\Builder\\ClickHouse\\Format::serialize") else { return };
    if !rows.is_iterable() {
        engine::type_error(ex, 1, "Traversable|array", rows);
        return;
    }
    let columns = engine::arg(ex, 1).filter(|v| !v.is_null());
    if let Some(arg) = &columns
        && !arg.is_array()
    {
        engine::type_error(ex, 2, "?array", arg);
        return;
    }
    let format = Format::from_name(super::enums::case_name(ex)).expect("registered format");
    let mut output = Vec::with_capacity(128);
    let mut first = true;
    let result = each(rows, |row| {
        if !first {
            output.push(b'\n');
        }
        first = false;
        let row = row.dereference();
        let columns = columns.as_ref().and_then(|v| v.array());
        match format {
            Format::JSONEachRow => json(row, columns, &mut output),
            Format::TabSeparated => tab(row, columns, &mut output),
        }
    });
    if result.is_some() && !engine::has_exception() {
        leaf::set_str(retval, &output);
    }
}

struct IteratorGuard<'a>(&'a mut ZendIterator);

impl Drop for IteratorGuard<'_> {
    fn drop(&mut self) {
        // SAFETY: get_iterator gave this loop one reference, consumed here,
        // including on rewind failure, a throwing callback or early return.
        unsafe { zend_iterator_dtor(self.0) };
    }
}

fn each(rows: &mut Zval, mut visit: impl FnMut(&Zval) -> Option<()>) -> Option<()> {
    if let Some(table) = rows.array() {
        for row in engine::values(table) {
            visit(row)?;
        }
        return Some(());
    }
    let guard = IteratorGuard(rows.traversable()?);
    let iter = &mut *guard.0;
    iter.index = 0;
    if !iter.rewind() {
        return None;
    }
    while iter.valid() {
        let row = iter.get_current_data()?.dereference().shallow_clone();
        visit(&row)?;
        iter.index += 1;
        if !iter.move_forward() {
            return None;
        }
    }
    Some(())
}

// Scalar rows can go straight to the output, without a temporary object or
// a second string per row. Zend handles nested data, precision, callbacks and
// invalid UTF-8. Never invoke a callback before deciding which path to take.
fn scalar_row(row: &ZendHashTable, out: &mut Vec<u8>) -> bool {
    let flags = Flags::UNESCAPED_SLASHES | Flags::UNESCAPED_UNICODE;
    out.push(b'{');
    for (index, (key, value)) in engine::keyed_values(row).enumerate() {
        let engine::KeyRef::Name(key) = key else { return false };
        if index != 0 {
            out.push(b',');
        }
        let name = key.as_bytes();
        if name.first() == Some(&0) || !json::push_string_with_flags(out, name, flags) {
            return false;
        }
        out.push(b':');
        let value = value.dereference();
        if let Some(text) = value.zend_str() {
            if !json::push_string_with_flags(out, text.as_bytes(), flags) {
                return false;
            }
        } else if let Some(n) = value.long() {
            json::push_int(out, n);
        } else if let Some(b) = value.bool() {
            out.extend_from_slice(if b { b"true" } else { b"false" });
        } else if value.is_null() {
            out.extend_from_slice(b"null");
        } else {
            return false;
        }
    }
    out.push(b'}');
    true
}

fn json(row: &Zval, columns: Option<&ZendHashTable>, out: &mut Vec<u8>) -> Option<()> {
    let mut object = if let Some(columns) = columns {
        let mut table = ZendHashTable::new();
        for column in engine::values(columns) {
            let key = Key::of(&engine::to_string(column)?);
            let value = engine::array_get(row, &key).map(Zval::shallow_clone).unwrap_or_default();
            engine::update(&mut table, &key, value);
        }
        let mut ordered = Zval::new();
        ordered.set_hashtable(table);
        ordered
    } else {
        row.shallow_clone()
    };
    if let Some(table) = object.array() {
        let start = out.len();
        if scalar_row(table, out) {
            return Some(());
        }
        out.truncate(start);
    }
    // SAFETY: convert the owned copy, never the iterator's value.
    unsafe { convert_to_object(&mut object) };
    let mut flags = Zval::new();
    // JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE.
    flags.set_long(4194304 | 64 | 256);
    let encoded = engine::call("json_encode", &[&object, &flags])?;
    out.extend_from_slice(encoded.zend_str()?.as_bytes());
    Some(())
}

fn tab(row: &Zval, columns: Option<&ZendHashTable>, out: &mut Vec<u8>) -> Option<()> {
    let mut first = true;
    let mut field = |value: &Zval| {
        if !first {
            out.push(b'\t');
        }
        first = false;
        append(value.dereference(), out)
    };
    if let Some(columns) = columns {
        for column in engine::values(columns) {
            let key = Key::of(&engine::to_string(column)?);
            field(engine::array_get(row, &key).unwrap_or(&Zval::new()))?;
        }
    } else {
        let values = engine::foreach_items(row)?;
        for value in engine::values(values.array()?) {
            field(value)?;
        }
    }
    Some(())
}

fn append(value: &Zval, out: &mut Vec<u8>) -> Option<()> {
    if value.is_null() {
        out.extend_from_slice(b"\\N");
    } else if let Some(b) = value.bool() {
        out.push(if b { b'1' } else { b'0' });
    } else if let Some(text) = value.zend_str() {
        Format::append_tab_separated(out, text.as_bytes());
    } else if value.is_long() || value.is_double() {
        engine::append_string(value, out)?;
    } else if value.object().is_some_and(|o| o.instance_of(ce::stringable())) {
        Format::append_tab_separated(out, &engine::to_string(value)?);
    } else {
        let kind = engine::call("get_debug_type", &[value])?;
        super::exception(&utopia_query::Error::Validation(format!(
            "TabSeparated values must be scalar, null, or stringable. Received: {}",
            kind.str()?
        )))
        .throw();
        return None;
    }
    Some(())
}
