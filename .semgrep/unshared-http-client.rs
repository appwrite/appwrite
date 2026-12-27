// ruleid: rust.appwrite.unshared-http-client
use hyper_util::client::legacy::Client;
// ruleid: rust.appwrite.unshared-http-client
use reqwest::Client as Fetch;
// ok: rust.appwrite.unshared-http-client
use hyper_util::rt::TokioExecutor;
// ok: rust.appwrite.unshared-http-client
use utopia_client::{Client as Shared, PublicInternet};

async fn requests(url: &str) {
    // ruleid: rust.appwrite.unshared-http-client
    let client = hyper_util::client::legacy::Client::builder(Executor).build(https);
    // ruleid: rust.appwrite.unshared-http-client
    let body = reqwest::get(url).await?.text().await?;
    // ruleid: rust.appwrite.unshared-http-client
    let client = reqwest::Client::new();
    // ruleid: rust.appwrite.unshared-http-client
    let body = ureq::get(url).call()?;
    // ruleid: rust.appwrite.unshared-http-client
    let (sender, connection) = hyper::client::conn::http1::handshake(io).await?;
    // ok: rust.appwrite.unshared-http-client
    let response = utopia_client::Client::new().with_destinations(Arc::new(PublicInternet::new())).get(url).send().await?;
}

#[cfg(test)]
mod tests {
    fn upstream() {
        // ok: rust.appwrite.unshared-http-client
        let client = hyper_util::client::legacy::Client::builder(Executor).build(http);
    }
}
