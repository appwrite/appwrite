//! Switchable Auth enums and OAuth2 values.

mod authorization_details;
mod client_id_metadata_document;
mod client_identifier_url;
mod par;
mod redirect_uris;
mod resource_indicators;

use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::builders::EnumBuilder;
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::convert::{FromZval, IntoZval};
use ext_php_rs::enum_::RegisteredEnum;
use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::{ClassFlags, MethodFlags};
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendObject, Zval};
use ext_php_rs::zend::{ClassEntry, ExecuteData, ce};

use super::string_pair;
use crate::classes::engine::{self, Declared, MAY_BE_ARRAY, MAY_BE_BOOL, MAY_BE_STRING, Property, PropertyType};
use crate::classes::leaf::{self, Method, PUBLIC};
use crate::libraries::Library;
use crate::panic::guarded;

/// `auth`: opt-in classes from `packages/auth`; hashes remain in stable `auth-hashes`.
pub const LIBRARY: Library =
    Library { name: "auth", switchable: true, needs: &["auth-hashes"], startup: register, ..Library::NONE };

/// `Utopia\Auth\Enums\AuthorizationDetail`.
#[php_enum]
#[php(name = "Utopia\\Auth\\Enums\\AuthorizationDetail")]
#[derive(Clone, Copy)]
pub enum AuthorizationDetail {
    #[php(value = "type")]
    Type,
    #[php(value = "locations")]
    Locations,
    #[php(value = "actions")]
    Actions,
    #[php(value = "datatypes")]
    Datatypes,
    #[php(value = "identifier")]
    Identifier,
    #[php(value = "privileges")]
    Privileges,
}

/// `Utopia\Auth\Enums\Claim`.
#[php_enum]
#[php(name = "Utopia\\Auth\\Enums\\Claim")]
#[derive(Clone, Copy)]
pub enum Claim {
    #[php(value = "iss")]
    Issuer,
    #[php(value = "sub")]
    Subject,
    #[php(value = "aud")]
    Audience,
    #[php(value = "exp")]
    Expiration,
    #[php(value = "nbf")]
    NotBefore,
    #[php(value = "iat")]
    IssuedAt,
    #[php(value = "jti")]
    JwtId,
    #[php(value = "client_id")]
    ClientId,
    #[php(value = "auth_time")]
    AuthTime,
    #[php(value = "scope")]
    Scope,
    #[php(value = "nonce")]
    Nonce,
    #[php(value = "at_hash")]
    AccessTokenHash,
    #[php(value = "c_hash")]
    CodeHash,
}

/// `Utopia\Auth\Enums\Header`.
#[php_enum]
#[php(name = "Utopia\\Auth\\Enums\\Header")]
#[derive(Clone, Copy)]
pub enum Header {
    #[php(value = "typ")]
    Type,
    #[php(value = "alg")]
    Algorithm,
    #[php(value = "kid")]
    KeyId,
}

/// `Utopia\Auth\Enums\Prompt`.
#[php_enum]
#[php(name = "Utopia\\Auth\\Enums\\Prompt")]
#[derive(Clone, Copy)]
pub enum Prompt {
    #[php(value = "none")]
    None,
    #[php(value = "login")]
    Login,
    #[php(value = "consent")]
    Consent,
    #[php(value = "select_account")]
    SelectAccount,
}

impl From<Prompt> for utopia_auth::oauth2::Prompt {
    fn from(value: Prompt) -> Self {
        match value {
            Prompt::None => Self::None,
            Prompt::Login => Self::Login,
            Prompt::Consent => Self::Consent,
            Prompt::SelectAccount => Self::SelectAccount,
        }
    }
}

impl From<utopia_auth::oauth2::Prompt> for Prompt {
    fn from(value: utopia_auth::oauth2::Prompt) -> Self {
        match value {
            utopia_auth::oauth2::Prompt::None => Self::None,
            utopia_auth::oauth2::Prompt::Login => Self::Login,
            utopia_auth::oauth2::Prompt::Consent => Self::Consent,
            utopia_auth::oauth2::Prompt::SelectAccount => Self::SelectAccount,
        }
    }
}

const ENUM: &str = "Utopia\\Auth\\Enums\\Prompt";
const CLASS_NAME: &str = "Utopia\\Auth\\OAuth2\\Prompts";
static CLASS: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
static PROMPTS: Property = Property::new("prompts");

const METHODS: &[Method] = &[
    Method {
        name: "__construct",
        handler: guarded!(construct),
        flags: leaf::PRIVATE,
        params: &[("prompts", MAY_BE_ARRAY, None)],
        returns: 0,
    },
    Method {
        name: "fromString",
        handler: guarded!(parse),
        flags: PUBLIC.union(MethodFlags::Static),
        params: &[("prompt", MAY_BE_STRING, None)],
        returns: leaf::CLASS,
    },
    Method {
        name: "contains",
        handler: guarded!(contains),
        flags: PUBLIC,
        params: &[("prompt", leaf::CLASS, None)],
        returns: MAY_BE_BOOL,
    },
    Method { name: "toArray", handler: guarded!(to_array), flags: PUBLIC, params: &[], returns: MAY_BE_ARRAY },
    Method { name: "toString", handler: guarded!(to_string), flags: PUBLIC, params: &[], returns: MAY_BE_STRING },
];

fn invalid_argument() -> &'static ClassEntry {
    engine::registered("InvalidArgumentException").expect("SPL registers InvalidArgumentException before utopia")
}

