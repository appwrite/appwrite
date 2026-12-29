async fn disables(context: &mut ActionContext<'_>) -> Result<Response> {
    // ruleid: rust.appwrite.authorization-bypass
    context.authorization.set_status(false);
    // ruleid: rust.appwrite.authorization-bypass
    context.authorization().disable();
    // ruleid: rust.appwrite.authorization-bypass
    let db = context.state.databases.project(&context.project, Databases::unchecked())?;
    // ruleid: rust.appwrite.authorization-bypass
    db.set_authorization(appwrite_core::database::Databases::unchecked());
    // ok: rust.appwrite.authorization-bypass
    context.authorization.set_status(true);
    // ok: rust.appwrite.authorization-bypass
    response.set_status(StatusCode::CREATED);
}

async fn loads(context: &mut ActionContext<'_>, db: &Database) -> Result<Response> {
    // ruleid: rust.appwrite.authorization-bypass
    let file = db.authorization().skip(db.get_document("files", &file_id, Vec::new(), false)).await?;
    // ruleid: rust.appwrite.authorization-bypass
    let files = unchecked.skip(db.find("files", queries, PermissionType::Read)).await?;
    // ruleid: rust.appwrite.authorization-bypass
    let transaction = db.authorization().skip(db.silent(db.find_one("transactions", queries))).await?;
    // ok: rust.appwrite.authorization-bypass
    let user = db.authorization().skip(db.get_document("users", &user_id, Vec::new(), true)).await?;
    // ok: rust.appwrite.authorization-bypass
    let rows = db.authorization().skip(db.find(&collection, queries, PermissionType::Read)).await?;
    // ok: rust.appwrite.authorization-bypass
    let file = db.get_document("files", &file_id, Vec::new(), false).await?;
    // ok: rust.appwrite.authorization-bypass
    let created = db.authorization().skip(db.create_document("transactions", transaction)).await?;
}

async fn gated(context: &mut ActionContext<'_>, db: &Database) -> Result<Response> {
    let file = if context.is_key() || context.is_privileged() {
        // ok: rust.appwrite.authorization-bypass
        db.authorization().skip(db.get_document("files", &file_id, Vec::new(), false)).await?
    } else {
        db.get_document("files", &file_id, Vec::new(), false).await?
    };
    let file = if context.is_key() {
        // ok: rust.appwrite.authorization-bypass
        let file = db.authorization().skip(db.get_document("files", &file_id, Vec::new(), false)).await?;
        file
    } else {
        // ruleid: rust.appwrite.authorization-bypass
        db.authorization().skip(db.find_one("files", queries)).await?
    };
    if context.is_privileged() {
        load(context).await?;
    } else {
        // ruleid: rust.appwrite.authorization-bypass
        let files = db.authorization().skip(db.find("files", queries, PermissionType::Read)).await?;
    }
    if !context.is_key() {
        // ruleid: rust.appwrite.authorization-bypass
        db.authorization().skip(db.get_document("files", &file_id, Vec::new(), false)).await?;
    }
}

#[cfg(test)]
mod tests {
    async fn seeds(db: &Database) {
        // ok: rust.appwrite.authorization-bypass
        db.authorization().disable();
    }
}
