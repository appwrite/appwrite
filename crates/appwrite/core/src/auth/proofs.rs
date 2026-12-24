//! The proofs a request resource hands the account and user actions
//! (`app/init/resources/request.php`: `proofForPassword`, `proofForToken`,
//! `proofForCode`), the token constants they use (`app/init/constants.php`)
//! and the session store a client keeps.

use std::sync::{Arc, LazyLock};

use utopia_async::sync::Semaphore;
use utopia_auth::Hash;
use utopia_auth::hashes::{Argon2, Sha};
use utopia_database::Value;
use utopia_database::value::from_plain;

use crate::{Error, Result};

/// `TOKEN_TYPE_VERIFICATION`.
pub const TOKEN_TYPE_VERIFICATION: i64 = 2;
/// `TOKEN_TYPE_RECOVERY`.
pub const TOKEN_TYPE_RECOVERY: i64 = 3;
/// `TOKEN_TYPE_MAGIC_URL`.
pub const TOKEN_TYPE_MAGIC_URL: i64 = 5;
/// `TOKEN_TYPE_PHONE`.
pub const TOKEN_TYPE_PHONE: i64 = 6;
/// `TOKEN_TYPE_OAUTH2`.
pub const TOKEN_TYPE_OAUTH2: i64 = 7;
/// `TOKEN_TYPE_GENERIC`.
pub const TOKEN_TYPE_GENERIC: i64 = 8;
/// `TOKEN_TYPE_EMAIL` (OTP).
pub const TOKEN_TYPE_EMAIL: i64 = 9;
/// `TOKEN_TYPE_VERIFICATION_OTP`.
pub const TOKEN_TYPE_VERIFICATION_OTP: i64 = 10;
/// `TOKEN_TYPE_RECOVERY_OTP`.
pub const TOKEN_TYPE_RECOVERY_OTP: i64 = 11;
/// `TOKEN_TYPE_PASSKEY`.
pub const TOKEN_TYPE_PASSKEY: i64 = 12;
/// `TOKEN_TYPE_QR`.
pub const TOKEN_TYPE_QR: i64 = 13;

/// `TOKEN_EXPIRATION_LOGIN_LONG`: a year.
pub const TOKEN_EXPIRATION_LOGIN_LONG: i64 = 31_536_000;
/// `TOKEN_EXPIRATION_CONFIRM`: an hour.
pub const TOKEN_EXPIRATION_CONFIRM: i64 = 3600;
/// `TOKEN_EXPIRATION_RECOVERY`: an hour.
pub const TOKEN_EXPIRATION_RECOVERY: i64 = 3600;
/// `TOKEN_EXPIRATION_OTP`: 15 minutes.
pub const TOKEN_EXPIRATION_OTP: i64 = 900;
/// `TOKEN_LENGTH_MAGIC_URL`.
pub const TOKEN_LENGTH_MAGIC_URL: i64 = 64;

/// The name a log gives the hash a user's row names: one of the registered ones, else `other`.
pub fn hash_kind(name: &str) -> &'static str {
    ["argon2", "bcrypt", "scrypt", "scryptMod", "sha", "md5", "phpass"]
        .into_iter()
        .find(|known| *known == name)
        .unwrap_or("other")
}

/// The memory a password hash of [`proof`] needs, in KiB.
const PROOF_MEMORY: u32 = 7168;

/// The largest need, in KiB, of an ordinary hash: scrypt with N = 16384 and r = 8 (16 MiB), and
/// the blocks it keeps beside that.
const ORDINARY_HASH: u32 = 17 * 1024;
/// The memory ordinary hashes share, in KiB.
const ORDINARY_MEMORY: u32 = 128 * 1024;
/// The memory hashes above [`ORDINARY_HASH`] share, in KiB.
const HEAVY_MEMORY: u32 = 256 * 1024;

/// The memory this process hashes passwords in.
static HASHING: LazyLock<HashingMemory> = LazyLock::new(|| HashingMemory::new(ORDINARY_MEMORY, HEAVY_MEMORY));

