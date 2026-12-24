//! Runs a command, handing over its output line by line while it works.
//!
//! Commands are argument lists, so nothing is ever handed to a shell.

use std::future::Future;
use std::os::unix::process::ExitStatusExt;

use utopia_async::io::AsyncReadExt;
use utopia_async::process::{Child, ChildStderr, ChildStdout, Command, ExitStatus, Stdio};
use utopia_async::time::{Duration, Instant, sleep_until};
use utopia_async::{select, timeout};

use crate::error::Interrupt;
use crate::{Error, Failure, Result, source};

/// Bytes of the end of stderr kept for a failure.
const TAIL: usize = 8192;
/// Bytes of one unbroken line to hold before handing it over anyway.
const LINE: usize = 65536;
/// Bytes of collected output to hold before giving up on a command.
const OUTPUT: usize = 8 * 1024 * 1024;
/// How long a command asked to stop is given to explain itself.
const GRACE: Duration = Duration::from_secs(2);
/// The flag whose value is request headers, which may carry a credential. A
/// failure reports the command that failed, so that value is left out of it.
pub(crate) const HEADERS: &str = "-headers";
const MASK: &str = "***";

/// Receives each line a command writes. An error stops the command.
pub(crate) trait Lines: Send {
    fn stdout(&mut self, line: &str) -> impl Future<Output = Result<(), Interrupt>> + Send;
    fn stderr(&mut self, line: &str) -> impl Future<Output = Result<(), Interrupt>> + Send;
}

/// Ignores everything a command says.
pub(crate) struct Ignore;

impl Lines for Ignore {
    async fn stdout(&mut self, _: &str) -> Result<(), Interrupt> {
        Ok(())
    }

    async fn stderr(&mut self, _: &str) -> Result<(), Interrupt> {
        Ok(())
    }
}

/// Collects standard output. Held in memory, so a command that will not stop
/// talking is given up on.
struct Collect(String);

impl Lines for Collect {
    async fn stdout(&mut self, line: &str) -> Result<(), Interrupt> {
        if self.0.len() + line.len() + 1 > OUTPUT {
            return Err(Failure::new(format!("Command produced more than {OUTPUT} bytes of output")).into());
        }
        self.0.push_str(line);
        self.0.push('\n');
        Ok(())
    }

    async fn stderr(&mut self, _: &str) -> Result<(), Interrupt> {
        Ok(())
    }
}

/// Runs `command` and returns everything it wrote to standard output.
pub(crate) async fn read(command: &[String], limit: Option<Duration>) -> Result<String> {
    let mut output = Collect(String::new());
    match run(command, &mut output, limit).await {
        Ok(_) => Ok(output.0),
        Err(Error::Interrupted(cause)) => Err(match cause.downcast::<Failure>() {
            Ok(failure) => Error::Runtime(*failure),
            Err(cause) => Error::Interrupted(cause),
        }),
        Err(error) => Err(error),
    }
}

/// Runs `command` to its end, stopping it after `limit` or when `lines` returns
/// an error. Returns the tail of stderr, which is where ffmpeg explains itself.
pub(crate) async fn run(command: &[String], lines: &mut impl Lines, limit: Option<Duration>) -> Result<String> {
    let Some((program, arguments)) = command.split_first() else {
        return Err(Error::runtime("Cannot run an empty command"));
    };

    let deadline = limit.map(|limit| (Instant::now() + limit, limit.as_secs()));
    let mut child = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| failed(command, format!("Unable to start \"{program}\""), "", 0))?;

    let mut out = Pipe::new(child.stdout.take());
    let mut err = Pipe::new(child.stderr.take());
    let mut tail = Tail::default();

    let reason = loop {
        // Checked before the wait too, so a command that never goes quiet is
        // still stopped on time.
        if let Some((at, seconds)) = deadline
            && Instant::now() >= at
        {
            break timed_out(program, seconds);
        }

        // Once both pipes are closed there is only the exit left to wait for.
        let interrupted = select! {
            () = until(deadline.map(|(at, _)| at)) => continue,
            read = out.fill(), if out.open() => match read {
                Ok(()) => each_stdout(lines, &out.lines()).await,
                Err(error) => Err(error.into()),
            },
            read = err.fill(), if err.open() => match read {
                Ok(()) => {
                    tail.push(err.fresh());
                    each_stderr(lines, &err.lines()).await
                }
                Err(error) => Err(error.into()),
            },
            status = child.wait(), if !out.open() && !err.open() => {
                let status = status.map_err(|error| failed(command, error.to_string(), "", 0))?;
                let output = tail.text();
                if status.success() {
                    return Ok(output);
                }
                let code = ended(status);
                return Err(failed(command, format!("Command \"{program}\" failed with exit code {code}"), &output, code));
            }
        };

        if let Err(interrupt) = interrupted {
            break Error::Interrupted(interrupt);
        }
    };

    let status = halt(&mut child, &mut out, &mut err, &mut tail).await;
    Err(match reason {
        Error::Runtime(failure) => failed(command, failure.message, &tail.text(), status.map_or(0, ended)),
        reason => reason,
    })
}

