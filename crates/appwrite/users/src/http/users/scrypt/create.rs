//! `POST /v1/users/scrypt`: `Modules/Users/Http/Users/Scrypt/Create.php`.

use utopia_auth::hashes::Scrypt;
use utopia_http::Response;
use utopia_validators::object::{Range, Text};

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::Password;

use crate::http::users::scrypt::argument;
use crate::http::users::{common, finish, name};
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    POST "/v1/users/scrypt",
    name: "createScryptUser",
    sdk: "createScryptUser",
    scopes: WRITE,
    audit: audit("user.create", "user/{response.$id}"),
    dry_run: true,
    action: action
);

pub async fn action(context: &mut Context) -> Result<Response> {
    let c = common(context, &Password::default())?;
    let salt = context.required_str("passwordSalt", &Text::new(128))?;
    let cpu = context.required("passwordCpu", &Range::new(2, 65536))?;
    let memory = context.required("passwordMemory", &Range::new(1, 16))?;
    let parallel = context.required("passwordParallel", &Range::new(1, 4))?;
    let length = context.required("passwordLength", &Range::new(16, 128))?;
    let n = name(context)?;
    let as_int = |v: &serde_json::Value| Range::value(v).unwrap_or(0);
    let mut hash = Scrypt::new();
    hash.set_salt(salt.as_bytes())
        .and_then(|h| h.set_cpu_cost(as_int(&cpu)))
        .and_then(|h| h.set_memory_cost(as_int(&memory)))
        .and_then(|h| h.set_parallel_cost(as_int(&parallel)))
        .and_then(|h| h.set_length(as_int(&length)))
        .map_err(argument)?;
    finish(context, c, n, Box::new(hash)).await
}