/// Bounds the memory of the password hashes that run at once. Ordinary and heavy hashes have a
/// budget each, so heavy ones that wait never hold up an ordinary one.
struct HashingMemory {
    ordinary: Budget,
    heavy: Budget,
}

struct Budget {
    /// One permit for each KiB.
    memory: Arc<Semaphore>,
    size: u32,
}

impl Budget {
    fn new(size: u32) -> Self {
        Self { memory: Arc::new(Semaphore::new(size as usize)), size }
    }
}

impl HashingMemory {
    fn new(ordinary: u32, heavy: u32) -> Self {
        Self { ordinary: Budget::new(ordinary), heavy: Budget::new(heavy) }
    }

    /// Runs `work`, which needs `need` KiB, on the blocking pool once its budget has room, in
    /// the order asked. Work that needs more than the whole budget takes all of it.
    async fn run<T: Send + 'static>(&self, need: u32, work: impl FnOnce() -> T + Send + 'static) -> Result<T> {
        let budget = if need <= ORDINARY_HASH { &self.ordinary } else { &self.heavy };
        let share = budget
            .memory
            .clone()
            .acquire_many_owned(need.min(budget.size))
            .await
            .map_err(|e| Error::internal(e.to_string()))?;
        // The work holds the share, not the caller: work that started runs to its end even when
        // the caller is gone.
        utopia_async::spawn_blocking(move || {
            let _share = share;
            work()
        })
        .await
        .map_err(|e| Error::internal(e.to_string()))
    }
}

/// The memory, in KiB, that checking a password against `stored` with `hash` needs. A cost that
/// cannot be read counts as the largest.
fn memory_of(hash: &dyn Hash, stored: &str) -> u32 {
    match hash.name() {
        // These hash the password with their options and compare the result, whatever is stored.
        "scrypt" => {
            let cost = |key: &str| match hash.options().get(key) {
                Some(php_std::Value::Int(cost)) => Some(*cost),
                _ => None,
            };
            cost("costCpu")
                .zip(cost("costMemory"))
                .zip(cost("costParallel"))
                .and_then(|((n, r), p)| scrypt_memory(n, r, p))
                .unwrap_or(u32::MAX)
        }
        "scryptMod" => scrypt_memory(16384, 8, 1).unwrap_or(u32::MAX),
        // The others check an Argon2 hash with the costs it names itself, whatever the options say.
        _ if stored.starts_with("$argon2") => stored
            .split('$')
            .find_map(|field| field.strip_prefix("m="))
            .and_then(|costs| costs.split(',').next())
            .and_then(|memory| memory.parse().ok())
            .unwrap_or(u32::MAX),
        _ => 1024,
    }
}

/// The memory, in KiB, of scrypt with the costs `n`, `r` and `p`; `None` for costs out of range.
fn scrypt_memory(n: i64, r: i64, p: i64) -> Option<u32> {
    let bytes = n.checked_add(p)?.checked_mul(r)?.checked_mul(128)?;
    u32::try_from(u64::try_from(bytes).ok()?.div_ceil(1024)).ok()
}

/// `proofForPassword`'s hash: Argon2id with 7168 KiB, 5 passes and 1 lane.
pub fn proof() -> Box<dyn Hash> {
    let mut argon2 = Argon2::new();
    argon2.set_memory_cost(PROOF_MEMORY.into()).set_time_cost(5).set_threads(1);
    Box::new(argon2)
}

/// `ProofsPassword::createHash($hash, $hashOptions)`: the algorithm and options a user's row names.
pub fn user_hash(kind: &str, options: &serde_json::Value) -> Result<Box<dyn Hash>> {
    let options = match php_std::Value::from_json(options) {
        php_std::Value::Array(options) => options,
        _ => php_std::Array::new(),
    };
    utopia_auth::proofs::Password::create_hash(kind, &options).map_err(|e| Error::internal(e.to_string()))
}

/// `$proofForPassword->hash($password)`, on the blocking pool.
pub async fn hash_password(password: String) -> Result<String> {
    let hashed = HASHING
        .run(PROOF_MEMORY, move || proof().hash(password.as_bytes()))
        .await?
        .map_err(|e| Error::internal(e.to_string()))?;
    String::from_utf8(hashed).map_err(|e| Error::internal(e.to_string()))
}

