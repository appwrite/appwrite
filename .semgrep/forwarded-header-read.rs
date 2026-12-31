fn reads(context: &mut Context, request: &Request) {
    // ruleid: rust.appwrite.forwarded-header-read
    let ip = request.header_line("x-forwarded-for");
    // ruleid: rust.appwrite.forwarded-header-read
    let ip = context.request.header("CF-Connecting-IP").unwrap_or_default();
    // ruleid: rust.appwrite.forwarded-header-read
    let ip = context.request.header_line_or("x-real-ip", "");
    // ruleid: rust.appwrite.forwarded-header-read
    let ip = context.request.header_or_empty("x-forwarded-ip");
    // ruleid: rust.appwrite.forwarded-header-read
    let ip = request.headers().get("true-client-ip").and_then(|value| value.to_str().ok());
    // ruleid: rust.appwrite.forwarded-header-read
    let host = &request.headers()["x-forwarded-host"];
    // ruleid: rust.appwrite.forwarded-header-read
    let ip = request.headers().get(HeaderName::from_static("x-forwarded-for"));

    // ok: rust.appwrite.forwarded-header-read
    let ip = context.ip();
    // ok: rust.appwrite.forwarded-header-read
    let ip = context.client_ip();
    // ok: rust.appwrite.forwarded-header-read
    let host = context.forwarded("x-forwarded-host");
    // ok: rust.appwrite.forwarded-header-read
    let agent = request.header_line("x-forwarded-user-agent");
    // ok: rust.appwrite.forwarded-header-read
    let forwarded = builder.header("x-forwarded-for", chain);
}

fn relays(request: &Request, mut forwarded: Builder) -> Builder {
    // ok: rust.appwrite.forwarded-header-read
    let client = request.header_line("x-forwarded-for");
    let socket = request.remote_addr().map(|address| address.to_string());
    let chain = match (client, socket) {
        (Some(client), Some(socket)) => Some(format!("{client}, {socket}")),
        (client, socket) => client.or(socket),
    };
    if let Some(chain) = chain {
        forwarded = forwarded.header("x-forwarded-for", header_value(&chain)?);
    }
    forwarded
}

fn relays_unchanged(request: &Request, mut forwarded: Builder) -> Builder {
    // ruleid: rust.appwrite.forwarded-header-read
    let client = request.header_line("x-forwarded-for");
    let socket = request.remote_addr().map(|address| address.to_string());
    let chain = client;
    if let Some(chain) = chain {
        forwarded = forwarded.header("x-forwarded-for", header_value(&chain)?);
    }
    forwarded
}

fn trusts(request: &Request) -> Option<String> {
    // ruleid: rust.appwrite.forwarded-header-read
    let client = request.header_line("x-forwarded-for");
    let socket = request.remote_addr().map(|address| address.to_string());
    client.or(socket)
}

#[cfg(test)]
mod tests {
    fn relays() {
        // ok: rust.appwrite.forwarded-header-read
        assert_eq!(request.header("x-forwarded-for"), Some("203.0.113.9"));
    }
}
