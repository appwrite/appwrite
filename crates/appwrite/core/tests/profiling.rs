//! The CPU profiler end to end: nothing installed while it is off, and with a URL a pprof
//! profile with function names arrives at a stub Pyroscope. One test, in a process of its own,
//! since the `SIGPROF` handler and timer are process-wide. Where the kernel or a sandbox delivers
//! no `SIGPROF` (tried first, with a handler of the test's own), the second half is skipped.
#![cfg(target_os = "linux")]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use appwrite_core::profiling::{self, Settings};

/// The address of the process's `SIGPROF` handler (`SIG_DFL` is 0, `SIG_IGN` 1).
fn sigprof_handler() -> usize {
    // SAFETY: `sigaction` is a plain C struct, for which all zeroes is a valid value.
    let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
    // SAFETY: with a null new action, `sigaction` only writes the current one to `action`, a valid pointer.
    assert_eq!(unsafe { libc::sigaction(libc::SIGPROF, std::ptr::null(), &mut action) }, 0);
    action.sa_sigaction
}

/// Whether the process's CPU-time timer (`ITIMER_PROF`) is armed.
fn timer_armed() -> bool {
    // SAFETY: `itimerval` is a plain C struct, for which all zeroes is a valid value.
    let mut timer: libc::itimerval = unsafe { std::mem::zeroed() };
    // SAFETY: `timer` is a valid pointer for `getitimer` to write to.
    assert_eq!(unsafe { libc::getitimer(libc::ITIMER_PROF, &mut timer) }, 0);
    timer.it_value.tv_sec != 0 || timer.it_value.tv_usec != 0
}

fn threads() -> usize {
    std::fs::read_dir("/proc/self/task").unwrap().count()
}

/// Accepts connections and sends each request's target and body on; answers 200.
fn stub_pyroscope() -> (String, mpsc::Receiver<(String, Vec<u8>)>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut request = Vec::new();
            let mut chunk = [0u8; 16 * 1024];
            let (head, length) = loop {
                let read = stream.read(&mut chunk).unwrap_or(0);
                if read == 0 {
                    break (None, 0);
                }
                request.extend_from_slice(&chunk[..read]);
                if let Some(end) = request.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&request[..end]).into_owned();
                    let length = head
                        .lines()
                        .find_map(|line| line.to_ascii_lowercase().strip_prefix("content-length:")?.trim().parse().ok())
                        .unwrap_or(0usize);
                    break (Some((head, end + 4)), length);
                }
            };
            let Some((head, body_at)) = head else { continue };
            while request.len() < body_at + length {
                let read = stream.read(&mut chunk).unwrap_or(0);
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&chunk[..read]);
            }
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
            let line = head.lines().next().unwrap_or_default().to_owned();
            if sender.send((line, request[body_at..].to_vec())).is_err() {
                return;
            }
        }
    });
    (url, receiver)
}

/// The length-delimited top-level fields of a protobuf message numbered `field`.
fn messages(mut message: &[u8], field: u64) -> Vec<Vec<u8>> {
    fn varint(message: &mut &[u8]) -> u64 {
        let (mut value, mut shift) = (0u64, 0);
        loop {
            let byte = message[0];
            *message = &message[1..];
            value |= u64::from(byte & 0x7f) << shift;
            shift += 7;
            if byte < 0x80 {
                return value;
            }
        }
    }
    let mut found = Vec::new();
    while !message.is_empty() {
        let key = varint(&mut message);
        match key & 7 {
            0 => {
                varint(&mut message);
            }
            2 => {
                let length = varint(&mut message) as usize;
                if key >> 3 == field {
                    found.push(message[..length].to_vec());
                }
                message = &message[length..];
            }
            wire => panic!("wire type {wire}"),
        }
    }
    found
}

static DELIVERED: AtomicBool = AtomicBool::new(false);

extern "C" fn delivered(_signal: libc::c_int) {
    DELIVERED.store(true, Ordering::Relaxed);
}

fn set_timer(microseconds: i64) {
    let tick = libc::timeval { tv_sec: 0, tv_usec: microseconds };
    let timer = libc::itimerval { it_interval: tick, it_value: tick };
    // SAFETY: `timer` is a valid `itimerval`, and `setitimer` accepts a null pointer for the old value.
    assert_eq!(unsafe { libc::setitimer(libc::ITIMER_PROF, &timer, std::ptr::null_mut()) }, 0);
}

/// Whether a CPU-time timer delivers `SIGPROF` to this process, tried with a handler of the
/// test's own for up to a second of CPU work. The default disposition and a disarmed timer are
/// restored.
fn sigprof_is_delivered() -> bool {
    // SAFETY: installs `delivered`, which only stores to an atomic and so is async-signal-safe, in a zeroed `sigaction` (valid for a C struct).
    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = delivered as extern "C" fn(libc::c_int) as usize;
        action.sa_flags = libc::SA_RESTART;
        assert_eq!(libc::sigaction(libc::SIGPROF, &action, std::ptr::null_mut()), 0);
    }
    set_timer(2_000);
    let deadline = Instant::now() + Duration::from_secs(1);
    let mut sum = 0u64;
    while !DELIVERED.load(Ordering::Relaxed) && Instant::now() < deadline {
        sum = std::hint::black_box(sum.wrapping_add(1));
    }
    set_timer(0);
    // SAFETY: restores the default disposition, in a zeroed `sigaction` (valid for a C struct).
    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = libc::SIG_DFL;
        assert_eq!(libc::sigaction(libc::SIGPROF, &action, std::ptr::null_mut()), 0);
    }
    DELIVERED.load(Ordering::Relaxed)
}

