use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};
use utopia_client::{
    Adapter, Bytes, Error, Request, Response,
    adapter::{BoxFuture, ChunkSink, ResponseHook, TransportConfig},
};

type Reply = Result<Response<Bytes>, Error>;

#[derive(Clone, Default)]
pub struct Server {
    replies: Arc<Mutex<VecDeque<Reply>>>,
    requests: Arc<Mutex<Vec<Request<Bytes>>>>,
}
impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Server")
    }
}
impl Server {
    pub fn reply(&self, status: u16, body: &str) {
        self.replies
            .lock()
            .unwrap()
            .push_back(Ok(Response::builder().status(status).body(Bytes::copy_from_slice(body.as_bytes())).unwrap()));
    }
    pub fn timeout(&self) {
        self.replies.lock().unwrap().push_back(Err(Error::Timeout("fixture".into())));
    }
    pub fn take(&self) -> Vec<Request<Bytes>> {
        std::mem::take(&mut *self.requests.lock().unwrap())
    }
}
impl Adapter for Server {
    fn send(&self, request: Request<Bytes>, timeout: Option<Duration>) -> BoxFuture<'_, Reply> {
        assert_eq!(timeout, Some(Duration::from_secs(10)));
        self.requests.lock().unwrap().push(request);
        let reply = self.replies.lock().unwrap().pop_front().expect("unexpected request");
        Box::pin(async move { reply })
    }
    fn stream<'a, 'b>(
        &'a self,
        _: Request<Bytes>,
        _: Option<Duration>,
        _: Option<ResponseHook<'b>>,
        _: ChunkSink<'b>,
    ) -> BoxFuture<'b, Reply>
    where
        'a: 'b,
    {
        panic!("unexpected streaming request")
    }
    fn with_config(&self, _: TransportConfig) -> Arc<dyn Adapter> {
        Arc::new(self.clone())
    }
}
