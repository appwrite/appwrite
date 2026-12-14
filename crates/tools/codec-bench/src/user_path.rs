//! `user-path`: what Rust's per-request user load costs from each kind of
//! cache entry, end to end, up to `appwrite_core`'s typed `User`. The
//! Serialization stage 2 proposal moves the user to a Rust-only postcard entry
//! only if it is at least 2× faster than the shared entry.
//!
//! Paths, for users with 1, 5, 32 and 300 sessions:
//! - **shared, cold:** a shared cache entry not yet decoded in this process
//!   (decoded once, uncached), then what `get_document` does with it
//!   (`from_plain_ref`, `Document::from_storage`), then `User::from`. As
//!   igbinary (today) and as the MessagePack codec's entry (after step 3:
//!   deflated from 1 KiB). A real miss also inserts into `decoded.rs`, which
//!   is not counted, so cold is slightly *understated*.
//! - **shared, warm:** the same payload read again, through the real
//!   memoised codecs (`Igbinary::decode` / `MessagePack::decode`, a
//!   `decoded.rs` hit: hash and byte comparison), then the `Document` the
//!   database's built-document memo keeps, cloned, then `User::from`. The
//!   memo's own lookup (a mutex, a map get, a pointer check) is crate-private
//!   and not counted, so warm is slightly *understated*. `(clone)` is the
//!   clone alone.
//! - **warm + memo:** the warm path through `documents::typed_user`, the
//!   typed user kept for the same kept copy: the `decoded.rs` hit, the clone,
//!   then the memo's lookup (a mutex, a map get, a pointer check) and a clone
//!   of the kept `User` instead of `User::from`. Users with more sessions than
//!   the memo keeps (32) are typed every time, so theirs is the warm path plus
//!   the memo's check.
//! - **native:** a `utopia_cache::Native` entry (header, time, postcard)
//!   decoded straight into a typed user. The struct is this bench's
//!   `typed::User`, a stand-in: core's `User` has no serde yet (stage 2 PR 2),
//!   so its timestamps are text here, not parsed.
//!
//! The session lookup that follows a load is not counted on either side.

use std::hint::black_box;

use appwrite_core::database::documents::{User, typed_user};
use php_std::igbinary;
use php_std::json::{self, Flags};
use php_std::types::{Array, Value};
use utopia_cache::{Codec, Igbinary, MessagePack, Native};
use utopia_database::Document;

use crate::{best, document, key, session, typed, with_document};

/// `get_document`'s work on a cached copy, then the typed view: what
/// `documents::load_user` returns.
fn user_of(entry: &Value) -> User {
    let utopia_database::Value::Array(plain) =
        utopia_database::value::from_plain_ref(&Value::Array(document(entry).clone()))
    else {
        unreachable!("a document")
    };
    User::from(&Document::from_storage(plain).expect("document"))
}

/// The bench's typed user of a cached document (`prefs` and `hashOptions` as JSON text).
fn typed_of(doc: &Array) -> typed::User {
    let text = json::encode(&Value::Array(doc.clone()), Flags::NONE, 512).unwrap();
    let mut raw: serde_json::Value = serde_json::from_str(&text).unwrap();
    for free in ["prefs", "hashOptions"] {
        raw[free] = serde_json::Value::String(raw[free].to_string());
    }
    serde_json::from_value(raw).expect("typed user")
}

pub fn run(base: &Value, iterations: u32) {
    println!(
        "{:>8} {:>9} {:>9} {:>9}   {:>12} {:>12} {:>12} {:>12} {:>10} {:>12} {:>12}   {:>9} {:>9} {:>9} {:>11}",
        "sessions",
        "igb B",
        "mp+z B",
        "native B",
        "cold igb ns",
        "cold mp+z ns",
        "warm igb ns",
        "warm mp+z ns",
        "(clone ns)",
        "memo ns",
        "native ns",
        "igb/nat",
        "mp+z/nat",
        "warm/nat",
        "memo saves"
    );
    // `warm/nat` is the faster warm path (the one a reader would meet) over native.
    let now = 1_700_000_000;
    for sessions in [1usize, 5, 32, 300] {
        let mut doc = document(base).clone();
        doc.set(key("sessions"), Value::Array(Array::from_list((0..sessions).map(|n| session(&doc, n)).collect())));
        let entry = with_document(base, Value::Array(doc.clone()));

        let igb = bytes::Bytes::from(igbinary::serialize(&entry));
        let mpz = MessagePack.encode(&entry).unwrap();
        assert!(MessagePack.decode_uncached(&mpz).unwrap() == entry, "{sessions}: msgpack");
        let typed = typed_of(&doc);
        let native = Native.encode(&typed, now).unwrap();
        assert_eq!(Native.decode::<typed::User>(&native, 60, now).as_ref(), Some(&typed));

        // Every path yields the same user.
        let reference = user_of(&entry);
        assert_eq!(reference.id, typed.id);
        assert_eq!(user_of(&igbinary::unserialize(&igb).unwrap()).id, reference.id);
        assert_eq!(typed.sessions.len(), sessions);

        let cold_igb = best(iterations, || {
            black_box(user_of(&igbinary::unserialize(black_box(&igb)).unwrap()));
        });
        let cold_mpz = best(iterations, || {
            black_box(user_of(&MessagePack.decode_uncached(black_box(&mpz)).unwrap()));
        });
        let built = {
            let utopia_database::Value::Array(plain) =
                utopia_database::value::from_plain_ref(&Value::Array(document(&entry).clone()))
            else {
                unreachable!()
            };
            Document::from_storage(plain).unwrap()
        };
        // Fill `decoded.rs` once, so every timed read below is a hit.
        assert!(Igbinary.decode(&igb).unwrap() == entry && MessagePack.decode(&mpz).unwrap() == entry);
        let warm_igb = best(iterations, || {
            black_box(Igbinary.decode(black_box(&igb)).unwrap());
            black_box(User::from(&black_box(&built).clone()));
        });
        let warm_mpz = best(iterations, || {
            black_box(MessagePack.decode(black_box(&mpz)).unwrap());
            black_box(User::from(&black_box(&built).clone()));
        });
        let warm = warm_igb.min(warm_mpz);
        let clone = best(iterations, || {
            black_box(black_box(&built).clone());
        });
        // `built` stays alive, as the database's memo keeps it: its clones are the kept copy.
        assert_eq!(typed_user(&built.clone()).id, reference.id);
        let memo = best(iterations, || {
            black_box(MessagePack.decode(black_box(&mpz)).unwrap());
            black_box(typed_user(&black_box(&built).clone()));
        });
        let nat = best(iterations, || {
            black_box(Native.decode::<typed::User>(black_box(&native), 60, now).unwrap());
        });
        println!(
            "{sessions:>8} {:>9} {:>9} {:>9}   {cold_igb:>12.0} {cold_mpz:>12.0} {warm_igb:>12.0} {warm_mpz:>12.0} {clone:>10.0} {memo:>12.0} {nat:>12.0}   {:>8.1}x {:>8.1}x {:>8.1}x {:>8.0} ns",
            igb.len(),
            mpz.len(),
            native.len(),
            cold_igb / nat,
            cold_mpz / nat,
            warm / nat,
            warm_mpz - memo
        );
    }
}