/// `ProofsPassword::createHash($hash, $hashOptions)->verify($password, $stored)`, on the
/// blocking pool: the stored hash checked with the algorithm and options the user's row names.
pub async fn verify_password(
    kind: String,
    options: serde_json::Value,
    password: String,
    stored: String,
) -> Result<bool> {
    Ok(check_password(kind, options, password, stored).await?.unwrap_or(false))
}

/// [`verify_password`], `None` when the check itself failed: the row's options or costs cannot
/// hash a password.
pub async fn check_password(
    kind: String,
    options: serde_json::Value,
    password: String,
    stored: String,
) -> Result<Option<bool>> {
    let hash = user_hash(&kind, &options)?;
    let need = memory_of(hash.as_ref(), &stored);
    HASHING.run(need, move || hash.verify(password.as_bytes(), stored.as_bytes()).ok()).await
}

/// `!(new PasswordHistory($history, $hash))->isValid($password)`: one of the non-empty `history`
/// hashes verifies `password` under the user's `hash` ([`user_hash`]), one after the other on
/// the blocking pool.
pub async fn in_history(hash: Box<dyn Hash>, password: String, history: Vec<String>) -> Result<bool> {
    let need = history.iter().map(|stored| memory_of(hash.as_ref(), stored)).max().unwrap_or_default();
    let verifies = move || {
        history
            .iter()
            .filter(|h| !h.is_empty())
            .any(|h| hash.verify(password.as_bytes(), h.as_bytes()).unwrap_or(false))
    };
    HASHING.run(need, verifies).await
}

/// `password_needs_rehash($hash, PASSWORD_ARGON2ID, $options)` for [`proof`]'s options: true
/// unless `hash` is an Argon2id hash of version 19 with exactly those costs.
pub fn needs_rehash(hash: &str) -> bool {
    let Some(rest) = hash.strip_prefix("$argon2id$") else { return true };
    let mut fields = rest.split('$');
    let (Some(version), Some(costs)) = (fields.next(), fields.next()) else { return true };
    version != "v=19" || costs != "m=7168,t=5,p=1"
}

/// `$proofForToken->hash($secret)` and `$proofForCode->hash($secret)`: SHA-256, in hex.
pub fn token_hash(secret: &str) -> Result<String> {
    let hashed = Sha::new().hash(secret.as_bytes()).map_err(|e| Error::internal(e.to_string()))?;
    String::from_utf8(hashed).map_err(|e| Error::internal(e.to_string()))
}

/// `$proofForToken->generate()`: a session secret (`new Token()`, 256 hex characters).
pub fn session_secret() -> String {
    utopia_auth::proofs::Token::default().token()
}

/// `$proofForCode->generate()`: a 6-digit code (`new Code()`).
pub fn code() -> String {
    utopia_auth::proofs::Code::default().code()
}

/// `(new Token($length))->generate()`: `length` hex characters.
pub fn token(length: i64) -> Result<String> {
    Ok(utopia_auth::proofs::Token::new(length).map_err(|e| Error::internal(e.to_string()))?.token())
}

/// `(new Phrase())->generate()`: a security phrase for a token mail.
pub fn phrase() -> String {
    utopia_auth::proofs::Phrase::new().phrase()
}

/// The session store a client keeps (`Store` with `id` and `secret`), encoded.
pub fn session_store(id: &str, secret: &str) -> Result<String> {
    let mut store = utopia_auth::Store::new();
    store.set_property(b"id", php_std::Value::from(id)).set_property(b"secret", php_std::Value::from(secret));
    store.encode().map_err(|e| Error::internal(e.to_string()))
}

