//! `Utopia\Http\Router` of `packages/http` over [`utopia_http::Router`], registered by default
//! (`http-router`; `Router.php` stays as the rollback: see the README).
//!
//! Built by hand ([`crate::classes`]): the class `Router.php` declares, with its public static
//! methods (names, parameters, defaults, return types), its two constants and its four protected
//! static properties. The crate indexes and matches the paths; the routes stay PHP's own
//! `Utopia\Http\Route` objects, in the static `$routes` array PHP keeps for the class, so
//! `getRoutes()` returns the very array `Router.php` would, and PHP frees it with the request as
//! it frees `Router.php`'s. The crate keeps only templates and segment positions, per process:
//! Swoole's workers fork after the routes are registered and each goes on with its own copy, as
//! with the PHP class's static arrays.
//!
//! `match()` asks the crate which stored template a path lands on ([`Router::locate`]), then
//! does what `Router.php` does with it: reads the `Route` from `$routes`, asks it for its params
//! with `$route->resolveParams($path, $template)` and returns `new RouteMatch($route, $params)`.
//! `addRoute()` and `addRouteAlias()` call `getPath()`, `getMethods()` and `setPathParam()` on the
//! route as `Router.php` does.
//!
//! The crate takes `&str`; PHP strings are bytes. Every path and method goes to the crate decoded
//! as Latin-1, one char per byte (an ASCII string as it is), and every template and message comes
//! back encoded the same way, so the crate compares the bytes PHP compares and a message holds the
//! bytes PHP's would, whatever the encoding.
//!
//! The protected `combinations()` generator is not registered: nothing calls it but `match()`.
//! The static properties are written as `Router.php` writes them, but only `$routes` and
//! `$wildcard` are read back: a subclass that writes the others itself is not supported.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::args::ArgInfoTables;
use ext_php_rs::ffi::{zend_class_entry, zend_hash_str_find, zend_property_info, zend_string, zend_type, zval};
use ext_php_rs::flags::{MethodFlags, PropertyFlags};
use ext_php_rs::types::{ZendHashTable, ZendObject, ZendStr, Zval};
use ext_php_rs::zend::{ClassEntry, ExecuteData, ce};
use utopia_http::{Located, Router};

use crate::balancer::guard_engine;
use crate::classes::engine::{
    self, Callee, Key, MAY_BE_ARRAY, MAY_BE_BOOL, MAY_BE_NULL, MAY_BE_STRING, MethodCache, bool_arg,
    call_method_cached, has_exception, too_few,
};
use crate::classes::leaf::{self, CLASS, Method, stored};
use crate::libraries::Library;

/// `http-router`: `Utopia\Http\Router`.
pub const LIBRARY: Library = Library { name: "http-router", startup: register, request_shutdown, ..Library::NONE };

const NAME: &str = "Utopia\\Http\\Router";
const ROUTE: &str = "Utopia\\Http\\Route";
const ROUTE_MATCH: &str = "Utopia\\Http\\RouteMatch";

/// `Router::PLACEHOLDER_TOKEN` and `WILDCARD_TOKEN`.
const PLACEHOLDER_TOKEN: &str = ":::";
const WILDCARD_TOKEN: &str = "*";

/// `MAY_BE_VOID`: a `void` return.
const MAY_BE_VOID: u32 = 1 << 14;

const PUBLIC_STATIC: MethodFlags = MethodFlags::Public.union(MethodFlags::Static);

