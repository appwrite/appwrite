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
            return response.map(|body| {
                let mut job = Some(job);
                body.map_frame(move |frame| {
                    if let Some(job) = job.take() {
                        self.0.get_or_init(Mutex::default).lock().unwrap_or_else(|e| e.into_inner()).push(job);
                    }
                    frame
                })
                .boxed()
            });
        }
        response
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
