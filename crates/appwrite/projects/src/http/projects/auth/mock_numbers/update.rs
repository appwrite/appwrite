use std::collections::HashSet;

use crate::http::projects::GROUPS;
use crate::unported::Unported;
use appwrite_core::platform::{ActionContext, Context, Labels, Reply, Route};
use appwrite_core::response::Version;
use appwrite_core::unported::refuse;
use appwrite_core::{Error, ErrorType, Result, route, validators};
use serde_json::Value as Json;
use utopia_database::value::Array;
use utopia_database::{Document, Value};
use utopia_http::Method;
use utopia_validators::object::{self, ArrayList, Input, Text, Type, Validator, Verdict};

const LIMIT: usize = 10;

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/projects/:projectId/auth/mock-numbers",
    namespace: "", name: "updateProjectMockNumbers", sdk: "",
    scopes: &["projects.write"], groups: GROUPS, labels: Labels::NONE,
    serve: Ready(action),
);

/// `Appwrite\Auth\Validator\MockNumber`: a phone number and its one-time password.
struct MockNumber;

impl MockNumber {
    fn verify(value: &Json) -> Result<(), String> {
        let (Some(phone), Some(otp)) = (field(value, "phone"), field(value, "otp")) else {
            return Err("Invalid payload structure. Please check the \"phone\" and \"otp\" fields".to_owned());
        };
        validators::Phone::default().check(phone)?;
        if !Text::with_min(6, 6).with_allow_list(Text::NUMBERS).is_valid(otp) {
            return Err("Invalid OTP. Please make sure the OTP is a 6 digit number".to_owned());
        }

        Ok(())
    }
}

impl Validator for MockNumber {
    fn description(&self) -> String {
        String::new()
    }

    fn is_valid(&self, value: &Json) -> bool {
        Self::verify(value).is_ok()
    }

    fn validate(&self, value: Input<'_>) -> Result<Verdict, object::Error> {
        let verified = match value {
            Input::Json(value) => Self::verify(value),
            Input::Value(value) => Self::verify(&value.try_to_json().unwrap_or_default()),
        };
        Ok(match verified {
            Ok(()) => Verdict::VALID,
            Err(description) => Verdict::decided(false, Some(description.into())),
        })
    }

    fn kind(&self) -> Type {
        Type::Object
    }
}

fn field<'a>(value: &'a Json, name: &str) -> Option<&'a Json> {
    value.get(name).filter(|value| !value.is_null())
}

async fn action(context: &mut Context) -> Result<Reply> {
    let db = context.platform_db()?;
    let project_id = context.required_str("projectId", &validators::uid_for(&db))?;
    let numbers = context.required("numbers", &ArrayList::new(MockNumber, LIMIT))?;

    let mut phones = HashSet::new();
    let entries: Vec<&Json> = match &numbers {
        Json::Array(entries) => entries.iter().collect(),
        Json::Object(entries) => entries.values().collect(),
        _ => Vec::new(),
    };
    if !entries.into_iter().all(|entry| phones.insert(field(entry, "phone"))) {
        return Err(Error::with_message(ErrorType::GeneralBadRequest, "Duplicate phone numbers are not allowed."));
    }

    // Before 1.9.5 a project's answer has its keys, webhooks and OAuth2 providers too.
    if context.older_format().is_some_and(|format| format < Version(1, 9, 5)) {
        return Err(refuse(context, Unported::ProjectFormat));
    }

    let mut ctx = ActionContext::new(context);
    let change = |project: &Document| {
        let mut auths = match project.get("auths") {
            Some(Value::Array(auths) | Value::Object(auths)) => auths.clone(),
            _ => Array::default(),
        };
        auths.set("mockNumbers".into(), Value::from_json(&numbers));
        let mut updates = Document::default();
        updates.put("auths", Value::Array(auths));

        Ok((updates, ()))
    };
    let (project, ()) = ctx.change_project_by_id(&db, &project_id, change).await?;

    Ok(ctx.ok(&ctx.project_answer(&project)?))
}