/// `Router.php`'s public methods, in its order.
const METHODS: &[Method] = &[
    Method { name: "getRoutes", handler: get_routes, flags: PUBLIC_STATIC, params: &[], returns: MAY_BE_ARRAY },
    Method {
        name: "getAllowOverride",
        handler: get_allow_override,
        flags: PUBLIC_STATIC,
        params: &[],
        returns: MAY_BE_BOOL,
    },
    Method {
        name: "setAllowOverride",
        handler: set_allow_override,
        flags: PUBLIC_STATIC,
        params: &[("value", MAY_BE_BOOL, None)],
        returns: MAY_BE_VOID,
    },
    Method {
        name: "addRoute",
        handler: add_route,
        flags: PUBLIC_STATIC,
        params: &[("route", CLASS, None)],
        returns: MAY_BE_VOID,
    },
    Method {
        name: "addRouteAlias",
        handler: add_route_alias,
        flags: PUBLIC_STATIC,
        params: &[("path", MAY_BE_STRING, None), ("route", CLASS, None)],
        returns: MAY_BE_VOID,
    },
    Method {
        name: "setWildcard",
        handler: set_wildcard,
        flags: PUBLIC_STATIC,
        params: &[("route", CLASS, None)],
        returns: MAY_BE_VOID,
    },
    Method {
        name: "match",
        handler: r#match,
        flags: PUBLIC_STATIC,
        params: &[("method", MAY_BE_STRING, None), ("path", MAY_BE_STRING, None)],
        returns: CLASS,
    },
    Method {
        name: "preparePath",
        handler: prepare_path,
        flags: PUBLIC_STATIC,
        params: &[("path", MAY_BE_STRING, None)],
        returns: MAY_BE_ARRAY,
    },
    Method { name: "reset", handler: reset, flags: PUBLIC_STATIC, params: &[], returns: MAY_BE_VOID },
];

static ROUTER: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());

/// `Router::$routes`' default, `[GET => [], POST => [], PUT => [], PATCH => [], DELETE => []]`:
/// persistent and immutable, made in MINIT, and what `reset()` puts back.
static DEFAULT_ROUTES: AtomicPtr<ext_php_rs::ffi::HashTable> = AtomicPtr::new(std::ptr::null_mut());

/// The static properties' names, interned in MINIT.
static NAMES: [AtomicPtr<zend_string>; 4] = [const { AtomicPtr::new(std::ptr::null_mut()) }; 4];
const ALLOW_OVERRIDE: usize = 0;
const WILDCARD: usize = 1;
const ROUTES: usize = 2;
const PARAMS: usize = 3;
const PROPERTY_NAMES: [&str; 4] = ["allowOverride", "wildcard", "routes", "params"];

static GET_PATH: Callee = Callee::new("getPath");
static GET_METHODS: Callee = Callee::new("getMethods");
static SET_PATH_PARAM: Callee = Callee::new("setPathParam");
static RESOLVE_PARAMS: Callee = Callee::new("resolveParams");
static RESOLVE_PARAMS_CACHE: MethodCache = MethodCache::new();
static GET_PATH_CACHE: MethodCache = MethodCache::new();
static GET_METHODS_CACHE: MethodCache = MethodCache::new();
static SET_PATH_PARAM_CACHE: MethodCache = MethodCache::new();

/// The process's routing table: what `Router.php` keeps in `$routes` and `$params`, as the
/// crate indexes it. The `Route` objects stay in `$routes`.
struct State {
    router: Router<()>,
    /// The crate's id of each `Route` object registered (by object handle), which
    /// `addRouteAlias()` registers more paths for.
    ids: HashMap<u32, usize>,
    /// The crate's id standing for `$wildcard`, made once.
    wildcard: Option<usize>,
}

impl State {
    fn new() -> Self {
        Self { router: Router::new(), ids: HashMap::new(), wildcard: None }
    }
}

impl State {
    /// The positions, when there are more than `before` (they only grow until `reset()`).
    fn recorded(&self, before: usize) -> Option<Vec<usize>> {
        (self.router.positions().len() != before).then(|| self.router.positions().to_vec())
    }
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::new());
    /// `RouteMatch`'s class entry once found this request.
    static ROUTE_MATCH_CLASS: Cell<*const ClassEntry> = const { Cell::new(std::ptr::null()) };
    /// Where PHP keeps each static property this request, once found.
    static SLOTS: [Cell<*mut Zval>; 4] = const { [const { Cell::new(std::ptr::null_mut()) }; 4] };
}

fn state<R>(work: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|state| work(&mut state.borrow_mut()))
}

// Registration ----------------------------------------------------------------------------

unsafe extern "C" {
    fn zend_declare_typed_property(
        ce: *mut zend_class_entry,
        name: *mut zend_string,
        property: *mut zval,
        access_type: i32,
        doc_comment: *mut zend_string,
        ty: zend_type,
    ) -> *mut zend_property_info;
    fn zend_std_get_static_property(ce: *mut zend_class_entry, name: *mut zend_string, kind: i32) -> *mut zval;
    fn object_init_ex(arg: *mut zval, ce: *mut zend_class_entry) -> i32;
}

