fn main() -> std::process::ExitCode {
    appwrite_jobs::main(std::sync::Arc::new(appwrite_jobs::DefaultHooks), async |_| {
        Ok(appwrite_jobs::effects::Community)
    })
}
