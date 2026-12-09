use serde_json::{Map, Value};

use crate::events::FunctionRecord;

pub const UNREADABLE: &str = "The deployment's environment could not be read, so it was not started on the project's variables in its place. Please try again later.";

pub const UNREADABLE_CODE: i64 = 500;

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    Query(String),
    Unreadable(String),
}

pub fn refuse(execution: &mut Map<String, Value>) {
    execution.insert("status".into(), Value::String("failed".to_owned()));
    execution.insert("responseStatusCode".into(), Value::from(UNREADABLE_CODE));
    execution.insert("errors".into(), Value::String(format!("{UNREADABLE}\nError Code: {UNREADABLE_CODE}")));
}

pub fn is_name(key: &str) -> bool {
    if key == "." || key.starts_with("..") {
        return false;
    }
    let mut characters = key.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    let valid = |character: char| character.is_ascii_alphabetic() || matches!(character, '-' | '.' | '_');
    valid(first) && characters.all(|character| valid(character) || character.is_ascii_digit())
}

pub fn parse(plain: &str) -> Result<Vec<(String, String)>, String> {
    if plain.trim().is_empty() {
        return Ok(Vec::new());
    }
    let environment = match serde_json::from_str::<Value>(plain) {
        Ok(Value::Object(environment)) => environment,
        // PHP encodes an empty array as a JSON list.
        Ok(Value::Null | Value::Array(_)) => return Ok(Vec::new()),
        Ok(_) => return Err("deployment environment is not a JSON object".to_owned()),
        Err(error) => return Err(format!("invalid deployment environment JSON: {error}")),
    };
    Ok(environment
        .into_iter()
        .filter(|(key, _)| is_name(key))
        .filter_map(|(key, value)| scalar(&value).map(|value| (key, value)))
        .collect())
}

// Matches PHP's (string) cast.
fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(value) => Some(value.clone()),
        Value::Bool(true) => Some("1".to_owned()),
        Value::Bool(false) => Some(String::new()),
        Value::Number(number) => Some(match number.as_f64() {
            Some(float) if !number.is_i64() && !number.is_u64() && float.is_finite() && float.fract() == 0.0 => {
                format!("{float:.0}")
            }
            _ => number.to_string(),
        }),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

pub fn merge(
    function: &FunctionRecord,
    environment: &[(String, String)],
    platform: Map<String, Value>,
) -> Map<String, Value> {
    let mut variables = Map::new();
    for (key, value) in function.vars_project.iter().chain(&function.vars).chain(environment) {
        variables.insert(key.clone(), Value::String(value.clone()));
    }
    variables.extend(platform);
    variables
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn names_follow_the_kubernetes_rule() {
        for name in ["DATABASE_URL", "a", "_private", "-dash", ".dot", "with.dot-and_9"] {
            assert!(is_name(name), "{name} should be accepted");
        }
        for name in ["", ".", "..", "..hidden", "9LIVES", "HAS SPACE", "EQUALS=", "ÜNICODE"] {
            assert!(!is_name(name), "{name} should be refused");
        }
    }

    #[test]
    fn parse_keeps_valid_scalar_entries() {
        let parsed = parse(
            &json!({
                "DATABASE_URL": "postgres://branch",
                "PORT": 5432,
                "RATIO": 2.0,
                "HALF": 0.5,
                "ENABLED": true,
                "DISABLED": false,
                "9INVALID": "dropped",
                "NULL": null,
                "LIST": ["dropped"],
                "MAP": {"dropped": true}
            })
            .to_string(),
        );
        assert_eq!(
            parsed,
            Ok(vec![
                ("DATABASE_URL".to_owned(), "postgres://branch".to_owned()),
                ("PORT".to_owned(), "5432".to_owned()),
                ("RATIO".to_owned(), "2".to_owned()),
                ("HALF".to_owned(), "0.5".to_owned()),
                ("ENABLED".to_owned(), "1".to_owned()),
                ("DISABLED".to_owned(), String::new()),
            ])
        );
    }

    #[test]
    fn parse_reads_an_empty_value_null_and_a_list_as_nothing() {
        for plain in ["", " ", "[]", "[\"A\"]", "null", "{}"] {
            assert_eq!(parse(plain), Ok(Vec::new()), "{plain} should parse to nothing");
        }
    }

    #[test]
    fn parse_refuses_a_corrupt_value() {
        for plain in ["\"text\"", "5", "true", "{not json"] {
            assert!(parse(plain).is_err(), "{plain} must not read as an empty environment");
        }
    }

    #[test]
    fn environment_overrides_user_variables_and_never_platform_keys() {
        let function = FunctionRecord {
            vars_project: vec![("SHARED".into(), "project".into()), ("DATABASE_URL".into(), "project".into())],
            vars: vec![("DATABASE_URL".into(), "function".into()), ("OWN".into(), "function".into())],
            ..FunctionRecord::default()
        };
        let environment = vec![
            ("DATABASE_URL".to_owned(), "branch".to_owned()),
            ("APPWRITE_FUNCTION_JWT".to_owned(), "forged".to_owned()),
        ];
        let mut platform = Map::new();
        platform.insert("APPWRITE_FUNCTION_JWT".into(), json!("caller"));
        platform.insert("APPWRITE_FUNCTION_ID".into(), json!("function"));

        let variables = merge(&function, &environment, platform);

        assert_eq!(variables["SHARED"], json!("project"));
        assert_eq!(variables["OWN"], json!("function"));
        assert_eq!(variables["DATABASE_URL"], json!("branch"));
        assert_eq!(variables["APPWRITE_FUNCTION_JWT"], json!("caller"));
        assert_eq!(variables["APPWRITE_FUNCTION_ID"], json!("function"));
    }

    #[test]
    fn a_refused_execution_fails_with_the_unreadable_error() {
        let mut execution = Map::new();
        execution.insert("status".into(), json!("processing"));
        execution.insert("logs".into(), json!(""));

        refuse(&mut execution);

        assert_eq!(
            Value::Object(execution),
            json!({
                "status": "failed",
                "responseStatusCode": 500,
                "errors": format!("{UNREADABLE}\nError Code: 500"),
                "logs": "",
            })
        );
    }

    #[test]
    fn an_empty_environment_keeps_the_user_variables() {
        let function = FunctionRecord { vars: vec![("OWN".into(), "function".into())], ..FunctionRecord::default() };
        let variables = merge(&function, &[], Map::new());
        assert_eq!(variables, json!({"OWN": "function"}).as_object().cloned().unwrap());
    }
}