/// `BP_VAR_W`.
const BP_VAR_W: i32 = 1;

fn interned_name(name: &str) -> *mut zend_string {
    // SAFETY: called in MINIT; the engine keeps interned persistent strings for the process.
    unsafe {
        let init = ext_php_rs::ffi::zend_string_init_interned.expect("zend_string_init_interned");
        init(name.as_ptr().cast(), name.len(), true)
    }
}

/// Declares the protected static property `name` of `class`, of type `ty`, with `default` (a
/// value that is not reference counted).
fn declare_static(class: &mut ClassEntry, name: &str, ty: zend_type, mut default: Zval) {
    let flags: i32 =
        (PropertyFlags::Protected | PropertyFlags::Static).bits().try_into().expect("property flags fit an int");
    // SAFETY: MINIT, while the class registers: an interned name, a value that is not reference
    // counted, and an interned type name if any.
    unsafe {
        zend_declare_typed_property(class, interned_name(name), &raw mut default, flags, std::ptr::null_mut(), ty);
    }
    std::mem::forget(default);
}

/// Types `class`'s method `name`: its return (`None`: as built) and its class-typed parameters,
/// each nullable or not.
fn class_types(class: &ClassEntry, name: &str, returns: Option<(&str, bool)>, params: &[(usize, &str, bool)]) {
    let Some(info) = engine::arg_info(class, name) else { return };
    let set = |info: &mut ext_php_rs::args::ArgInfo, class_name: &str, nullable: bool| {
        engine::set_class_type(info, class_name);
        if nullable {
            info.type_.type_mask |= MAY_BE_NULL;
        }
    };
    if let Some((class_name, nullable)) = returns {
        set(&mut info[0], class_name, nullable);
    }
    for (index, class_name, nullable) in params {
        set(&mut info[index + 1], class_name, *nullable);
    }
}

fn register_class(class: &'static mut ClassEntry, tables: ArgInfoTables) {
    engine::declare_constant(class, "PLACEHOLDER_TOKEN", engine::interned(PLACEHOLDER_TOKEN.as_bytes()), MAY_BE_STRING);
    engine::declare_constant(class, "WILDCARD_TOKEN", engine::interned(WILDCARD_TOKEN.as_bytes()), MAY_BE_STRING);

    let mut no = Zval::new();
    no.set_bool(false);
    declare_static(class, "allowOverride", zend_type { ptr: std::ptr::null_mut(), type_mask: MAY_BE_BOOL }, no);
    let route_type =
        zend_type { ptr: interned_name(ROUTE).cast(), type_mask: ext_php_rs::ffi::_ZEND_TYPE_NAME_BIT | MAY_BE_NULL };
    declare_static(class, "wildcard", route_type, Zval::null());
    let routes = engine::string_list_map(&[("GET", &[]), ("POST", &[]), ("PUT", &[]), ("PATCH", &[]), ("DELETE", &[])]);
    // SAFETY: a persistent immutable array made for the process.
    DEFAULT_ROUTES.store(unsafe { routes.value.arr }, Ordering::Release);
    let array = zend_type { ptr: std::ptr::null_mut(), type_mask: MAY_BE_ARRAY };
    declare_static(class, "routes", array, routes);
    declare_static(class, "params", array, engine::empty_array());

    leaf::patch(class, METHODS, tables, &[]);
    class_types(class, "addRoute", None, &[(0, ROUTE, false)]);
    class_types(class, "addRouteAlias", None, &[(1, ROUTE, false)]);
    class_types(class, "setWildcard", None, &[(0, ROUTE, true)]);
    class_types(class, "match", Some((ROUTE_MATCH, true)), &[]);
    ROUTER.store(class, Ordering::Release);
}

/// Registers `Utopia\Http\Router`. Called from the module's startup (MINIT).
pub fn register() -> ext_php_rs::error::Result<()> {
    for (slot, name) in NAMES.iter().zip(PROPERTY_NAMES) {
        slot.store(interned_name(name), Ordering::Release);
    }
    for callee in [&GET_PATH, &GET_METHODS, &SET_PATH_PARAM, &RESOLVE_PARAMS] {
        callee.intern();
    }
    leaf::class(NAME, METHODS).registration(register_class).register()
}

