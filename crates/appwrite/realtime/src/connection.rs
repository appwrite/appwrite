//! One client's connection, from the greeting to its close.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio_websockets::{CloseCode, Error, Limits, Message, ServerBuilder, WebSocketStream};

use utopia_span::Span;

use crate::drain::Membership;
use crate::message;
use crate::open::{Opened, Refusal};

/// The largest message a client may send (PHP: `setPackageMaxLength(64000)`).
const LARGEST_MESSAGE: usize = 64_000;
/// A client that sends nothing for this long is dropped (Swoole's `heartbeat_idle_time`).
const SILENCE: Duration = Duration::from_secs(120);
/// How long a frame may take to be written before the connection is given up.
const WRITE: Duration = Duration::from_secs(1);
/// How long a client's remaining bytes are discarded after a close frame, before its socket is closed.
const LINGER: Duration = Duration::from_secs(1);

/// Serves the connection on `stream` until either side ends it. `opening` decides whether it is
/// let in; `membership` is its place among the open connections, held until it ends.
pub(crate) async fn serve<S: AsyncRead + AsyncWrite + Unpin>(
    stream: S,
    membership: Membership,
    opening: impl Future<Output = Result<Opened, Refusal>>,
) {
    let limits = Limits::default().max_payload_len(Some(LARGEST_MESSAGE));
    let mut socket = ServerBuilder::new().limits(limits).serve(stream);
    let span = Span::new("realtime.open");
    let opened = match opening.await {
        Ok(opened) => opened,
        Err(refusal) => {
            span.set("realtime.success", false).set("realtime.response_code", i64::from(refusal.code)).finish();
            let frame = message::error(refusal.code, &refusal.message);
            if send(&mut socket, Message::text(frame)).await {
                let ended = match refusal.close() {
                    Some(code) => send(&mut socket, Message::close(Some(code), "")).await,
                    // The client still reads the frame: only the writing side ends here.
                    None => matches!(tokio::time::timeout(WRITE, socket.get_mut().shutdown()).await, Ok(Ok(()))),
                };
                if ended {
                    linger(&mut socket).await;
                }
            }
            return;
        }
    };
    span.set("realtime.success", true)
        .set("project.id", opened.project.as_str())
        .set("realtime.subscription_count", opened.subscriptions.len() as i64)
        .finish();
    membership.place(&opened.project);
    if send(&mut socket, Message::text(opened.greeting)).await {
        loop {
            tokio::select! {
                biased;
                () = membership.closing() => {
                    if send(&mut socket, Message::close(Some(CloseCode::GOING_AWAY), "")).await {
                        linger(&mut socket).await;
                    }
                    break;
                }
                received = tokio::time::timeout(SILENCE, socket.next()) => match received {
                    Ok(Some(Ok(received))) if received.is_text() || received.is_binary() => {
                        let answer = message::answer(received.as_payload());
                        if !send(&mut socket, Message::text(answer)).await {
                            break;
                        }
                    }
                    // The socket has queued its answer to the client's close frame.
                    Ok(Some(Ok(received))) if received.is_close() => {
                        let _ = tokio::time::timeout(WRITE, socket.flush()).await;
                        break;
                    }
                    // A ping or a pong: the socket answers a ping by itself.
                    Ok(Some(Ok(_))) => {}
                    // The socket has queued its own close frame: 1009 for a message over the
                    // limit, 1002 for a frame that breaks the protocol.
                    Ok(Some(Err(Error::PayloadTooLong { .. } | Error::Protocol(_)))) => {
                        refuse(&mut socket).await;
                        break;
                    }
                    Ok(Some(Err(_)) | None) | Err(_) => break,
                },
            }
        }
    }
}

/// Writes the close frame the socket queued, then [`linger`]s.
async fn refuse<S: AsyncRead + AsyncWrite + Unpin>(socket: &mut WebSocketStream<S>) {
    if matches!(tokio::time::timeout(WRITE, socket.flush()).await, Ok(Ok(()))) {
        linger(socket).await;
    }
}

/// Discards what the client still sends after a close frame, until it closes or for a moment:
/// closing a socket with unread bytes resets it, and the client would not see the frame.
async fn linger<S: AsyncRead + AsyncWrite + Unpin>(socket: &mut WebSocketStream<S>) {
    let mut discarded = [0; 4096];
    let stream = socket.get_mut();
    let _ = tokio::time::timeout(LINGER, async {
        while matches!(stream.read(&mut discarded).await, Ok(read) if read > 0) {}
    })
    .await;
}

/// Writes `message`; false when the client did not take it in time.
async fn send<S: AsyncRead + AsyncWrite + Unpin>(socket: &mut WebSocketStream<S>, message: Message) -> bool {
    matches!(tokio::time::timeout(WRITE, socket.send(message)).await, Ok(Ok(())))
}