async fn each_stdout(to: &mut impl Lines, lines: &[String]) -> Result<(), Interrupt> {
    for line in lines {
        to.stdout(line).await?;
    }
    Ok(())
}

async fn each_stderr(to: &mut impl Lines, lines: &[String]) -> Result<(), Interrupt> {
    for line in lines {
        to.stderr(line).await?;
    }
    Ok(())
}

fn timed_out(program: &str, seconds: u64) -> Error {
    Error::runtime(format!("Command \"{program}\" timed out after {seconds}s"))
}

async fn until(deadline: Option<Instant>) {
    match deadline {
        Some(at) => sleep_until(at).await,
        None => std::future::pending().await,
    }
}

/// Whether a binary can be run at all.
pub(crate) async fn exists(binary: &str) -> bool {
    run(&[binary.to_owned(), "-version".to_owned()], &mut Ignore, Some(Duration::from_secs(10))).await.is_ok()
}

/// Ends a command that cannot be waited on any longer.
///
/// It is asked to stop before being made to: ffmpeg writes the reason it was
/// unhappy to stderr on the way out. Both pipes are drained meanwhile, because a
/// command blocked on a full pipe cannot reach its own exit.
async fn halt(
    child: &mut Child,
    out: &mut Pipe<ChildStdout>,
    err: &mut Pipe<ChildStderr>,
    tail: &mut Tail,
) -> Option<ExitStatus> {
    if let Some(pid) = child.id().and_then(|id| i32::try_from(id).ok()).and_then(rustix::process::Pid::from_raw) {
        // Fails only for a process that is already gone.
        let _ = rustix::process::kill_process(pid, rustix::process::Signal::TERM);
    }

    let polite = timeout(GRACE, async {
        while out.open() || err.open() {
            select! {
                read = out.fill(), if out.open() => {
                    out.discard(read.is_err());
                }
                read = err.fill(), if err.open() => {
                    tail.push(err.fresh());
                    err.discard(read.is_err());
                }
            }
        }
        child.wait().await
    })
    .await;

    match polite {
        Ok(status) => status.ok(),
        Err(_) => {
            let _ = child.start_kill();
            child.wait().await.ok()
        }
    }
}

/// How a command ended, as an exit code. A signalled process has none of its
/// own, so the shell's convention of 128 plus the signal is borrowed: it tells a
/// command that took the hint (143) from one that had to be killed (137) from one
/// that failed on its own.
fn ended(status: ExitStatus) -> i32 {
    status.code().or_else(|| status.signal().map(|signal| 128 + signal)).unwrap_or(0)
}

fn failed(command: &[String], message: String, output: &str, code: i32) -> Error {
    Error::Runtime(Failure {
        message,
        command: masked(command),
        output: redacted(command, output).trim().to_owned(),
        code,
    })
}

/// The command as a failure may report it: without its request headers, and with
/// each URL losing its user, password and query string, a presigned link's credential.
fn masked(command: &[String]) -> Vec<String> {
    let mut secret = false;
    command
        .iter()
        .map(|argument| {
            let hide = std::mem::replace(&mut secret, argument == HEADERS);
            if hide { MASK.to_owned() } else { source::name(argument) }
        })
        .collect()
}

/// `output` as a failure may report it. ffmpeg names the URL it could not open, and
/// at `Level::Debug` prints the request it sent, but cuts a long line short, so a
/// credential is known by where it stands and not by its whole value.
fn redacted(command: &[String], output: &str) -> String {
    let headers = command.iter().position(|argument| argument == HEADERS).and_then(|at| command.get(at + 1));
    let names: Vec<String> = headers
        .into_iter()
        .flat_map(|headers| headers.lines())
        .filter_map(|header| header.split_once(' ').map(|(name, _)| format!("{name} ")))
        // ffmpeg makes this one itself, from the user and password in a URL.
        .chain(["Authorization: ".to_owned()])
        .collect();
    output
        .split_inclusive(['\n', '\r'])
        .map(|line| {
            let end = line.trim_end_matches(['\n', '\r']);
            let header = names.iter().filter_map(|name| end.find(name).map(|at| at + name.len())).min();
            let (said, mask) = header.map_or((end, ""), |at| (&end[..at], MASK));
            let said: String = said.split_inclusive(char::is_whitespace).map(unsigned).collect();
            format!("{said}{mask}{}", &line[end.len()..])
        })
        .collect()
}

