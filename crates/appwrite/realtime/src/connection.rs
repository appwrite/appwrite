//! One client's connection, from the greeting to its close.

use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::time::Instant;
use tokio_websockets::{CloseCode, Error, Limits, Message, ServerBuilder, WebSocketStream};

use appwrite_core::platform::State;
use utopia_span::Span;

use crate::access::expired;
use crate::drain::Membership;
use crate::index::{Index, Permission};
use crate::open::{Opened, Refusal};
use crate::outbox::{Frame, Outbox};
use crate::{limit, message};

/// The largest message a client may send (PHP: `setPackageMaxLength(64000)`).
const LARGEST_MESSAGE: usize = 64_000;
/// A client that sends nothing for this long is dropped (Swoole's `heartbeat_idle_time`).
const SILENCE: Duration = Duration::from_secs(120);
/// How long a refusal or a close frame may take to be written before the connection is given up.
const WRITE: Duration = Duration::from_secs(1);
/// The most pings a client may send while it takes none of the answers.
const PINGS: usize = 64;
/// The close code of a client that does not read its frames fast enough.
const TRY_AGAIN_LATER: u16 = 1013;
/// How long a client's remaining bytes are discarded after a close frame, before its socket is closed.
const LINGER: Duration = Duration::from_secs(1);

