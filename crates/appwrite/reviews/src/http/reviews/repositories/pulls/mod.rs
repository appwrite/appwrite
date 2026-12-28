use appwrite_core::Result;
use appwrite_core::platform::Context;
use utopia_validators::object::Range;

pub mod findings;
pub mod reviews;

/// The `pullNumber` parameter.
pub(crate) fn pull_number(context: &Context) -> Result<i64> {
    let value = context.required("pullNumber", &Range::new(1, i64::MAX))?;
    Ok(Range::value(&value).unwrap_or_default())
}