/// `word` without the credentials of a URL: a user and password, and the query
/// string, which the path of one loses too.
fn unsigned(word: &str) -> String {
    let word = source::anonymous(word);
    match word.split_once('?') {
        Some((path, query)) if path.contains('/') => {
            format!("{path}{}", &query[query.trim_end().len()..])
        }
        _ => word,
    }
}

/// The end of what a command wrote to stderr.
#[derive(Default)]
struct Tail {
    bytes: Vec<u8>,
    /// Whether the start was dropped, most likely in the middle of a line.
    cut: bool,
}

impl Tail {
    fn push(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
        let extra = self.bytes.len().saturating_sub(TAIL);
        self.cut |= extra > 0;
        self.bytes.drain(..extra);
    }

    /// What was kept, from the first whole line on: the rest of a broken one could
    /// be a credential that nothing marks as one any more.
    fn text(&self) -> String {
        let from = match self.cut {
            true => self.bytes.iter().position(|b| matches!(b, b'\n' | b'\r')).unwrap_or(self.bytes.len()),
            false => 0,
        };
        String::from_utf8_lossy(&self.bytes[from..]).trim().to_owned()
    }
}

/// One of a command's output streams, split into lines.
struct Pipe<R> {
    reader: Option<R>,
    chunk: Vec<u8>,
    /// The start of a line whose end has not arrived.
    held: Vec<u8>,
}

impl<R: utopia_async::io::AsyncRead + Unpin> Pipe<R> {
    fn new(reader: Option<R>) -> Self {
        Self { reader, chunk: Vec::with_capacity(8192), held: Vec::new() }
    }

    fn open(&self) -> bool {
        self.reader.is_some()
    }

    /// Reads what is there. Nothing at all means the stream has ended.
    async fn fill(&mut self) -> std::io::Result<()> {
        self.chunk.clear();
        if let Some(reader) = &mut self.reader
            && reader.read_buf(&mut self.chunk).await? == 0
        {
            self.reader = None;
        }
        Ok(())
    }

    /// What the last read brought.
    fn fresh(&self) -> &[u8] {
        &self.chunk
    }

    fn discard(&mut self, broken: bool) {
        self.chunk.clear();
        if broken {
            self.reader = None;
        }
    }

    /// Takes every finished line of what was read. ffmpeg separates some blocks
    /// with `\r`, and a stream need not send line breaks at all, so what has grown
    /// past a plausible line is taken as it stands.
    fn lines(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        self.held.append(&mut self.chunk);
        while let Some(at) = self.held.iter().position(|&b| b == b'\n' || b == b'\r') {
            let rest = self.held.split_off(at + 1);
            let mut line = std::mem::replace(&mut self.held, rest);
            let ending = line.pop();
            let line = String::from_utf8_lossy(&line).into_owned();
            if ending == Some(b'\n') || !line.trim().is_empty() {
                lines.push(line);
            }
        }
        if self.held.len() >= LINE || (!self.open() && !self.held.is_empty()) {
            lines.push(String::from_utf8_lossy(&std::mem::take(&mut self.held)).into_owned());
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_loses_query_strings_and_header_values() {
        let command =
            ["ffprobe", HEADERS, "Authorization: Bearer secret\r\nX-Key: secret\r\n", "https://s3/a.mp4?sig=secret"]
                .map(str::to_owned);
        for (said, reported) in [
            ("https://s3/a.mp4?sig=secret: 404 Not Found\n", "https://s3/a.mp4 404 Not Found\n"),
            // As ffmpeg leaves a line that was too long for it.
            ("Error opening https://s3/a.mp4?sig=sec\nnext", "Error opening https://s3/a.mp4\nnext"),
            (
                "request: GET /a.mp4?sig=secret HTTP/1.1\r\nX-Key: secret\r\n",
                "request: GET /a.mp4 HTTP/1.1\r\nX-Key: ***\r\n",
            ),
            ("argument 'Authorization: Bearer secret\r\n'.", "argument 'Authorization: ***\r\n'."),
            ("Opening 'https://user:secret@s3/a.mp4' for reading", "Opening 'https://s3/a.mp4' for reading"),
            ("what? 1/2 done", "what? 1/2 done"),
        ] {
            assert_eq!(redacted(&command, said), reported);
        }
    }

    #[test]
    fn a_tail_starts_at_a_whole_line() {
        let mut tail = Tail::default();
        tail.push(b"short");
        assert_eq!(tail.text(), "short");
        tail.push(&[b'x'; TAIL]);
        assert_eq!(tail.text(), "");
        tail.push(b"\nlast");
        assert_eq!(tail.text(), "last");
    }
}