/// Serves the connection on `stream` until either side ends it. `opening` decides whether it is
/// let in; `membership` is its place among the open connections, held until it ends.
pub(crate) async fn serve<S: AsyncRead + AsyncWrite + Unpin>(
    stream: S,
    membership: Membership,
    index: &Arc<Index>,
    state: &State,
    opening: impl Future<Output = Result<Opened, Refusal>>,
) {
    let limits = Limits::default().max_payload_len(Some(LARGEST_MESSAGE));
    let mut socket = ServerBuilder::new().limits(limits).serve(stream);
    let span = Span::new("realtime.open");
    let revision = index.revision();
    let mut opened = match opening.await {
        Ok(opened) => opened,
        Err(refusal) => {
            span.set("realtime.success", false).set("realtime.response_code", i64::from(refusal.code)).finish();
            reject(&mut socket, refusal).await;
            return;
        }
    };
    span.set("realtime.success", true)
        .set("project.id", opened.project.as_str())
        .set("realtime.subscription_count", opened.subscriptions.len() as i64)
        .finish();
    membership.place(&opened.project);
    // The greeting is queued before the index knows the connection, so no event overtakes it.
    let outbox = Arc::new(Outbox::default());
    let _ = outbox.push(Frame::whole(std::mem::take(&mut opened.greeting)));
    let mut listening = index.enter(membership.id(), &opened, outbox.clone(), revision);
    if listening.overlap {
        listening.refresh(state).await;
    }
    let permission = listening.permission.clone();
    let messages = limit::messages(state, &opened.project, membership.id());
    let mut writing = Writing::default();
    let mut silent = Instant::now() + SILENCE;
    loop {
        tokio::select! {
            biased;
            () = membership.closing() => {
                // A connection that is stopped before its first run is still greeted.
                let greeting = match (writing.begun, writing.next.take()) {
                    (true, _) => None,
                    (false, Some(taken)) => Some(taken),
                    (false, None) => outbox.next(true).await.ok(),
                };
                let greeted = match greeting {
                    Some(greeting) => send(&mut socket, Message::text(greeting.text())).await,
                    None => true,
                };
                if greeted {
                    close(&mut socket, CloseCode::GOING_AWAY).await;
                }
                break;
            }
            _ = listening.permission.changed() => {
                let last = match &*permission.borrow() {
                    Permission::Closed(last) => last.clone(),
                    _ => continue,
                };
                // Only PHP's matching revocation event can precede this refusal.
                // A slow socket can reach its deadline while it waits for room.
                if writing.begun && let Some((frame, deadline)) = last {
                    let _ = tokio::time::timeout(WRITE, async {
                        std::future::poll_fn(|cx| socket.poll_ready_unpin(cx)).await?;
                        if !expired(deadline) {
                            socket.start_send_unpin(Message::text(frame.text()))?;
                            socket.flush().await?;
                        }
                        Ok::<_, Error>(())
                    }).await;
                }
                unauthorized(&mut socket).await;
                break;
            }
            next = outbox.next(writing.next.is_none()) => match next {
                Ok(frame) => writing.next = Some(frame),
                Err(overflow) => {
                    tracing::debug!(
                        project = opened.project,
                        reason = "slow_client",
                        bound = overflow.name(),
                        "connection closed"
                    );
                    if let Ok(code) = CloseCode::try_from(TRY_AGAIN_LATER) {
                        close(&mut socket, code).await;
                    }
                    break;
                }
            },
            step = writing.step(&mut socket, &permission) => match step {
                Step::Written => {}
                Step::Expired => {
                    listening.refresh(state).await;
                }
                Step::Received(Some(Ok(received))) => {
                    silent = Instant::now() + SILENCE;
                    if received.is_text() || received.is_binary() {
                        if let Some(limit) = &messages {
                            // Count each complete application message once, before parsing it.
                            // A pending Redis call must not hold up shutdown or revocation.
                            let mut access = permission.clone();
                            let limited = tokio::select! {
                                biased;
                                () = membership.closing() => {
                                    close(&mut socket, CloseCode::GOING_AWAY).await;
                                    return;
                                }
                                () = async { drop(access.wait_for(|p| matches!(p, Permission::Closed(_))).await); } => continue,
                                decision = async {
                                    let limited = limit::exceeded(limit).await;
                                    listening.current(state, || {
                                        !limited && message::replacing(&received)
                                    }).await.then_some(limited)
                                } => match decision {
                                    Some(limited) => limited,
                                    None => continue,
                                },
                            };
                            if limited {
                                drop(listening);
                                drop(opened);
                                let refusal = Refusal { code: TRY_AGAIN_LATER, message: "Too many messages.".to_owned() };
                                reject(&mut socket, refusal).await;
                                return;
                            }
                        }
                        let response = match message::answer(received.as_payload(), state, &mut opened, &listening).await {
                            Ok(message::Answer::Send(text)) => text,
                            Ok(message::Answer::Queued) => continue,
                            Ok(message::Answer::Authenticated) => {
                                // This frame had already left the previous owner's outbox.
                                writing.next = None;
                                writing.tried_replacement = false;
                                continue;
                            }
                            Err(refusal) if matches!(refusal.code, 1008 | TRY_AGAIN_LATER) => {
                                // No more events can reach this socket. Release the owner's
                                // place before waiting for the peer to finish closing.
                                drop(listening);
                                drop(opened);
                                reject(&mut socket, refusal).await;
                                return;
                            }
                            Err(refusal) => message::error(refusal.code, &refusal.message),
                        };
                        let _ = outbox.push(Frame::whole(response));
                    } else if received.is_close() {
                        // The socket has queued its answer to the client's close frame.
                        let _ = tokio::time::timeout(WRITE, socket.flush()).await;
                        break;
                    }
                    // The socket answers a ping by itself, with a pong it queues beside the
                    // outbox. A client that takes none of them may not make it queue more.
                    else if received.is_ping() && writing.pinged() > PINGS {
                        tracing::debug!(project = opened.project, reason = "slow_client", bound = "pings", "connection closed");
                        break;
                    }
                }
                // The socket has queued its own close frame: 1009 for a message over the
                // limit, 1002 for a frame that breaks the protocol.
                Step::Received(Some(Err(Error::PayloadTooLong { .. } | Error::Protocol(_)))) => {
                    refuse(&mut socket).await;
                    break;
                }
                Step::Received(Some(Err(_)) | None) | Step::Broken => break,
            },
            () = tokio::time::sleep_until(silent) => break,
        }
    }
}

enum Step {
    /// The next frame was handed to the socket.
    Written,
    Received(Option<Result<Message, Error>>),
    Expired,
    Broken,
}

/// What the connection is writing. Reading goes on beside it, so a client that is slow to
/// take a frame is still heard.
#[derive(Default)]
struct Writing {
    /// Kept as it was queued until the socket takes it: its text is this connection's own copy.
    next: Option<Frame>,
    /// A message read at expiry that needs the existing session to be renewed.
    deferred: Option<Message>,
    /// Give an already readable replacement one chance before refreshing the old grant.
    tried_replacement: bool,
    /// Whether the socket holds bytes it has not written out.
    unflushed: bool,
    /// Whether a frame was handed to the socket yet.
    begun: bool,
    /// The pings answered since the socket last wrote everything out.
    pings: usize,
}

