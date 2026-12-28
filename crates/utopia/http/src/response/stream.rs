use bytes::Bytes;

use crate::response::{Aborted, Body};

/// Where a streamed response goes as it is sent (the server's connection).
#[derive(Debug)]
pub(crate) struct Stream {
    pub head: Option<utopia_async::sync::oneshot::Sender<http::Response<Body>>>,
    pub body: Option<utopia_async::sync::mpsc::UnboundedSender<Result<Bytes, Aborted>>>,
}

impl Stream {
    /// Only a response that writes chunks needs a queue. The receiver travels
    /// with the response head so dropping the connection closes the queue.
    pub(super) fn chunks(&mut self) -> Body {
        let (tx, body_rx) = utopia_async::sync::mpsc::unbounded_channel::<Result<Bytes, Aborted>>();
        self.body = Some(tx);
        let frames = futures_util::stream::unfold(body_rx, |mut rx| async move {
            let chunk = rx.recv().await?;
            if chunk.is_err() {
                // Pending once, so hyper flushes the chunks already written
                // before the error closes the connection.
                utopia_async::task::yield_now().await;
            }
            Some((chunk.map(hyper::body::Frame::data), rx))
        });
        http_body_util::BodyExt::boxed(http_body_util::StreamBody::new(frames))
    }
}
