use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use utopia_client::adapter::{BoxFuture, ChunkSink, ResponseHook, TransportConfig};
use utopia_client::{Adapter as HttpAdapter, Bytes, HeaderMap, Request, Response, SendError, StatusCode};

#[derive(Clone)]
pub struct RecordedRequest {
    pub method: String,
    pub uri: String,
    pub headers: HeaderMap,
    pub body: String,
}

type MockResponse = Result<Response<Bytes>, SendError>;

#[derive(Clone)]
pub struct MockClient {
    recorded: Arc<Mutex<Vec<RecordedRequest>>>,
    responses: Arc<Mutex<VecDeque<MockResponse>>>,
}

impl MockClient {
    pub fn new(responses: Vec<MockResponse>) -> Self {
        Self { recorded: Arc::new(Mutex::new(Vec::new())), responses: Arc::new(Mutex::new(responses.into())) }
    }

    pub fn json(status: u16, body: &str) -> MockResponse {
        Ok(Response::builder()
            .status(StatusCode::from_u16(status).unwrap())
            .header("content-type", "application/json")
            .body(Bytes::copy_from_slice(body.as_bytes()))
            .unwrap())
    }

    pub fn requests(&self) -> Vec<RecordedRequest> {
        self.recorded.lock().unwrap().clone()
    }
}

impl HttpAdapter for MockClient {
    fn send(
        &self,
        request: Request<Bytes>,
        timeout: Option<Duration>,
    ) -> BoxFuture<'_, Result<Response<Bytes>, utopia_client::Error>> {
        let reply = self.send_tracked(request, timeout);
        Box::pin(async move { reply.await.map_err(SendError::into_error) })
    }

    fn send_tracked(&self, request: Request<Bytes>, _timeout: Option<Duration>) -> BoxFuture<'_, MockResponse> {
        self.recorded.lock().unwrap().push(RecordedRequest {
            method: request.method().as_str().to_owned(),
            uri: request.uri().to_string(),
            headers: request.headers().clone(),
            body: String::from_utf8_lossy(request.body()).into_owned(),
        });
        let next =
            self.responses.lock().unwrap().pop_front().unwrap_or_else(|| {
                Err(utopia_client::Error::Connection("unexpected request in MockClient".into()).into())
            });
        Box::pin(async move { next })
    }

    fn stream<'a, 'b>(
        &'a self,
        _request: Request<Bytes>,
        _timeout: Option<Duration>,
        _on_response: Option<ResponseHook<'b>>,
        _sink: ChunkSink<'b>,
    ) -> BoxFuture<'b, Result<Response<Bytes>, utopia_client::Error>>
    where
        'a: 'b,
    {
        Box::pin(async { Err(utopia_client::Error::InvalidRequest("streaming unused in tests".into())) })
    }

    fn with_config(&self, _config: TransportConfig) -> Arc<dyn HttpAdapter> {
        Arc::new(self.clone())
    }
}

impl std::fmt::Debug for MockClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MockClient")
    }
}