/// Forgets the routing table at the end of a request, when PHP frees the class's static
/// properties (and the classes and slots found this request).
pub fn request_shutdown() {
    if ROUTER.load(Ordering::Acquire).is_null() {
        return;
    }
    STATE.with(|state| {
        if let Ok(mut state) = state.try_borrow_mut() {
            *state = State::new();
        }
    });
    ROUTE_MATCH_CLASS.with(|class| class.set(std::ptr::null()));
    SLOTS.with(|slots| slots.iter().for_each(|slot| slot.set(std::ptr::null_mut())));
    for cache in [&RESOLVE_PARAMS_CACHE, &GET_PATH_CACHE, &GET_METHODS_CACHE, &SET_PATH_PARAM_CACHE] {
        cache.reset();
    }
}

// Static properties -----------------------------------------------------------------------

/// Where PHP keeps the static property `which` this request (its reference resolved).
fn slot(which: usize) -> Option<&'static mut Zval> {
    let mut slot = SLOTS.with(|slots| slots[which].get());
    if slot.is_null() {
        let class = stored(&ROUTER);
        let name = NAMES[which].load(Ordering::Acquire);
        // SAFETY: the class's own declared static property, read in its own scope (set as the
        // engine's fake scope for the lookup); the slot lives in the static members table PHP
        // keeps for the request.
        slot = unsafe {
            let globals = engine::executor_globals();
            let previous = (*globals).fake_scope;
            (*globals).fake_scope = std::ptr::from_ref(class).cast();
            let found = zend_std_get_static_property(std::ptr::from_ref(class).cast_mut(), name, BP_VAR_W);
            (*globals).fake_scope = previous;
            found.cast::<Zval>()
        };
        if slot.is_null() {
            return None;
        }
        SLOTS.with(|slots| slots[which].set(slot));
    }
    // SAFETY: the slot found this request, alive until its shutdown forgets it.
    Some(unsafe { &mut *slot }.dereference_mut())
}

/// `self::$which = $value`.
fn assign(which: usize, value: Zval) {
    if let Some(slot) = slot(which) {
        drop(std::mem::replace(slot, value));
    }
}

/// `self::$params = <the crate's positions>`, when they changed.
fn sync_params(positions: Option<&[usize]>) {
    let Some(positions) = positions else { return };
    let mut list = ZendHashTable::with_capacity(u32::try_from(positions.len()).unwrap_or(u32::MAX));
    for &position in positions {
        let _ = list.push(i64::try_from(position).unwrap_or(i64::MAX));
    }
    let mut value = Zval::new();
    value.set_hashtable(list);
    assign(PARAMS, value);
}

/// `self::$routes`' default.
fn default_routes() -> Zval {
    let mut zval = Zval::new();
    // SAFETY: the persistent immutable array made in MINIT: a zval of it is not reference counted.
    zval.value.arr = DEFAULT_ROUTES.load(Ordering::Acquire);
    zval.u1.type_info = 7;
    zval
}

// Strings ---------------------------------------------------------------------------------

/// `bytes` as the crate takes them: one char per byte (Latin-1), so the crate compares and
/// splits what PHP compares and splits. ASCII, the usual case, is borrowed as it is.
fn text(bytes: &[u8]) -> Cow<'_, str> {
    if bytes.is_ascii() {
        // SAFETY: ASCII is UTF-8.
        Cow::Borrowed(unsafe { std::str::from_utf8_unchecked(bytes) })
    } else {
        Cow::Owned(bytes.iter().map(|&b| char::from(b)).collect())
    }
}

/// The bytes a string from the crate stands for: [`text`] undone. Every char the crate returns
/// is one [`text`] made or ASCII of its own.
fn bytes(text: &str) -> Cow<'_, [u8]> {
    if text.is_ascii() {
        Cow::Borrowed(text.as_bytes())
    } else {
        Cow::Owned(text.chars().map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?')).collect())
    }
}

/// Throws `\Exception` with the crate's message, its bytes as PHP's would be.
fn throw(error: &utopia_http::Error) {
    crate::emails::throwable(ce::exception(), &bytes(&error.to_string())).throw();
}

/// A canonical decimal integer key (`"7"`, `"-3"`), as PHP stores `$array["7"]` under `7`.
fn index_key(bytes: &[u8]) -> Option<i64> {
    let digits = bytes.strip_prefix(b"-").unwrap_or(bytes);
    let canonical = !digits.is_empty()
        && digits.len() <= 19
        && digits.iter().all(u8::is_ascii_digit)
        && (digits[0] != b'0' || (digits.len() == 1 && digits.len() == bytes.len()));
    if !canonical {
        return None;
    }
    std::str::from_utf8(bytes).ok()?.parse().ok()
}

