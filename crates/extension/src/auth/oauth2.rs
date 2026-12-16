//! The first switchable Auth package binding: the OpenID Connect prompt enum and parser.

use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::PropertyFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::zend::{ClassEntry, ce};

use crate::libraries::Library;
use crate::string::PhpString;

/// `auth`: opt-in classes from `packages/auth`; hashes remain in stable `auth-hashes`.
pub const LIBRARY: Library = Library {
    name: "auth",
    switchable: true,
    needs: &["auth-hashes"],
    classes: |module| module.enumeration::<Prompt>().class::<Prompts>(),
    ..Library::NONE
};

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

/// `Utopia\Auth\OAuth2\Prompts`.
#[php_class]
#[php(name = "Utopia\\Auth\\OAuth2\\Prompts")]
pub struct Prompts {
    inner: utopia_auth::oauth2::Prompts,
    #[php(prop, flags = PropertyFlags::Private)]
    prompts: Vec<Prompt>,
}

#[php_impl]
impl Prompts {
    #[php(name = "fromString")]
    pub fn from_string(prompt: PhpString<'_>) -> PhpResult<Self> {
        let inner = utopia_auth::oauth2::Prompts::from_string(prompt.bytes()).map_err(exception)?;
        let prompts = inner
            .to_vec()
            .into_iter()
            .map(|name| {
                utopia_auth::oauth2::Prompt::from_name(name.as_bytes())
                    .map(Prompt::from)
                    .expect("the Rust prompt parser returns only declared prompt values")
            })
            .collect();
        Ok(Self { inner, prompts })
    }

    pub fn contains(&self, prompt: Prompt) -> bool {
        self.inner.contains(prompt.into())
    }

    #[php(name = "toArray")]
    pub fn to_array(&self) -> Vec<String> {
        self.inner.to_vec().into_iter().map(str::to_owned).collect()
    }

    #[php(name = "toString")]
    pub fn to_string_value(&self) -> String {
        self.inner.to_string_value()
    }
}

fn exception(error: utopia_auth::Error) -> PhpException {
    let class = ClassEntry::try_find(error.php_class()).unwrap_or_else(ce::exception);
    crate::emails::throwable(class, error.message_bytes())
}