/// `$hash->getOptions()`, the `hashOptions` attribute.
pub fn hash_options(hash: &dyn Hash) -> Value {
    from_plain(php_std::Value::Array(hash.options().as_array().clone()))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    const HEAVY: u32 = 64 * 1024;

    #[test]
    fn a_hash_needs_the_memory_its_costs_name() {
        let options = |kind: &str, options: serde_json::Value| user_hash(kind, &options).unwrap();
        let argon2 = options("argon2", serde_json::json!({"memory_cost": 1024}));
        for (stored, need) in [
            ("$argon2id$v=19$m=7168,t=5,p=1$c2FsdA$aGFzaA", 7168),
            ("$argon2i$m=65536,t=4,p=1$c2FsdA$aGFzaA", 65536),
            ("$argon2id$v=19$m=many,t=5,p=1$c2FsdA$aGFzaA", u32::MAX),
            ("$argon2id$v=19$m=99999999999,t=5,p=1$c2FsdA$aGFzaA", u32::MAX),
            ("$argon2id$v=19", u32::MAX),
            ("$2y$10$abcdefghijklmnopqrstuv", 1024),
        ] {
            assert_eq!(memory_of(argon2.as_ref(), stored), need, "{stored}");
        }
        let scrypt = |n: serde_json::Value, r: i64, p: i64| {
            let costs = serde_json::json!({"costCpu": n, "costMemory": r, "costParallel": p});
            memory_of(options("scrypt", costs).as_ref(), "")
        };
        assert_eq!(scrypt(8.into(), 14, 1), 16);
        assert_eq!(scrypt(16384.into(), 8, 1), 16 * 1024 + 1);
        assert_eq!(scrypt(65536.into(), 16, 4), 128 * 1024 + 8);
        assert_eq!(scrypt(i64::MAX.into(), 16, 4), u32::MAX);
        assert_eq!(scrypt("16384".into(), 8, 1), u32::MAX);
        let none = serde_json::json!({});
        assert_eq!(memory_of(options("scryptMod", none.clone()).as_ref(), ""), 16 * 1024 + 1);
        assert_eq!(memory_of(options("bcrypt", none.clone()).as_ref(), ""), 1024);
        // The kinds that check a hash by its own text take the costs from it; scrypt's come from
        // the options, whatever is stored.
        let stored = "$argon2id$v=19$m=65536,t=4,p=1$c2FsdA$aGFzaA";
        assert_eq!(memory_of(options("bcrypt", none.clone()).as_ref(), stored), 65536);
        assert_eq!(memory_of(options("phpass", none.clone()).as_ref(), stored), 65536);
        let small = "$argon2id$v=19$m=8,t=1,p=1$c2FsdA$aGFzaA";
        let costs = serde_json::json!({"costCpu": 65536, "costMemory": 16, "costParallel": 1});
        assert_eq!(memory_of(options("scrypt", costs).as_ref(), small), 128 * 1024 + 2);
        assert_eq!(memory_of(options("scryptMod", none).as_ref(), small), 16 * 1024 + 1);
    }

    #[utopia_async::test]
    async fn hashes_that_run_at_once_stay_within_their_budget() {
        let hashing = Arc::new(HashingMemory::new(ORDINARY_MEMORY, HEAVY_MEMORY));
        let (used, most) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
        let mut running = Vec::new();
        for _ in 0..50 {
            let (hashing, used, most) = (hashing.clone(), used.clone(), most.clone());
            running.push(utopia_async::spawn(async move {
                let work = move || {
                    most.fetch_max(used.fetch_add(HEAVY, Ordering::SeqCst) + HEAVY, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(2));
                    used.fetch_sub(HEAVY, Ordering::SeqCst);
                };
                hashing.run(HEAVY, work).await
            }));
        }
        for done in running {
            done.await.unwrap().unwrap();
        }
        let most = most.load(Ordering::SeqCst);
        assert!(most <= HEAVY_MEMORY, "{most} KiB at once");
        assert!(most > HEAVY, "one at a time");
        assert_eq!(hashing.heavy.memory.available_permits(), HEAVY_MEMORY as usize);
    }

    /// Work that says when it started and ends when told to.
    fn held() -> (impl FnOnce() + Send + 'static, mpsc::Receiver<()>, mpsc::Sender<()>) {
        let (starts, started) = mpsc::channel();
        let (end, ends) = mpsc::channel();
        let work = move || {
            starts.send(()).unwrap();
            ends.recv().unwrap();
        };
        (work, started, end)
    }

    async fn wait_for(started: mpsc::Receiver<()>) {
        utopia_async::spawn_blocking(move || started.recv_timeout(Duration::from_secs(10)).unwrap()).await.unwrap();
    }

    #[utopia_async::test]
    async fn an_ordinary_hash_runs_while_heavy_ones_wait() {
        let hashing = Arc::new(HashingMemory::new(ORDINARY_MEMORY, HEAVY_MEMORY));
        let (work, started, end) = held();
        let first = utopia_async::spawn({
            let hashing = hashing.clone();
            async move { hashing.run(HEAVY_MEMORY, work).await }
        });
        wait_for(started).await;
        let second = utopia_async::spawn({
            let hashing = hashing.clone();
            async move { hashing.run(HEAVY, || ()).await }
        });
        let ordinary = hashing.run(PROOF_MEMORY, || "done");
        assert_eq!(utopia_async::time::timeout(Duration::from_secs(10), ordinary).await.unwrap().unwrap(), "done");
        assert!(!second.is_finished());
        end.send(()).unwrap();
        first.await.unwrap().unwrap();
        second.await.unwrap().unwrap();
    }

    #[utopia_async::test]
    async fn a_caller_that_leaves_does_not_free_the_memory_of_a_running_hash() {
        let hashing = Arc::new(HashingMemory::new(ORDINARY_MEMORY, HEAVY_MEMORY));
        let (work, started, end) = held();
        let caller = utopia_async::spawn({
            let hashing = hashing.clone();
            async move { hashing.run(HEAVY_MEMORY, work).await }
        });
        wait_for(started).await;
        caller.abort();
        assert!(caller.await.is_err());
        assert_eq!(hashing.heavy.memory.available_permits(), 0);
        end.send(()).unwrap();
        // Waits for the whole budget, which only the end of the work gives back.
        let next = hashing.run(HEAVY_MEMORY, || ());
        utopia_async::time::timeout(Duration::from_secs(10), next).await.unwrap().unwrap();
    }

    #[utopia_async::test]
    async fn a_hash_above_the_budget_runs_alone() {
        let hashing = Arc::new(HashingMemory::new(ORDINARY_MEMORY, HEAVY_MEMORY));
        let budget = hashing.heavy.memory.clone();
        let free = hashing.run(u32::MAX, move || budget.available_permits()).await.unwrap();
        assert_eq!(free, 0);
        assert_eq!(hashing.heavy.memory.available_permits(), HEAVY_MEMORY as usize);
    }

    #[test]
    fn a_log_names_only_registered_hashes() {
        assert_eq!(hash_kind("scryptMod"), "scryptMod");
        assert_eq!(hash_kind("plaintext"), "other");
        assert_eq!(hash_kind(""), "other");
    }

    #[test]
    fn only_the_proofs_own_argon2id_costs_keep_a_hash() {
        let current = "$argon2id$v=19$m=7168,t=5,p=1$c2FsdHNhbHQ$aGFzaA";
        assert!(!needs_rehash(current));
        for stale in [
            "$argon2id$v=19$m=65536,t=4,p=1$c2FsdA$aGFzaA",
            "$argon2i$v=19$m=7168,t=5,p=1$c2FsdA$aGFzaA",
            "$argon2id$v=16$m=7168,t=5,p=1$c2FsdA$aGFzaA",
            "$2y$10$abcdefghijklmnopqrstuv",
            "5f4dcc3b5aa765d61d8327deb882cf99",
            "",
        ] {
            assert!(needs_rehash(stale), "{stale}");
        }
    }

    #[test]
    fn a_secret_is_hashed_as_the_stored_sessions_are() {
        assert_eq!(token_hash("secret").unwrap(), "2bb80d537b1da3e38bd30361aa855686bde0eacd7162fef6a25fe97bf527a25b");
        assert!(crate::auth::token_verify("secret", &token_hash("secret").unwrap()));
        assert_eq!(session_secret().len(), 256);
        let code = code();
        assert!(code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()), "{code}");
        assert_eq!(token(TOKEN_LENGTH_MAGIC_URL).unwrap().len(), 64);
    }
}