/// `$array[$key]`, the key as PHP reads a string key; `None` when missing.
fn element<'a>(array: &'a Zval, key: &[u8]) -> Option<&'a Zval> {
    let table = array.dereference().array()?;
    let table = std::ptr::from_ref(table).cast();
    // SAFETY: a live table; the engine returns a pointer into it.
    let found = unsafe {
        match index_key(key) {
            Some(index) => ext_php_rs::ffi::zend_hash_index_find(table, index as u64),
            None => zend_hash_str_find(table, key.as_ptr().cast(), key.len()),
        }
    };
    // SAFETY: an element of the live table.
    unsafe { found.cast::<Zval>().as_ref() }.map(Zval::dereference)
}

// Arguments -------------------------------------------------------------------------------

/// Argument `num` (from 1) of `function`, or the `ArgumentCountError` of a call with fewer than
/// `required`.
fn required(ex: &mut ExecuteData, function: &str, num: usize, required: usize) -> Option<&'static mut Zval> {
    let arg = engine::arg(ex, num - 1);
    if arg.is_none() {
        too_few(ex, &format!("{NAME}::{function}"), engine::args_count(ex), required, required);
    }
    arg
}

/// A `string` argument, coerced as a userland `string` parameter is, as a PHP string.
fn string_arg(ex: &ExecuteData, num: u32, arg: &mut Zval) -> Option<Zval> {
    engine::str_zval_arg(ex, num, arg)
}

/// Whether `object` is a `Utopia\Http\Route` (or a subclass).
fn is_route(object: &ZendObject) -> bool {
    let mut class = Some(object.get_class_entry());
    while let Some(entry) = class {
        if entry.name().is_some_and(|name| name.eq_ignore_ascii_case(ROUTE)) {
            return true;
        }
        // SAFETY: a linked class's parent is its resolved class entry, or null.
        class = unsafe { entry.__bindgen_anon_1.parent.cast::<ClassEntry>().as_ref() };
    }
    false
}

/// A `Route` argument (`?Route` when `nullable`): the route, `null`, or the `TypeError` PHP
/// throws for anything else.
fn route_arg(ex: &ExecuteData, num: u32, arg: &Zval, nullable: bool) -> Option<Zval> {
    let value = arg.dereference();
    if value.object().is_some_and(is_route) || (nullable && value.is_null()) {
        return Some(value.shallow_clone());
    }
    let expected = if nullable { format!("?{ROUTE}") } else { ROUTE.to_owned() };
    engine::type_error(ex, num, &expected, value);
    None
}

/// The route's methods as `Router.php` reads them: `[$methods[0] ?? '', ...array_slice($methods,
/// 1)]` when `primary`, every value otherwise; each as the string PHP compares and prints.
fn methods(list: &Zval, primary: bool) -> Option<Vec<Vec<u8>>> {
    let Some(table) = list.dereference().array() else {
        // `getMethods(): array`: the engine has already refused anything else.
        return Some(if primary { vec![Vec::new()] } else { Vec::new() });
    };
    let mut methods = Vec::with_capacity(table.len());
    if primary {
        methods.push(match element(list, b"0") {
            Some(first) if !first.is_null() => method(first)?,
            _ => Vec::new(),
        });
    }
    for (position, value) in engine::values(table).enumerate() {
        if !primary || position > 0 {
            methods.push(method(value)?);
        }
    }
    Some(methods)
}

/// A method as `array_key_exists()` and the exception's message read it: a string, or a scalar
/// as PHP converts it; `array_key_exists()`'s `TypeError` for an array or an object.
fn method(value: &Zval) -> Option<Vec<u8>> {
    let value = value.dereference();
    if let Some(s) = value.zend_str() {
        return Some(s.as_bytes().to_vec());
    }
    if value.is_array() || value.is_object() {
        let _ = ext_php_rs::exception::throw(
            ce::type_error(),
            "array_key_exists(): Argument #1 ($key) must be a valid array offset type",
        );
        return None;
    }
    if value.is_null() {
        return Some(Vec::new());
    }
    engine::to_string(value)
}

