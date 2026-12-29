//! A buffered response is one data frame. Handing that frame to hyper is
//! too early: the socket can still be backpressured or fail. Arm the work
//! on that frame and release it only after the transport flush succeeds.

use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Poll};

use futures_util::future::BoxFuture;
use http_body_util::BodyExt;
use hyper::rt::{Read, ReadBufCursor, Write};

use crate::response::Body;

#[derive(Clone)]
pub(crate) struct AfterSend(Arc<Mutex<Option<BoxFuture<'static, ()>>>>);

impl crate::Response {
    /// Schedule best-effort work after the server flushes a successful,
    /// buffered response with a body. Replaces any previously scheduled work.
    /// No work runs on a failed send or for an in-process service call.
    pub fn after_send(&mut self, work: impl Future<Output = ()> + Send + 'static) {
        self.extensions_mut().insert(AfterSend(Arc::new(Mutex::new(Some(Box::pin(work))))));
    }
}

#[derive(Default, Clone)]
pub(super) struct Pending(Arc<OnceLock<Mutex<Vec<AfterSend>>>>);

impl Pending {
    pub(super) fn arm(self, mut response: http::Response<Body>) -> http::Response<Body> {
        if response.status().is_success()
            && let Some(job) = response.extensions_mut().remove::<AfterSend>()
        {
            return response.map(|body| Armed { body, job: Some(job), pending: self }.boxed());
        }
        response
    }
}

/// A body that hands its job over with its first frame and keeps its size, so the answer still
/// carries a `Content-Length`.
struct Armed {
    body: Body,
    job: Option<AfterSend>,
    pending: Pending,
}

impl hyper::body::Body for Armed {
    type Data = <Body as hyper::body::Body>::Data;
    type Error = <Body as hyper::body::Body>::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<hyper::body::Frame<Self::Data>, Self::Error>>> {
        let this = self.get_mut();
        let frame = Pin::new(&mut this.body).poll_frame(cx);
        if matches!(frame, Poll::Ready(Some(Ok(_))))
            && let Some(job) = this.job.take()
        {
            this.pending.0.get_or_init(Mutex::default).lock().unwrap_or_else(|e| e.into_inner()).push(job);
        }
        frame
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> hyper::body::SizeHint {
        self.body.size_hint()
    }
}

pub(super) struct Flush<T>(pub T, pub Pending);

impl<T: Read + Unpin> Read for Flush<T> {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: ReadBufCursor<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().0).poll_read(cx, buf)
    }
}

impl<T: Write + Unpin> Write for Flush<T> {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().0).poll_write(cx, buf)
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().0).poll_write_vectored(cx, bufs)
    }

    fn is_write_vectored(&self) -> bool {
        self.0.is_write_vectored()
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().0).poll_shutdown(cx)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let result = Pin::new(&mut this.0).poll_flush(cx);
        if result.is_ready()
            && let Some(jobs) = this.1.0.get()
        {
            for job in jobs.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
                if let Some(work) = job.0.lock().unwrap_or_else(|e| e.into_inner()).take()
                    && matches!(result, Poll::Ready(Ok(())))
                {
                    utopia_async::spawn(work);
                }
            }
        }
        result
    }
}