impl Writing {
    /// Notes a ping, whose answer the socket now holds. The number it holds unwritten.
    fn pinged(&mut self) -> usize {
        self.unflushed = true;
        self.pings += 1;
        self.pings
    }

    /// Writes as far as the client takes it, until a frame was handed over or one arrived.
    async fn step<S: AsyncRead + AsyncWrite + Unpin>(
        &mut self,
        socket: &mut WebSocketStream<S>,
        permission: &tokio::sync::watch::Receiver<Permission>,
    ) -> Step {
        std::future::poll_fn(|context| {
            if self.deferred.is_some() {
                let access = permission.borrow();
                let Permission::Active(grant) = &*access else { return Poll::Pending };
                if expired(grant.deadline) {
                    return Poll::Ready(Step::Expired);
                }
                return Poll::Ready(Step::Received(self.deferred.take().map(Ok)));
            }
            if self.next.is_some() {
                match socket.poll_ready_unpin(context) {
                    Poll::Ready(Ok(())) => {
                        // Hold the read guard through start_send so a role change cannot
                        // slip between the last check and handing the frame to the socket.
                        let access = permission.borrow();
                        let Permission::Active(grant) = &*access else { return Poll::Pending };
                        if self.begun {
                            if expired(grant.deadline) {
                                drop(access);
                                if !self.tried_replacement {
                                    match socket.poll_next_unpin(context) {
                                        Poll::Ready(Some(Ok(received))) => {
                                            if message::replacing(&received) {
                                                self.tried_replacement = true;
                                                return Poll::Ready(Step::Received(Some(Ok(received))));
                                            }
                                            self.deferred = Some(received);
                                        }
                                        Poll::Ready(other) => return Poll::Ready(Step::Received(other)),
                                        Poll::Pending => {}
                                    }
                                }
                                return Poll::Ready(Step::Expired);
                            }
                            self.tried_replacement = false;
                            if self.next.as_ref().is_some_and(|frame| !frame.readable(&grant.roles)) {
                                self.next = None;
                                return Poll::Ready(Step::Written);
                            }
                        }
                        let sent = self
                            .next
                            .take()
                            .is_none_or(|next| socket.start_send_unpin(Message::text(next.text())).is_ok());
                        self.unflushed = true;
                        self.begun = true;
                        if !sent {
                            return Poll::Ready(Step::Broken);
                        }
                        // Looked at after every frame, so a ping or a close is heard during a long run of events.
                        return match socket.poll_next_unpin(context) {
                            Poll::Ready(received) => Poll::Ready(Step::Received(received)),
                            Poll::Pending => Poll::Ready(Step::Written),
                        };
                    }
                    Poll::Ready(Err(_)) => return Poll::Ready(Step::Broken),
                    Poll::Pending => {}
                }
            } else if self.unflushed {
                match socket.poll_flush_unpin(context) {
                    Poll::Ready(Ok(())) => {
                        self.unflushed = false;
                        self.pings = 0;
                    }
                    Poll::Ready(Err(_)) => return Poll::Ready(Step::Broken),
                    Poll::Pending => {}
                }
            }
            socket.poll_next_unpin(context).map(Step::Received)
        })
        .await
    }
}

/// A 401 is an application error, not a WebSocket close code.
async fn unauthorized<S: AsyncRead + AsyncWrite + Unpin>(socket: &mut WebSocketStream<S>) {
    let error = appwrite_core::ErrorType::UserUnauthorized;
    reject(socket, Refusal { code: error.code(), message: error.description().to_owned() }).await;
}

async fn reject<S: AsyncRead + AsyncWrite + Unpin>(socket: &mut WebSocketStream<S>, refusal: Refusal) {
    let frame = message::error(refusal.code, &refusal.message);
    if send(socket, Message::text(frame)).await {
        let ended = match refusal.close() {
            Some(code) => send(socket, Message::close(Some(code), "")).await,
            // The client still reads the frame: only the writing side ends here.
            None => matches!(tokio::time::timeout(WRITE, socket.get_mut().shutdown()).await, Ok(Ok(()))),
        };
        if ended {
            linger(socket).await;
        }
    }
}

/// Sends a close frame if the client takes it in time, then [`linger`]s.
async fn close<S: AsyncRead + AsyncWrite + Unpin>(socket: &mut WebSocketStream<S>, code: CloseCode) {
    if send(socket, Message::close(Some(code), "")).await {
        linger(socket).await;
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