// Handlers --------------------------------------------------------------------------------

/// `getRoutes(): array`: `self::$routes`.
extern "C" fn get_routes(_: &mut ExecuteData, retval: &mut Zval) {
    guard_engine(|| {
        if let Some(routes) = slot(ROUTES) {
            *retval = routes.shallow_clone();
        }
    });
}

/// `getAllowOverride(): bool`.
extern "C" fn get_allow_override(_: &mut ExecuteData, retval: &mut Zval) {
    guard_engine(|| retval.set_bool(state(|state| state.router.allow_override())));
}

/// `setAllowOverride(bool $value): void`.
extern "C" fn set_allow_override(ex: &mut ExecuteData, _: &mut Zval) {
    guard_engine(|| {
        let Some(arg) = required(ex, "setAllowOverride", 1, 1) else { return };
        let Some(value) = bool_arg(ex, 1, arg) else { return };
        state(|state| state.router.set_allow_override(value));
        let mut zval = Zval::new();
        zval.set_bool(value);
        assign(ALLOW_OVERRIDE, zval);
    });
}

/// `addRoute(Route $route): void`.
extern "C" fn add_route(ex: &mut ExecuteData, _: &mut Zval) {
    guard_engine(|| {
        let Some(arg) = required(ex, "addRoute", 1, 1) else { return };
        let Some(route) = route_arg(ex, 1, arg, false) else { return };
        let Some(path) = call_method_cached(&route, &GET_PATH, &GET_PATH_CACHE, &[]) else { return };
        let Some(listed) = call_method_cached(&route, &GET_METHODS, &GET_METHODS_CACHE, &[]) else { return };
        let Some(methods) = methods(&listed, true) else { return };
        let path = engine::to_string(&path).unwrap_or_default();
        let path_text = text(&path);
        let method_texts: Vec<Cow<'_, str>> = methods.iter().map(|m| text(m)).collect();
        let method_refs: Vec<&str> = method_texts.iter().map(AsRef::as_ref).collect();
        // As Router.php: the checks (and the positions they record), the route's
        // setPathParam() calls, then the route stored.
        let (checked, positions) = state(|state| {
            let before = state.router.positions().len();
            let checked = state.router.check(&method_refs, &path_text);
            (checked, state.recorded(before))
        });
        sync_params(positions.as_deref());
        let checked = match checked {
            Ok(checked) => checked,
            Err(error) => return throw(&error),
        };
        let template = bytes(checked.template()).into_owned();
        if !set_path_params(&route, checked.params(), &template) {
            return;
        }
        let handle = route.object().map(|object| object.handle);
        // Stored over whatever those calls registered meanwhile, as Router.php stores it.
        state(|state| {
            let id = state.router.commit(checked, ());
            if let Some(handle) = handle {
                state.ids.insert(handle, id);
            }
        });
        store(&methods, &template, &route);
    });
}

/// `addRouteAlias(string $path, Route $route): void`.
extern "C" fn add_route_alias(ex: &mut ExecuteData, _: &mut Zval) {
    guard_engine(|| {
        let Some(arg) = required(ex, "addRouteAlias", 1, 2) else { return };
        let Some(path) = string_arg(ex, 1, arg) else { return };
        let Some(arg) = required(ex, "addRouteAlias", 2, 2) else { return };
        let Some(route) = route_arg(ex, 2, arg, false) else { return };
        let Some(listed) = call_method_cached(&route, &GET_METHODS, &GET_METHODS_CACHE, &[]) else { return };
        let Some(methods) = methods(&listed, false) else { return };
        let path = path.zend_str().map(|s| s.as_bytes().to_vec()).unwrap_or_default();
        let path_text = text(&path);
        let method_texts: Vec<Cow<'_, str>> = methods.iter().map(|m| text(m)).collect();
        let method_refs: Vec<&str> = method_texts.iter().map(AsRef::as_ref).collect();
        // As Router.php: the checks (and the positions they record), the route's
        // setPathParam() calls, then the alias stored.
        let (checked, positions) = state(|state| {
            let before = state.router.positions().len();
            let checked = state.router.check_alias(&method_refs, &path_text);
            (checked, state.recorded(before))
        });
        sync_params(positions.as_deref());
        let checked = match checked {
            Ok(checked) => checked,
            Err(error) => return throw(&error),
        };
        let template = bytes(checked.template()).into_owned();
        if !set_path_params(&route, checked.params(), &template) {
            return;
        }
        let handle = route.object().map(|object| object.handle);
        let registered = state(|state| {
            // A route aliased before (or without) being added gets an id of its own.
            let id = match handle.and_then(|handle| state.ids.get(&handle).copied()) {
                Some(id) => id,
                None => {
                    let id = state.router.push(());
                    if let Some(handle) = handle {
                        state.ids.insert(handle, id);
                    }
                    id
                }
            };
            state.router.commit_alias(id, checked)
        });
        if let Err(error) = registered {
            return throw(&error);
        }
        store(&methods, &template, &route);
    });
}

