//! Notices segments as a packaging run finishes them.
//!
//! A muxer writes numbered segments one after another and closes each before it
//! opens the next, so a segment is complete once a higher number exists beside
//! it. Files are grouped by their name with the number taken out, which keeps
//! every rung of a ladder in its own sequence. The last segment of each group, and
//! every initialisation segment, only count once the run has ended: a muxer creates
//! those side by side and fills them in later.
//!
//! Manifests are never reported: the muxer rewrites them until the end, and the
//! package is read back from them. Neither is anything still carrying the `.tmp`
//! suffix a muxer writes before renaming a finished file.
//!
//! Only what this run writes counts. A job knows what its segments are called, so
//! those of another job in the same directory are left to it. The directory is noted when the watcher is
//! made, and a file that is still exactly as it was is neither reported nor taken
//! as proof that anything before it is finished: a source kept beside the output
//! must not be handed to a listener that deletes, and a longer earlier run's
//! segments must not release this run's before they are done.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::Written;

/// Bytes of every segment reported, by file name.
pub(crate) type Ledger = HashMap<String, u64>;

/// What a job calls its files, each as the start of the name.
#[derive(Debug, Default)]
pub(crate) struct Names {
    pub(crate) segments: Vec<String>,
    /// Initialisation segments.
    pub(crate) inits: Vec<String>,
}

impl Names {
    fn init(&self, name: &str) -> bool {
        self.inits.iter().any(|start| name.starts_with(start))
    }

    fn own(&self, name: &str) -> bool {
        self.init(name) || self.segments.iter().any(|start| name.starts_with(start))
    }
}

pub(crate) struct Watcher {
    dir: PathBuf,
    names: Names,
    ledger: Ledger,
    /// The highest number seen in each group, kept across scans because a reported
    /// file may already be gone.
    highest: HashMap<(String, String), u64>,
    /// What was in the directory before the run.
    before: Marks,
}

/// The state of every file in a directory, by name.
pub(crate) type Marks = HashMap<String, Mark>;

/// Enough of a file's state to tell whether it has been written since: a renamed
/// file has another inode, and one rewritten in place another size or time.
pub(crate) type Mark = (u64, u64, (i64, i64), (i64, i64));

pub(crate) fn mark(path: &Path) -> Option<(Mark, u64)> {
    let file = fs::metadata(path).ok().filter(fs::Metadata::is_file)?;
    let mark = (file.ino(), file.size(), (file.mtime(), file.mtime_nsec()), (file.ctime(), file.ctime_nsec()));
    Some((mark, file.size()))
}

/// Notes what a directory holds.
pub(crate) fn marks(dir: &Path) -> io::Result<Marks> {
    Ok(files(dir)?.into_iter().filter_map(|name| mark(&dir.join(&name)).map(|(mark, _)| (name, mark))).collect())
}

/// The files in a directory by name, in name order.
fn files(dir: &Path) -> io::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        names.extend(entry?.file_name().into_string());
    }
    names.sort_unstable();
    Ok(names)
}

/// A file name's group and number, when it ends in a number and an extension.
fn numbered(name: &str) -> Option<((String, String), u64)> {
    let (stem, extension) = name.rsplit_once('.')?;
    let prefix = stem.trim_end_matches(|c: char| c.is_ascii_digit());
    if extension.is_empty() || !extension.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    Some(((prefix.to_owned(), extension.to_owned()), stem[prefix.len()..].parse().ok()?))
}

fn manifest(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, extension)| ["m3u8", "mpd"].iter().any(|known| extension.eq_ignore_ascii_case(known)))
}

impl Watcher {
    /// `before` is what `dir` held ahead of the run.
    pub(crate) fn new(dir: &Path, names: Names, before: Marks) -> Self {
        Self { dir: dir.to_owned(), names, ledger: Ledger::new(), highest: HashMap::new(), before }
    }

    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    /// What has been finished since the last scan. Once the run has ended, `last`
    /// takes everything left.
    pub(crate) fn scan(&mut self, last: bool) -> io::Result<Vec<Written>> {
        let mut found = Vec::new();
        for name in files(&self.dir)? {
            if self.ledger.contains_key(&name) || !self.names.own(&name) {
                continue;
            }
            let path = self.dir.join(&name);
            let Some((mark, size)) = mark(&path) else { continue };
            if self.before.get(&name) == Some(&mark) {
                continue;
            }

            let finished = name.strip_suffix(".tmp");
            let plain = finished.unwrap_or(&name);
            let numbered = numbered(plain);
            if let Some((group, number)) = &numbered {
                let highest = self.highest.entry(group.clone()).or_insert(*number);
                *highest = (*highest).max(*number);
            }
            // A file being written still proves the one before it is done, which is
            // why it counts towards the highest number before it is skipped.
            if finished.is_none() && !manifest(plain) {
                found.push((Written { file: name, path, size }, numbered));
            }
        }

        let mut written = Vec::new();
        for (segment, numbered) in found {
            let done = last
                || numbered
                    .is_some_and(|(group, number)| !self.names.init(&segment.file) && self.highest[&group] > number);
            if done {
                self.ledger.insert(segment.file.clone(), segment.size);
                written.push(segment);
            }
        }
        Ok(written)
    }

