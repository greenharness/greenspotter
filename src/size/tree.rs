//! Counting production files of a committed tree without a checkout: the
//! tree is listed with `git ls-tree`, and only the blobs the path classifier
//! leaves as candidates are read, through one `git cat-file --batch`.

use std::path::Path;

use crate::coverage::Failure;
use crate::process;

use super::classify::{self, Kind, Language};

/// The production files of one revision.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Census {
    pub(super) production_files: usize,
    /// Files with more non-blank production lines than the ceiling, largest
    /// first, then by path.
    pub(super) over_ceiling: Vec<(String, usize)>,
}

struct Candidate {
    path: String,
    language: Language,
    object: String,
}

fn git_failure(cause: process::Failure) -> Failure {
    Failure::CouldNotRun(cause.into_message())
}

pub(super) fn census(root: &Path, revision: &str, ceiling: usize) -> Result<Census, Failure> {
    let listing = process::run_bytes(
        "git",
        &["ls-tree", "-r", "-l", "-z", revision],
        root,
        process::DEADLINE,
    )
    .map_err(git_failure)?;
    let candidates = candidates_of(&listing);
    let contents = read_blobs(root, &candidates)?;
    let mut production_files = 0;
    let mut over_ceiling = Vec::new();
    for (candidate, bytes) in candidates.iter().zip(&contents) {
        let text = String::from_utf8_lossy(bytes);
        let head: Vec<&str> = text.lines().take(10).collect();
        if classify::classify(&candidate.path, candidate.language, &head) != Kind::Production {
            continue;
        }
        production_files += 1;
        let lines = classify::production_lines(candidate.language, &text);
        if lines > ceiling {
            over_ceiling.push((candidate.path.clone(), lines));
        }
    }
    over_ceiling.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
    Ok(Census {
        production_files,
        over_ceiling,
    })
}

/// The regular files of a `ls-tree -r -l -z` listing that are source of a
/// counted language and are not excluded by their path.
fn candidates_of(listing: &[u8]) -> Vec<Candidate> {
    let mut found = Vec::new();
    for record in listing.split(|byte| *byte == 0) {
        let Some(tab) = record.iter().position(|byte| *byte == b'\t') else {
            continue;
        };
        let Ok(meta) = std::str::from_utf8(&record[..tab]) else {
            continue;
        };
        let Ok(path) = std::str::from_utf8(&record[tab + 1..]) else {
            continue;
        };
        let mut fields = meta.split_whitespace();
        let (Some(mode), Some("blob"), Some(object)) =
            (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        if mode != "100644" && mode != "100755" {
            continue;
        }
        let Some(language) = classify::language_of(path) else {
            continue;
        };
        if classify::classify_path(path, language) != Kind::Production {
            continue;
        }
        found.push(Candidate {
            path: path.to_string(),
            language,
            object: object.to_string(),
        });
    }
    found
}

/// The bytes of each candidate's blob, in candidate order.
fn read_blobs(root: &Path, candidates: &[Candidate]) -> Result<Vec<Vec<u8>>, Failure> {
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    let mut request = Vec::new();
    for candidate in candidates {
        request.extend_from_slice(candidate.object.as_bytes());
        request.push(b'\n');
    }
    let answer = process::run_with_input(
        "git",
        &["cat-file", "--batch"],
        root,
        process::DEADLINE,
        request,
    )
    .map_err(git_failure)?;
    let mut contents = Vec::with_capacity(candidates.len());
    let mut cursor = 0;
    for candidate in candidates {
        let broken = || {
            Failure::CouldNotRun(format!(
                "`git cat-file --batch` answered {} unreadably",
                candidate.path
            ))
        };
        let end = answer[cursor..]
            .iter()
            .position(|byte| *byte == b'\n')
            .map(|offset| cursor + offset)
            .ok_or_else(broken)?;
        let header = std::str::from_utf8(&answer[cursor..end]).map_err(|_| broken())?;
        let mut fields = header.split(' ');
        let size: usize = match (fields.next(), fields.next(), fields.next()) {
            (Some(_), Some(_), Some(size)) => size.parse().map_err(|_| broken())?,
            _ => return Err(broken()),
        };
        let start = end + 1;
        let stop = start + size;
        let bytes = answer.get(start..stop).ok_or_else(broken)?;
        contents.push(bytes.to_vec());
        cursor = stop + 1;
    }
    Ok(contents)
}
