//! Public form metadata derived from the PHP provider update validators.
use crate::Result;
use crate::platform::params::StaticList;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use utopia_database::Document;

#[derive(Deserialize, Serialize)]
struct Parameter {
    #[serde(rename = "$id")]
    id: String,
    name: String,
    example: String,
    #[serde(default)]
    hint: String,
    #[serde(rename = "type")]
    kind: String,
    values: Vec<String>,
    max: i64,
}

#[derive(Deserialize, Serialize)]
struct Provider {
    #[serde(rename = "$id")]
    id: String,
    parameters: Vec<Parameter>,
}

struct ProviderId(String);

impl From<&Document> for ProviderId {
    fn from(row: &Document) -> Self {
        Self(row.id().to_owned())
    }
}

#[derive(Serialize)]
pub struct ProviderList {
    total: i64,
    #[serde(rename = "oAuth2Providers")]
    providers: Vec<Provider>,
}

pub struct Catalog(Vec<Provider>);

impl Catalog {
    pub async fn load() -> Option<Self> {
        let bytes = utopia_async::fs::read("/run/appwrite-console/oauth2-providers.json").await.ok()?;
        serde_json::from_slice(&bytes).ok().map(Self)
    }

    pub async fn list(self, queries: StaticList, total: bool) -> Result<ProviderList> {
        if queries.is_unfiltered() {
            return Ok(ProviderList { total: if total { self.0.len() as i64 } else { 0 }, providers: self.0 });
        }

        // Only IDs belong in the static query engine. Attach parameters after pagination.
        let mut providers = HashMap::with_capacity(self.0.len());
        let mut rows = Vec::with_capacity(self.0.len());
        for provider in self.0 {
            rows.push(Document::from_pairs([("$id", provider.id.as_str().into())])?);
            providers.insert(provider.id.clone(), provider);
        }
        let (page, total) = queries.find_page::<ProviderId>(rows, total).await?;
        let providers = page
            .into_iter()
            .map(|id| providers.remove(&id.0).ok_or_else(|| crate::Error::new(crate::ErrorType::GeneralServerError)))
            .collect::<Result<Vec<_>>>()?;
        Ok(ProviderList { total, providers })
    }
}