    /// How many segments have been reported so far.
    pub(crate) fn finished(&self) -> usize {
        self.ledger.len()
    }

    /// Everything reported so far.
    pub(crate) fn ledger(self) -> Ledger {
        self.ledger
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Bench {
        dir: tempfile::TempDir,
        watcher: Watcher,
    }

    impl Bench {
        fn new(before: &[&str]) -> Self {
            let dir = tempfile::tempdir().unwrap();
            for name in before {
                fs::write(dir.path().join(name), "old").unwrap();
            }
            let names = Names {
                segments: ["a_", "b_", "s_", "source"].map(str::to_owned).into(),
                inits: vec!["s_0.".to_owned(), "s_1.".to_owned()],
            };
            let watcher = Watcher::new(dir.path(), names, marks(dir.path()).unwrap());
            Self { dir, watcher }
        }

        fn write(&self, names: &[&str]) {
            for name in names {
                fs::write(self.dir.path().join(name), "segment").unwrap();
            }
        }

        fn scan(&mut self, last: bool) -> Vec<String> {
            self.watcher.scan(last).unwrap().into_iter().map(|written| written.file).collect()
        }
    }

    #[test]
    fn a_segment_is_finished_once_the_next_one_exists() {
        let mut bench = Bench::new(&[]);
        bench.write(&["a_0.ts"]);
        assert!(bench.scan(false).is_empty());
        bench.write(&["a_1.ts", "a_2.ts", "b_0.ts"]);
        assert_eq!(bench.scan(false), ["a_0.ts", "a_1.ts"]);
        // Nothing is reported twice, and the last of each rung waits for the end.
        assert!(bench.scan(false).is_empty());
        assert_eq!(bench.scan(true), ["a_2.ts", "b_0.ts"]);
        assert_eq!(bench.watcher.ledger()["b_0.ts"], 7);
    }

    #[test]
    fn a_file_still_being_written_proves_the_one_before_it() {
        let mut bench = Bench::new(&[]);
        bench.write(&["a_0009.ts", "a_0010.ts.tmp"]);
        assert_eq!(bench.scan(false), ["a_0009.ts"]);
        assert!(bench.scan(true).is_empty());
    }

    #[test]
    fn manifests_never_count_and_initialisation_segments_wait_for_the_end() {
        let mut bench = Bench::new(&[]);
        bench.write(&["manifest.mpd", "a_0.m3u8", "s_0.mp4", "s_1.mp4", ".hidden"]);
        fs::create_dir(bench.dir.path().join("a_0.ts")).unwrap();
        assert!(bench.scan(false).is_empty());
        assert_eq!(bench.scan(true), ["s_0.mp4", "s_1.mp4"]);
    }

    #[test]
    fn another_jobs_segments_are_left_to_it() {
        let mut bench = Bench::new(&[]);
        bench.write(&["other_0.ts", "other_1.ts", "a_0.ts", "a_1.ts"]);
        assert_eq!(bench.scan(false), ["a_0.ts"]);
        assert_eq!(bench.scan(true), ["a_1.ts"]);
    }

    #[test]
    fn a_listener_may_delete_what_it_is_given() {
        let mut bench = Bench::new(&[]);
        bench.write(&["a_0.ts", "a_1.ts"]);
        assert_eq!(bench.scan(false), ["a_0.ts"]);
        fs::remove_file(bench.dir.path().join("a_0.ts")).unwrap();
        bench.write(&["a_2.ts"]);
        assert_eq!(bench.scan(false), ["a_1.ts"]);
    }

    #[test]
    fn files_from_before_the_run_are_left_alone_until_they_are_rewritten() {
        let mut bench = Bench::new(&["source.mp4", "a_0.ts", "a_9.ts"]);
        bench.write(&["a_0.ts"]);
        // a_9 is an earlier run's, so it says nothing about a_0.
        assert!(bench.scan(false).is_empty());
        assert_eq!(bench.scan(true), ["a_0.ts"]);
    }
}
