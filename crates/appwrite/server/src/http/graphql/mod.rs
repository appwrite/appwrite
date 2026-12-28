//! PHP serves GraphQL. POST bodies are SDK inputs even though PHP reads the raw request.
use appwrite_core::platform::params::{Parameter, Text};
use appwrite_core::platform::{Group, Labels, Limit, Part, Route};
use appwrite_core::{param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

const GROUPS: &[Group] = &[Group::GraphQL];
const LABELS: Labels = Labels { abuse: &[Limit::attempts(&[Part::Url, Part::Ip], 60, 60)], ..Labels::NONE };

enum Query {
    Text,
    Body(&'static str),
}

impl Parameter for Query {
    fn metadata(&self) -> Value {
        match self {
            Self::Text => {
                json!({"default":"","validator":"Text","max":0,"min":0,"example":"query { localeGet { ip } }"})
            }
            Self::Body(example) => json!({"default":[],"validator":"JSON","example":example}),
        }
    }
}

pub mod create;
pub mod get;
pub mod mutation;

pub(crate) const ROUTES: &[Route] = &[get::ROUTE, mutation::create::ROUTE, create::ROUTE];
