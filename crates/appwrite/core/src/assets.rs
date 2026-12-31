//! The files of the repository the API reads while it serves, below [`crate::config::assets_root`].

use std::path::Path;

pub const AUTH_METHODS: &str = "app/config/auth-methods.json";
pub const AVATARS: &str = "app/config/avatars";
pub const CONTINENTS: &str = "app/config/locale/continents.json";
pub const COUNTRIES: &str = "app/config/locale/countries.json";
pub const CURRENCIES: &str = "app/config/locale/currencies.json";
pub const EUROPEAN_UNION: &str = "app/config/locale/eu.json";
pub const EVENTS: &str = "app/config/events.json";
pub const FONT: &str = "app/assets/fonts/inter-v8-latin-regular.ttf";
pub const FUNCTION_FRAMEWORKS: &str = "app/config/function-frameworks.json";
pub const FUNCTION_TEMPLATES: &str = "app/config/templates/function.json";
pub const LANGUAGES: &str = "app/config/locale/languages.json";
pub const LOCALES: &str = "app/config/locale/codes.json";
pub const ORGANIZATION_SCOPES: &str = "app/config/scopes/organization.json";
pub const PASSWORDS: &str = "app/assets/security/10k-common-passwords";
pub const PHONES: &str = "app/config/locale/phones.json";
pub const PROJECT_SCOPES: &str = "app/config/scopes/project.json";
pub const PROTOCOLS: &str = "app/config/protocols.json";
pub const RUNTIME_STAGES: &str = "app/config/runtime-stages.json";
pub const SERVICES: &str = "app/config/services.json";
pub const SITE_FRAMEWORKS: &str = "app/config/frameworks.json";
pub const SITE_TEMPLATES: &str = "app/config/templates/site.json";
pub const TRANSLATIONS: &str = "app/config/locale/translations";
pub const VIDEO_CODECS: &str = "app/config/videos-codecs.json";

const ALL: &[&str] = &[
    "app/config/avatars/browsers",
    "app/config/avatars/browsers.json",
    "app/config/avatars/credit-cards",
    "app/config/avatars/credit-cards.json",
    "app/config/avatars/flags",
    "app/config/avatars/flags.json",
    "app/config/locale/templates",
    "app/config/storage/logos",
    AUTH_METHODS,
    CONTINENTS,
    COUNTRIES,
    CURRENCIES,
    EUROPEAN_UNION,
    FONT,
    FUNCTION_FRAMEWORKS,
    FUNCTION_TEMPLATES,
    LANGUAGES,
    LOCALES,
    ORGANIZATION_SCOPES,
    PASSWORDS,
    PHONES,
    PROJECT_SCOPES,
    PROTOCOLS,
    RUNTIME_STAGES,
    SERVICES,
    SITE_FRAMEWORKS,
    SITE_TEMPLATES,
    TRANSLATIONS,
    VIDEO_CODECS,
];

/// Fails with the name of each file that is missing or cannot be read. A route would answer as if its list were empty.
pub fn verify(root: &Path) -> Result<(), String> {
    let unreadable: Vec<String> =
        ALL.iter().filter_map(|asset| read(&root.join(asset)).err().map(|error| format!("{asset}: {error}"))).collect();
    if unreadable.is_empty() {
        return Ok(());
    }

    Err(format!("The API cannot read its files in {}:\n{}", root.display(), unreadable.join("\n")))
}

fn read(path: &Path) -> std::io::Result<()> {
    if path.is_dir() {
        return std::fs::read_dir(path)?.next().map_or_else(|| Err(std::io::ErrorKind::NotFound.into()), |_| Ok(()));
    }
    let content = std::fs::read(path)?;
    if path.extension().is_some_and(|extension| extension == "json") {
        serde_json::from_slice::<serde::de::IgnoredAny>(&content)?;
    }

    Ok(())
}
