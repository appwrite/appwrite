//! `PATCH /v1/account/receipts/:type`: `Modules/Console/Http/Receipts/Update.php`.

use serde_json::{Value as Json, json};
use utopia_database::value::Value;
use utopia_http::Response;
use utopia_validators::object::{ArrayList, Text, WhiteList};

use appwrite_core::platform::params::{Input, Parameter, Uid};
use appwrite_core::platform::{ActionContext, Context, Route};
use appwrite_core::{Error, ErrorType, Result, params};

use crate::{ACCOUNT, receipts};

const ID_BYTES: usize = 128;
const IDS: usize = 100;

pub(crate) struct ReceiptType;
impl Input for ReceiptType {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &WhiteList::strict(receipts::TYPES))
    }
}
impl Parameter for ReceiptType {
    fn metadata(&self) -> Json {
        json!({"validator": "WhiteList", "strict": true, "default": "", "values": receipts::TYPES})
    }
}

pub(crate) struct ReceiptIds;
impl Input for ReceiptIds {
    type Output = Vec<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Vec<String>> {
        let ids = context.required(name, &ArrayList::new(Text::with_min(ID_BYTES, 1), IDS))?;
        Ok(match ids {
            Json::Array(items) => items.iter().filter_map(Json::as_str).map(str::to_owned).collect(),
            Json::Object(items) => items.values().filter_map(Json::as_str).map(str::to_owned).collect(),
            _ => Vec::new(),
        })
    }
}
impl Parameter for ReceiptIds {
    fn metadata(&self) -> Json {
        json!({"validator": "Text", "arrayMax": IDS, "max": ID_BYTES, "default": []})
    }
}

params! { Params {
    kind: param!("type", ReceiptType, "Receipt type."),
    account_id: param!("accountId", Uid, "Expected signed-in account. Prevents replay after switching accounts."),
    ids: param!("ids", ReceiptIds, "Item IDs to record for this type."),
} }

/// No SDK method, so no namespace.
pub const ROUTE: Route = route!(
    PATCH "/v1/account/receipts/:type",
    name: "updateReceipts",
    sdk: "",
    scopes: ACCOUNT,
    dry_run: true,
    summary: "Record account receipts",
    description: "",
    group: "account",
    auth: &[],
    params: Params,
    responses: &[(200, "none")],
    serve: Rust(action)
);

/// `PATCH /v1/account/receipts/:type`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { kind, account_id, ids } = params;

    let id = match context.user() {
        Some(user) if context.project().is_console() && user.id == account_id => user.id.clone(),
        _ => return Err(Error::new(ErrorType::UserUnauthorized)),
    };
    context.commit();
    let ids = receipts::record(&context.db()?, &id, &kind, &ids).await??;
    Ok(context.ok(&json!({"type": kind, "ids": ids})))
}
