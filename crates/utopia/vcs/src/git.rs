//! What every Git adapter shares: path normalization, path confinement, and
//! tag glob matching.

use php_std::Value;

use crate::error::{Error, Result};
use crate::php;

/// The plain path the sentinels a caller may pass (`''`, `.`, `./`,
/// `src//`) stand for: segments that are empty or `.` are dropped.
///
/// PHP: `Git::normalizeRepositoryPath()`.
pub(crate) fn normalize_repository_path(path: &str) -> String {
    path.split('/').filter(|segment| !segment.is_empty() && *segment != ".").collect::<Vec<_>>().join("/")
}

/// The names matching a shell glob (`v1.*`); an empty pattern keeps them
/// all.
///
/// PHP: `Git::matchGlob()`, `fnmatch($pattern, $name)` on each name.
pub(crate) fn match_glob(names: Vec<Value>, pattern: &str) -> Result<Vec<Value>> {
    if pattern.is_empty() {
        return Ok(names);
    }
    let mut kept = Vec::with_capacity(names.len());
    for name in names {
        let bytes = match &name {
            Value::Str(s) => s.as_bytes().to_vec(),
            Value::Int(_) | Value::Float(_) | Value::Bool(_) => php::string(&name).to_vec(),
            other => {
                return Err(Error::type_error(format!(
                    "{{closure:Utopia\\VCS\\Adapter\\Git::matchGlob():434}}(): Argument #1 ($name) must be of type string, {} given",
                    php::value_name(other)
                )));
            }
        };
        let matched = php_std::glob::fnmatch(pattern.as_bytes(), &bytes).map_err(Error::Engine)?;
        if matched {
            kept.push(name);
        }
    }
    Ok(kept)
}

/// The repository path a caller-supplied file path names, normalized
/// lexically. Rejects a path that climbs out of the repository through `..`
/// segments, or that reaches into `.git`.
///
/// PHP: `Git::confinedPath()`.
pub(crate) fn confined_path(filepath: &str) -> Result<String> {
    let mut segments: Vec<&str> = Vec::new();
    let replaced = filepath.replace('\\', "/");
    for segment in replaced.split('/') {
        match segment {
            "" | "." => continue,
            ".." => {
                if segments.pop().is_none() {
                    return Err(Error::exception(format!("File path escapes the repository: {filepath}"), 0));
                }
            }
            other if other.eq_ignore_ascii_case(".git") => {
                return Err(Error::exception(format!("File path names repository metadata: {filepath}"), 0));
            }
            other => segments.push(other),
        }
    }
    if segments.is_empty() {
        return Err(Error::exception(format!("File path names no file: {filepath}"), 0));
    }
    Ok(segments.join("/"))
}

/// Whether a value can stand for something of its own in a request path.
///
/// PHP: `Git::isPathSegment()`.
pub(crate) fn is_path_segment(value: &str) -> bool {
    !matches!(value, "" | "." | "..")
}

/// A value as a single segment of a request path. `what` names it when it cannot be one.
///
/// PHP: `Git::encodeRepositoryId()`.
pub(crate) fn encode_segment(value: &str, what: &str) -> Result<String> {
    if !is_path_segment(value) {
        return Err(Error::RepositoryNotFound(format!("{what} not found")));
    }
    Ok(php::rawurlencode(value))
}

/// `<owner>/<repository>` for a request path, each an own segment.
pub(crate) fn encode_repository(owner: &str, repository_name: &str) -> Result<String> {
    Ok(format!("{}/{}", encode_segment(owner, "Repository")?, encode_segment(repository_name, "Repository")?))
}

/// A branch, tag or commit for a request path. The slashes of a nested name stay.
///
/// PHP: `Git::encodeReference()`.
pub(crate) fn encode_reference(reference: &str) -> Result<String> {
    if reference.split('/').any(|segment| matches!(segment, "." | "..")) {
        return Err(Error::RepositoryNotFound("Reference not found".into()));
    }
    Ok(encode_segments(reference))
}

/// A file or directory for a request path, each segment encoded.
///
/// PHP: `Git::encodeRepositoryPath()`.
pub(crate) fn encode_repository_path(path: &str) -> Result<String> {
    let path = normalize_repository_path(path);
    if path.split('/').any(|segment| segment == "..") {
        return Err(Error::file_not_found());
    }
    Ok(encode_segments(&path))
}

fn encode_segments(path: &str) -> String {
    path.split('/').map(php::rawurlencode).collect::<Vec<_>>().join("/")
}
