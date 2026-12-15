//! Keeps a panic on the Rust side of a handler the engine calls. A panic that unwinds out of an
//! `extern "C"` function aborts the process, which in a Swoole worker ends every coroutine it
//! serves; ext-php-rs runs the methods its macros make under `run_handler`, and the handlers
//! written by hand run under [`guard`] (with [`guarded!`]) or [`guard_engine`].

use std::ffi::c_void;
use std::panic::AssertUnwindSafe;

use crate::classes::engine;

/// Runs a body, a panic thrown as PHP's `Error` (`Rust panic: ...`), under `catch_unwind` only,
/// which costs nothing unless it panics. A bailout (a fatal error in PHP code the body calls)
/// passes through it to the engine; [`guard_engine`] is for the bodies that must clean up first.
#[inline(always)]
pub fn guard(body: impl FnOnce()) {
    if let Err(payload) = std::panic::catch_unwind(AssertUnwindSafe(body)) {
        panicked(payload.as_ref());
    }
}

#[cold]
#[inline(never)]
fn panicked(payload: &(dyn std::any::Any + Send)) {
    let message = payload
        .downcast_ref::<&str>()
        .map(|message| (*message).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "non-string panic payload".to_owned());
    if !engine::has_exception() {
        engine::error(&format!("Rust panic: {message}"));
    }
}

/// Runs a body that calls PHP code under `zend_try` (`run_handler` without its thread-local
/// bookkeeping): a panic thrown as [`guard`] throws it, a bailout passed on to the engine once
/// this frame holds nothing to drop.
pub fn guard_engine<F: FnOnce()>(body: F) {
    struct Frame<F> {
        body: std::mem::ManuallyDrop<F>,
        panic: Option<Box<dyn std::any::Any + Send>>,
    }
    unsafe extern "C" fn trampoline<F: FnOnce()>(frame: *const c_void) -> *const c_void {
        // SAFETY: the frame below, which the engine passes back once.
        let state = unsafe { &mut *frame.cast_mut().cast::<Frame<F>>() };
        // SAFETY: the engine calls the trampoline once for its frame, so the body is taken once.
        let body = unsafe { std::mem::ManuallyDrop::take(&mut state.body) };
        if let Err(payload) = std::panic::catch_unwind(AssertUnwindSafe(body)) {
            state.panic = Some(payload);
        }
        frame
    }
    let mut frame = Frame { body: std::mem::ManuallyDrop::new(body), panic: None };
    let mut done = std::ptr::null_mut();
    // SAFETY: a bailout is passed on once this frame holds nothing to drop; what the body held leaks.
    unsafe {
        if ext_php_rs::ffi::ext_php_rs_zend_try_catch(trampoline::<F>, (&raw mut frame).cast(), &raw mut done) {
            std::mem::forget(frame);
            ext_php_rs::ffi::ext_php_rs_zend_bailout();
        }
    }
    if let Some(payload) = frame.panic {
        panicked(payload.as_ref());
    }
}

/// A method handler, `fn(&mut ExecuteData, &mut Zval)`, as the `extern "C"` function the engine
/// calls: the handler run under [`guard`].
macro_rules! guarded {
    ($handler:expr) => {{
        extern "C" fn guarded(ex: &mut ::ext_php_rs::zend::ExecuteData, retval: &mut ::ext_php_rs::types::Zval) {
            $crate::panic::guard(|| $handler(ex, retval));
        }
        guarded as $crate::classes::leaf::FunctionHandler
    }};
}

pub(crate) use guarded;
