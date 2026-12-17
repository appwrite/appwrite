//! The PHP engine's C functions and globals the extension calls that ext-php-rs does not bind, each
//! declared once. A declaration whose signature takes a binding's own struct (one that mirrors a C
//! struct ext-php-rs does not bind) stays next to that struct.

use std::ffi::{c_char, c_int, c_void};

use ext_php_rs::ffi::{
    HashTable, zend_class_constant, zend_class_entry, zend_function, zend_long, zend_object, zend_property_info,
    zend_string, zend_type, zval,
};
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ModuleEntry;

unsafe extern "C" {
    pub fn zend_declare_typed_property(
        ce: *mut zend_class_entry,
        name: *mut zend_string,
        property: *mut zval,
        access_type: i32,
        doc_comment: *mut zend_string,
        ty: zend_type,
    ) -> *mut zend_property_info;
    pub fn zend_declare_typed_class_constant(
        ce: *mut zend_class_entry,
        name: *mut zend_string,
        value: *mut zval,
        flags: i32,
        doc_comment: *mut zend_string,
        ty: zend_type,
    ) -> *mut zend_class_constant;
    pub fn zend_update_property(
        scope: *const zend_class_entry,
        object: *mut zend_object,
        name: *const c_char,
        name_length: usize,
        value: *mut zval,
    );
    pub fn zend_std_get_static_property(ce: *mut zend_class_entry, name: *mut zend_string, kind: i32) -> *mut zval;
    pub fn zend_lookup_class_ex(name: *mut zend_string, key: *mut zend_string, flags: u32) -> *mut zend_class_entry;
    pub fn zend_undefined_method(ce: *const zend_class_entry, method: *const zend_string);
    pub fn zend_type_to_string(type_: zend_type) -> *mut zend_string;
    pub fn convert_to_object(value: *mut zval);
    pub fn zend_iterator_dtor(iterator: *mut ext_php_rs::types::ZendIterator);
    pub fn object_init_ex(arg: *mut zval, ce: *mut zend_class_entry) -> i32;

    pub fn zend_parse_arg_bool_slow(arg: *const zval, dest: *mut bool, arg_num: u32) -> bool;
    pub fn zend_parse_arg_double_slow(arg: *const zval, dest: *mut f64, arg_num: u32) -> bool;
    pub fn zend_parse_arg_long_slow(arg: *const zval, dest: *mut i64, arg_num: u32) -> bool;
    pub fn zend_parse_arg_number_slow(arg: *mut zval, dest: *mut *mut zval, arg_num: u32) -> bool;
    pub fn zend_parse_arg_str_slow(arg: *mut zval, dest: *mut *mut zend_string, arg_num: u32) -> bool;
    pub fn zend_zval_value_name(arg: *const zval) -> *const c_char;
    pub fn zend_argument_type_error(arg_num: u32, format: *const c_char, ...);
    pub fn zend_verify_scalar_type_hint(type_mask: u32, arg: *mut zval, strict: bool, is_internal_arg: bool) -> bool;
    pub fn zend_verify_return_error(function: *const zend_function, value: *const zval);
    pub fn php_log_err_with_severity(log_message: *const c_char, syslog_type: c_int);
    pub fn zend_error(ty: i32, format: *const c_char, ...);
    pub fn zend_throw_exception_object(exception: *mut zval);

    pub fn zend_compare(op1: *mut zval, op2: *mut zval) -> i32;
    pub fn zval_get_string_func(op: *mut zval) -> *mut zend_string;
    pub fn zval_get_long_func(op: *const zval, is_strict: bool) -> i64;
    pub fn add_function(result: *mut zval, op1: *mut zval, op2: *mut zval) -> i32;
    pub fn div_function(result: *mut zval, op1: *mut zval, op2: *mut zval) -> i32;
    pub fn mod_function(result: *mut zval, op1: *mut zval, op2: *mut zval) -> i32;
    pub fn increment_function(op: *mut zval) -> i32;
    pub fn zend_fetch_dimension_const(result: *mut zval, container: *mut zval, dim: *mut zval, ty: i32);
    pub fn zend_assign_to_typed_ref(variable: *mut zval, value: *mut zval, value_type: u8, strict: bool) -> *mut zval;
    /// Zend/zend_operators.h: what `is_numeric()` asks of a string.
    pub fn _is_numeric_string_ex(
        str: *const c_char,
        length: usize,
        lval: *mut zend_long,
        dval: *mut f64,
        allow_errors: bool,
        oflow_info: *mut c_int,
        trailing_data: *mut bool,
    ) -> u8;

    pub fn _zend_hash_init(ht: *mut HashTable, size: u32, destructor: *mut c_void, persistent: bool);
    pub fn zend_hash_real_init_packed(ht: *mut HashTable);
    pub fn zend_hash_str_add(ht: *mut HashTable, key: *const c_char, len: usize, value: *mut zval) -> *mut zval;
    pub fn zend_hash_str_update(ht: *mut HashTable, key: *const c_char, len: usize, value: *mut zval) -> *mut zval;
    pub fn zend_hash_lookup(ht: *mut HashTable, key: *mut zend_string) -> *mut zval;
    pub fn zend_hash_index_lookup(ht: *mut HashTable, h: u64) -> *mut zval;
    pub fn _zend_handle_numeric_str_ex(key: *const c_char, length: usize, idx: *mut u64) -> bool;
    pub fn zend_array_dup(source: *mut HashTable) -> *mut HashTable;

    pub fn zend_release_fcall_info_cache(fcc: *mut c_void);

    // Release builds of PHP (`ZEND_DEBUG` off), as Appwrite's and every published image are:
    // the allocator's functions take no file and line.
    pub fn _emalloc(size: usize) -> *mut c_void;
    pub fn _erealloc(ptr: *mut c_void, size: usize) -> *mut c_void;
    pub fn _efree(ptr: *mut c_void);
    pub fn zend_memory_usage(real_usage: bool) -> usize;

    /// The engine's interned empty string, set at startup and never freed.
    pub static zend_empty_string: *mut zend_string;
    /// PHP's hook for after every module has started.
    pub static mut zend_post_startup_cb: Option<unsafe extern "C" fn() -> i32>;

    /// PHP's `cfg_get_entry()` (`main/php_ini.c`): the value of `name` in the configuration PHP
    /// parsed at startup, or null.
    pub fn cfg_get_entry(name: *const c_char, name_length: usize) -> *mut Zval;
    /// PHP's `display_ini_entries()` (`main/php_ini.c`): the module's ini entries, as
    /// `php --ri` shows them for a module with no info function.
    pub fn display_ini_entries(module: *mut ModuleEntry);
    /// PHP's `sapi_getenv()` (`main/SAPI.c`): the SAPI's own variable (FPM's pool `env[]`), as an
    /// `emalloc()`ed copy, or null; null at once when the SAPI has none, as the CLI.
    pub fn sapi_getenv(name: *const c_char, name_len: usize) -> *mut c_char;

    pub fn php_crypt(
        password: *const c_char,
        pass_len: c_int,
        salt: *const c_char,
        salt_len: c_int,
        quiet: bool,
    ) -> *mut zend_string;
    pub fn php_json_decode_ex(
        return_value: *mut zval,
        str: *const c_char,
        str_len: usize,
        options: zend_long,
        depth: zend_long,
    ) -> c_int;
    pub fn php_mt_rand_range(min: i64, max: i64) -> i64;
    pub fn php_random_default_algo() -> *const c_void;
    pub fn php_random_default_status() -> *mut c_void;
    pub fn php_date_get_date_ce() -> *mut zend_class_entry;
    pub fn php_date_get_timezone_ce() -> *mut zend_class_entry;
    pub fn php_date_get_interval_ce() -> *mut zend_class_entry;
    pub fn get_timezone_info() -> *mut *const c_char;
}
