//! Static Avatar catalogs and request validators.
use crate::Result;
use crate::config::Config;
use crate::platform::Context;
use crate::platform::params::{Input, Parameter};
use crate::unported;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use utopia_validators::object::{Range, WhiteList};

#[derive(Clone, Copy)]
pub struct Unavailable;

impl unported::Reason for Unavailable {
    fn name(self) -> &'static str {
        "avatar-unavailable"
    }

    fn message(self) -> &'static str {
        "The static avatar could not be rendered."
    }
}

pub(crate) struct Catalogs {
    pub(crate) font: Option<std::sync::Arc<[u8]>>,
    flags: Option<Catalog>,
    browsers: Option<Catalog>,
    cards: Option<Catalog>,
}

impl Catalogs {
    pub(crate) async fn load(config: &Config) -> Self {
        Self {
            font: utopia_async::fs::read(config.asset("app/assets/fonts/inter-v8-latin-regular.ttf"))
                .await
                .ok()
                .map(Into::into),
            flags: Catalog::load(config, "flags").await,
            browsers: Catalog::load(config, "browsers").await,
            cards: Catalog::load(config, "credit-cards").await,
        }
    }
}

struct Catalog {
    codes: WhiteList,
    paths: HashMap<String, PathBuf>,
}

impl Catalog {
    async fn load(config: &Config, set: &str) -> Option<Self> {
        #[derive(Deserialize)]
        struct Entry {
            path: String,
        }

        let root = config.asset("app/config/avatars");
        let bytes = utopia_async::fs::read(root.join(format!("{set}.json"))).await.ok()?;
        let entries: serde_json::Map<String, Value> = serde_json::from_slice(&bytes).ok()?;
        if entries.is_empty() {
            return None;
        }
        let codes = WhiteList::new(&entries.keys().map(String::as_str).collect::<Vec<_>>());
        let mut paths = HashMap::new();
        for (code, entry) in entries {
            let entry: Entry = serde_json::from_value(entry).ok()?;
            let path = config.asset(&format!("app/config/{}", entry.path));
            if path.parent()? != root.join(set) || path.extension()? != "png" {
                return None;
            }
            paths.insert(code, path);
        }
        Some(Self { codes, paths })
    }
}

pub enum Set {
    Flag,
    Browser,
    CreditCard,
}

pub struct Code(pub Set);

impl Parameter for Code {
    fn metadata(&self) -> Value {
        let name = match self.0 {
            Set::Flag => "Flag",
            Set::Browser => "Browser",
            Set::CreditCard => "CreditCard",
        };
        json!({"default":"","validator":"AvatarCode","enum":{"name":name}})
    }
}

impl Input for Code {
    type Output = PathBuf;

    fn read(&self, context: &mut Context, name: &str) -> Result<PathBuf> {
        let catalogs = &context.state.avatars;
        let catalog = match self.0 {
            Set::Flag => &catalogs.flags,
            Set::Browser => &catalogs.browsers,
            Set::CreditCard => &catalogs.cards,
        };
        let Some(catalog) = catalog else {
            return Err(unported::refuse(context, Unavailable));
        };
        let code = context.required_str(name, &catalog.codes)?.to_ascii_lowercase();
        catalog.paths.get(&code).cloned().ok_or_else(|| unported::refuse(context, Unavailable))
    }
}

pub struct AvatarRange(pub u32, pub i64, pub i64);

impl Parameter for AvatarRange {
    fn metadata(&self) -> Value {
        json!({"default":self.0,"validator":"Range","optional":true,"min":self.1,"max":self.2})
    }
}

impl Input for AvatarRange {
    type Output = u32;

    fn read(&self, context: &mut Context, name: &str) -> Result<u32> {
        let value = context.optional(name, self.0.into(), &Range::new(self.1, self.2))?;
        Ok(Range::value(&value).unwrap_or_default() as u32)
    }
}

pub struct Quality;

impl Parameter for Quality {
    fn metadata(&self) -> Value {
        json!({"default":-1,"validator":"Range","optional":true,"min":-1,"max":100})
    }
}

impl Input for Quality {
    type Output = Option<u8>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Option<u8>> {
        let value = context.optional(name, (-1).into(), &Range::new(-1, 100))?;
        Ok(Range::value(&value).and_then(|n| u8::try_from(n).ok()))
    }
}

pub struct Background;

impl Parameter for Background {
    fn metadata(&self) -> Value {
        json!({"default":"","validator":"HexColor","optional":true})
    }
}

impl Input for Background {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let color = context.optional_str(name, "", &utopia_validators::object::HexColor)?.unwrap_or_default();
        Ok(if color.is_empty() { "#4F4F4F".to_owned() } else { format!("#{color}") })
    }
}

/// Uppercase before splitting so a letter that expands still contributes one initial.
pub fn initials(label: &str) -> Option<String> {
    let pattern = php_std::pcre::Regex::compiled(br"/^[\p{L}\p{N}]/u").ok()?;
    let upper = label.to_uppercase();
    let name = upper.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0b']).trim_start_matches('@');
    let separator = if name.contains(' ') { ' ' } else { '_' };
    Some(
        name.split(separator)
            .filter(|word| pattern.is_match(word.as_bytes()))
            .filter_map(|word| word.chars().next())
            .take(4)
            .collect(),
    )
}