/// `self::$routes[$method][$template] = $route` for each method.
fn store(methods: &[Vec<u8>], template: &[u8], route: &Zval) {
    let Some(routes) = slot(ROUTES) else { return };
    let Some(table) = engine::separate(routes) else { return };
    let key = Key::of(template);
    for method in methods {
        let table_ptr = std::ptr::from_mut(table).cast();
        // SAFETY: the array the slot owns; the engine returns a pointer into it.
        let found = unsafe { zend_hash_str_find(table_ptr, method.as_ptr().cast(), method.len()) };
        // SAFETY: an element of the live table.
        let Some(list) = (unsafe { found.cast::<Zval>().as_mut() }) else { continue };
        if let Some(list) = engine::separate(list.dereference_mut()) {
            engine::update(list, &key, route.shallow_clone());
        }
    }
}

/// `$route->setPathParam($key, $index, $template)` for each param, as `Router.php` calls it.
/// The key is the one PHP's `$params` array holds: an integer for a canonical decimal name.
/// `false` once one has thrown.
fn set_path_params(route: &Zval, params: &indexmap::IndexMap<String, usize>, template: &[u8]) -> bool {
    let template = engine::string(template);
    for (name, &index) in params {
        let name = bytes(name);
        let mut key = Zval::new();
        match index_key(&name) {
            Some(index) => key.set_long(index),
            None => key = engine::string(&name),
        }
        let mut position = Zval::new();
        position.set_long(i64::try_from(index).unwrap_or(i64::MAX));
        if call_method_cached(route, &SET_PATH_PARAM, &SET_PATH_PARAM_CACHE, &[key, position, template.shallow_clone()])
            .is_none()
        {
            return false;
        }
    }
    true
}

/// `setWildcard(?Route $route): void`.
extern "C" fn set_wildcard(ex: &mut ExecuteData, _: &mut Zval) {
    guard_engine(|| {
        let Some(arg) = required(ex, "setWildcard", 1, 1) else { return };
        let Some(route) = route_arg(ex, 1, arg, true) else { return };
        let set = !route.is_null();
        state(|state| {
            let id = set.then(|| *state.wildcard.get_or_insert_with(|| state.router.push(())));
            state.router.set_wildcard(id);
        });
        assign(WILDCARD, route);
    });
}

/// `match(string $method, string $path): ?RouteMatch`.
extern "C" fn r#match(ex: &mut ExecuteData, retval: &mut Zval) {
    guard_engine(|| {
        let Some(arg) = required(ex, "match", 1, 2) else { return };
        let Some(method) = string_arg(ex, 1, arg) else { return };
        let Some(arg) = required(ex, "match", 2, 2) else { return };
        let Some(path) = string_arg(ex, 2, arg) else { return };
        let method_bytes = method.zend_str().map_or(&[][..], ZendStr::as_bytes);
        let path_bytes = path.zend_str().map_or(&[][..], ZendStr::as_bytes);
        // What the crate found, as owned bytes: the template it stores, and whether its params
        // are read (a template match) or not (a `*` template).
        let found = state(|state| {
            state.router.locate(&text(method_bytes), &text(path_bytes)).map(|located| match located {
                Located::Template { template, .. } => Some((bytes(template).into_owned(), true)),
                Located::Wildcard { template, .. } => Some((bytes(template).into_owned(), false)),
                Located::Fallback { .. } => None,
            })
        });
        let Some(found) = found else {
            retval.set_null();
            return;
        };
        let route = match &found {
            Some((template, _)) => slot(ROUTES)
                .and_then(|routes| element(routes, method_bytes))
                .and_then(|list| element(list, template))
                .map(Zval::shallow_clone),
            None => slot(WILDCARD).map(|wildcard| wildcard.shallow_clone()).filter(|route| !route.is_null()),
        };
        let Some(route) = route else {
            if !has_exception() {
                engine::error(&format!("{NAME}: the crate's routing table and static::$routes disagree"));
            }
            return;
        };
        let params = match found {
            Some((template, true)) => {
                let Some(params) = call_method_cached(
                    &route,
                    &RESOLVE_PARAMS,
                    &RESOLVE_PARAMS_CACHE,
                    &[path, engine::string(&template)],
                ) else {
                    return;
                };
                params
            }
            _ => engine::empty_array(),
        };
        if let Some(found) = route_match(route, params) {
            *retval = found;
        }
    });
}