// Zend omits the final flag for internal enums. Set it before publishing the
// class entry so reflection matches the package's PHP enums.
fn register_enum<T: RegisteredClass + RegisteredEnum>() -> ext_php_rs::error::Result<()> {
    let mut builder = EnumBuilder::new(T::CLASS_NAME);
    for case in T::CASES {
        builder = builder.case(case);
    }
    for (method, flags) in T::method_builders() {
        builder = builder.method(method, flags);
    }
    builder
        .registration(|class, args| {
            class.ce_flags |= ClassFlags::Final.bits();
            T::get_metadata().set_ce(class);
            T::get_metadata().set_arg_info(args);
        })
        .docs(T::DOC_COMMENTS)
        .register()
}

fn register() -> ext_php_rs::error::Result<()> {
    register_enum::<AuthorizationDetail>()?;
    register_enum::<Claim>()?;
    register_enum::<Header>()?;
    register_enum::<Prompt>()?;

    let parent = (invalid_argument as fn() -> &'static ClassEntry, "InvalidArgumentException");
    for name in ["Utopia\\Auth\\OAuth2\\InvalidPromptException", "Utopia\\Auth\\OAuth2\\InvalidRequestUriException"] {
        leaf::build(name, parent, &[], |class, _| {
            engine::declare_constant(class, "ERROR_CODE", engine::interned(b"invalid_request"), MAY_BE_STRING);
        })?;
    }
    leaf::build("Utopia\\Auth\\OAuth2\\InvalidResourceException", parent, &[], |class, _| {
        engine::declare_constant(class, "ERROR_CODE", engine::interned(b"invalid_target"), 0);
    })?;
    leaf::build("Utopia\\Auth\\OAuth2\\InvalidClientMetadataException", parent, &[], |_, _| {})?;

    super::proof::register()?;
    super::session_store::register()?;
    client_identifier_url::register()?;
    par::register()?;
    redirect_uris::register()?;
    client_id_metadata_document::register()?;
    authorization_details::register()?;
    resource_indicators::register()?;

    // An ordinary PHP object preserves the package's private readonly array across clones and serialization.
    leaf::class(CLASS_NAME, METHODS)
        .registration(|class, tables| {
            engine::declare_property(
                class,
                &PROMPTS,
                PropertyType::Mask(MAY_BE_ARRAY),
                Declared { private: true, readonly: true, promoted: false },
                None,
            );
            CLASS.store(class, Ordering::Release);
            leaf::patch(class, METHODS, tables, &["prompts"]);
            if let Some(info) = engine::arg_info(class, "fromstring") {
                engine::set_class_type(&mut info[0], CLASS_NAME);
            }
            if let Some(info) = engine::arg_info(class, "contains") {
                engine::set_class_type(&mut info[1], ENUM);
            }
        })
        .register()
}

fn construct(ex: &mut ExecuteData, _: &mut Zval) {
    let Some(arg) = leaf::value_arg(ex, "Utopia\\Auth\\OAuth2\\Prompts::__construct") else { return };
    let Some(array) = engine::array_arg(ex, 1, arg) else { return };
    if let Some(items) = array.array()
        && items.len() > 1
        && engine::values(items).any(|item| matches!(Prompt::from_zval(item), Some(Prompt::None)))
    {
        return exception(utopia_auth::Error::InvalidPrompt(
            b"prompt=none cannot be combined with other prompt values.".to_vec(),
        ))
        .throw();
    }
    if let Some(this) = leaf::this(ex) {
        engine::initialize(leaf::stored(&CLASS), this, &PROMPTS, array);
    }
}

fn parse(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(arg) = leaf::value_arg(ex, "Utopia\\Auth\\OAuth2\\Prompts::fromString") else { return };
    let Some(input) = engine::str_zval_arg(ex, 1, arg) else { return };
    let Some(text) = input.zend_str() else { return };
    let parsed = match utopia_auth::oauth2::Prompts::from_string(text.as_bytes()) {
        Ok(parsed) => parsed,
        Err(error) => return exception(error).throw(),
    };
    let cases: Vec<Prompt> = parsed.as_slice().iter().copied().map(Prompt::from).collect();
    let array = match cases.into_zval(false) {
        Ok(array) => array,
        Err(error) => return PhpException::from(error).throw(),
    };
    let class = leaf::stored(&CLASS);
    let mut object = ZendObject::new(class);
    engine::initialize(class, &mut object, &PROMPTS, array);
    retval.set_object(&mut object);
}

fn values(ex: &mut ExecuteData) -> Option<Zval> {
    engine::get(leaf::stored(&CLASS), leaf::this(ex)?, &PROMPTS)
}

fn contains(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(arg) = leaf::value_arg(ex, "Utopia\\Auth\\OAuth2\\Prompts::contains") else { return };
    if !arg.object().is_some_and(|object| object.instance_of(Prompt::get_metadata().ce())) {
        return engine::type_error(ex, 1, ENUM, arg);
    }
    if let Some(array) = values(ex)
        && let Some(items) = array.array()
    {
        retval.set_bool(engine::values(items).any(|value| engine::identical(value, arg)));
    }
}

fn names(ex: &mut ExecuteData) -> Option<Vec<&'static str>> {
    let array = values(ex)?;
    engine::values(array.array()?)
        .map(|item| Prompt::from_zval(item).map(|p| utopia_auth::oauth2::Prompt::from(p).as_str()))
        .collect()
}

fn to_array(ex: &mut ExecuteData, retval: &mut Zval) {
    if let Some(names) = names(ex) {
        match names.into_zval(false) {
            Ok(array) => *retval = array,
            Err(error) => PhpException::from(error).throw(),
        }
    }
}

fn to_string(ex: &mut ExecuteData, retval: &mut Zval) {
    if let Some(names) = names(ex) {
        leaf::set_str(retval, names.join(" ").as_bytes());
    }
}

fn exception(error: utopia_auth::Error) -> PhpException {
    let class = ClassEntry::try_find(error.php_class()).unwrap_or_else(ce::exception);
    crate::emails::throwable(class, error.message_bytes())
}
