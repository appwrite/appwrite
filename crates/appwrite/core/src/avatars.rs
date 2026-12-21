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
    flags: Option<Catalog>,
    browsers: Option<Catalog>,
    cards: Option<Catalog>,
}

impl Catalogs {
    pub(crate) async fn load(config: &Config) -> Self {
        Self {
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

pub struct Dimension;

impl Parameter for Dimension {
    fn metadata(&self) -> Value {
        json!({"default":100,"validator":"Range","optional":true,"min":0,"max":2000})
    }
}

impl Input for Dimension {
    type Output = u32;

    fn read(&self, context: &mut Context, name: &str) -> Result<u32> {
        let value = context.optional(name, 100.into(), &Range::new(0, 2000))?;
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