/// `new RouteMatch($route, $params)`; `None` with the exception pending.
fn route_match(route: Zval, params: Zval) -> Option<Zval> {
    let class = route_match_class()?;
    let mut object = Zval::new();
    let class_ptr = std::ptr::from_ref(class).cast_mut();
    // SAFETY: a loaded class, instantiated as `new` does; its constructor called on the new object
    // with initialized arguments that outlive the call.
    unsafe {
        if object_init_ex(std::ptr::from_mut(&mut object).cast(), class_ptr) != 0 {
            return None;
        }
        if !class.constructor.is_null() {
            let mut arguments = [route, params];
            let mut result = Zval::new();
            ext_php_rs::ffi::zend_call_known_function(
                class.constructor,
                object.value.obj,
                class_ptr,
                &raw mut result,
                2,
                arguments.as_mut_ptr().cast(),
                std::ptr::null_mut(),
            );
        }
    }
    if has_exception() { None } else { Some(object) }
}

/// `RouteMatch`'s class, autoloaded as `new` loads it; `None` with the `Error` pending.
fn route_match_class() -> Option<&'static ClassEntry> {
    let cached = ROUTE_MATCH_CLASS.with(Cell::get);
    // SAFETY: a user class entry lives until the request ends, when the pointer is forgotten.
    if let Some(class) = unsafe { cached.as_ref() } {
        return Some(class);
    }
    let Some(class) = ClassEntry::try_find(ROUTE_MATCH) else {
        if !has_exception() {
            engine::error(&format!("Class \"{ROUTE_MATCH}\" not found"));
        }
        return None;
    };
    ROUTE_MATCH_CLASS.with(|cell| cell.set(class));
    Some(class)
}

/// `preparePath(string $path): array`: `[$template, $params]`, recording the param positions.
extern "C" fn prepare_path(ex: &mut ExecuteData, retval: &mut Zval) {
    guard_engine(|| {
        let Some(arg) = required(ex, "preparePath", 1, 1) else { return };
        let Some(path) = string_arg(ex, 1, arg) else { return };
        let path = path.zend_str().map_or(&[][..], ZendStr::as_bytes);
        let (prepared, positions) = state(|state| {
            let before = state.router.positions().len();
            let prepared = state.router.prepare(&text(path));
            (prepared, state.recorded(before))
        });
        sync_params(positions.as_deref());
        let (template, params) = match prepared {
            Ok(prepared) => prepared,
            Err(error) => return throw(&error),
        };
        let mut indexes = ZendHashTable::new();
        for (name, index) in params {
            let mut position = Zval::new();
            position.set_long(i64::try_from(index).unwrap_or(i64::MAX));
            engine::update(&mut indexes, &Key::of(&bytes(&name)), position);
        }
        let mut pair = ZendHashTable::with_capacity(2);
        let _ = pair.push(engine::string(&bytes(&template)));
        let mut indexes_zval = Zval::new();
        indexes_zval.set_hashtable(indexes);
        let _ = pair.push(indexes_zval);
        retval.set_hashtable(pair);
    });
}

/// `reset(): void`.
extern "C" fn reset(_: &mut ExecuteData, _: &mut Zval) {
    guard_engine(|| {
        state(|state| *state = State::new());
        assign(PARAMS, engine::empty_array());
        assign(WILDCARD, Zval::null());
        let mut no = Zval::new();
        no.set_bool(false);
        assign(ALLOW_OVERRIDE, no);
        assign(ROUTES, default_routes());
    });
}