/// CPU work under a name the profile must show.
#[inline(never)]
fn profiling_test_spin(stop: &AtomicBool) -> u64 {
    let mut sum = 0u64;
    while !stop.load(Ordering::Relaxed) {
        for i in 0..10_000u64 {
            sum = std::hint::black_box(sum.wrapping_mul(31).wrapping_add(i));
        }
    }
    sum
}

#[utopia_async::test]
async fn a_profile_with_function_names_reaches_pyroscope_and_nothing_runs_while_off() {
    // Off: no settings, so no handler, timer or thread.
    let before = threads();
    assert!(profiling::start(None).is_none());
    assert_eq!(sigprof_handler(), libc::SIG_DFL, "a SIGPROF handler while profiling is off");
    assert!(!timer_armed(), "a profiling timer while profiling is off");
    assert_eq!(threads(), before, "a thread started while profiling is off");

    if !sigprof_is_delivered() {
        eprintln!("skipped: no SIGPROF from a CPU-time timer here, so nothing can be sampled");
        return;
    }

    let (url, requests) = stub_pyroscope();
    let settings = Settings {
        url,
        app: "appwrite-rust".to_owned(),
        rate: 500,
        interval: Duration::from_secs(1),
        labels: vec![("cluster".to_owned(), "test".to_owned()), ("pod".to_owned(), "pod-0".to_owned())],
    };
    let started = SystemTime::now();
    let profiler = profiling::start(Some(&settings)).expect("a profiler on Linux");

    let stop = Arc::new(AtomicBool::new(false));
    let spinner = {
        let stop = stop.clone();
        std::thread::spawn(move || profiling_test_spin(&stop))
    };

    // The first interval's push; a later one if the sampler lost its first window.
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut installed = false;
    let received = loop {
        installed |= sigprof_handler() > libc::SIG_IGN && timer_armed();
        if let Ok(request) = requests.try_recv() {
            break Some(request);
        }
        if Instant::now() > deadline {
            break None;
        }
        utopia_async::sleep(Duration::from_millis(20)).await;
    };
    stop.store(true, Ordering::Relaxed);
    spinner.join().unwrap();
    assert!(installed, "no SIGPROF handler and timer while profiling is on");
    let (line, body) = received.expect("30 s of CPU work were sampled and nothing was pushed");

    let target = line.strip_prefix("POST ").and_then(|rest| rest.strip_suffix(" HTTP/1.1")).expect(&line);
    let (path, query) = target.split_once('?').expect(target);
    assert_eq!(path, "/ingest");
    let parameter = |name: &str| {
        query
            .split('&')
            .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
            .unwrap_or_else(|| panic!("{name} in {query}"))
            .to_owned()
    };
    // `{`, `}`, `=` and `,` percent-encoded.
    assert_eq!(parameter("name"), "appwrite-rust%7Bcluster%3Dtest%2Cpod%3Dpod-0%7D");
    assert_eq!(parameter("format"), "pprof");
    assert_eq!(parameter("sampleRate"), "500");
    let (from, until): (u64, u64) = (parameter("from").parse().unwrap(), parameter("until").parse().unwrap());
    let seconds = |time: SystemTime| time.duration_since(UNIX_EPOCH).unwrap().as_secs();
    assert!(from >= seconds(started) && until > from && until <= seconds(SystemTime::now()) + 1, "{from}..{until}");

    assert!(!body.is_empty());
    let mut profile = Vec::new();
    flate2_decode(&body, &mut profile);
    let strings: Vec<String> =
        messages(&profile, 6).into_iter().map(|s| String::from_utf8_lossy(&s).into_owned()).collect();
    assert!(!messages(&profile, 2).is_empty(), "no samples");
    assert!(!messages(&profile, 5).is_empty(), "no functions");
    assert!(
        strings.iter().any(|name| name.contains("profiling_test_spin")),
        "the spinning function is not among the {} names: {:?}",
        strings.len(),
        strings.iter().take(40).collect::<Vec<_>>()
    );

    // Stopped: the timer is disarmed once the task has gone.
    drop(profiler);
    let deadline = Instant::now() + Duration::from_secs(10);
    while timer_armed() && Instant::now() < deadline {
        utopia_async::sleep(Duration::from_millis(20)).await;
    }
    assert!(!timer_armed(), "the profiling timer outlived the profiler");
}

fn flate2_decode(body: &[u8], out: &mut Vec<u8>) {
    assert_eq!(body[..2], [0x1f, 0x8b], "the body is not gzip");
    flate2::read::GzDecoder::new(body).read_to_end(out).expect("gzip");
}
