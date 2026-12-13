//! Counting production files of a committed tree without a checkout: the
//! tree is listed with `git ls-tree`, and only the blobs the path classifier
//! leaves as candidates are read, through one `git cat-file --batch`.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use crate::coverage::Failure;
use crate::process;

use greenspotter::config::SizeConfig;

use super::classify::{self, Kind, Language};

/// The production files of one revision.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Census {
    /// Paths of the listing that are not UTF-8 and so were skipped.
    pub(super) not_utf8: usize,
    pub(super) production_files: usize,
    /// Files with more non-blank production lines than the ceiling, largest
    /// first, then by path.
    pub(super) over_ceiling: Vec<(String, usize)>,
    /// Directories whose production shell files hold `shell_dir_lines` or
    /// more non-blank lines (ADR-0109), largest first, then by path.
    pub(super) shell_dirs: Vec<(String, usize)>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Candidate {
    pub(super) path: String,
    pub(super) language: Language,
    pub(super) object: String,
}

fn git_failure(cause: process::Failure) -> Failure {
    Failure::CouldNotRun(cause.into_message())
}

pub(super) fn census(root: &Path, revision: &str, size: &SizeConfig) -> Result<Census, Failure> {
    let listing = process::run_bytes(
        "git",
        &["ls-tree", "-r", "-l", "-z", revision],
        root,
        process::DEADLINE,
    )
    .map_err(git_failure)?;
    let Listing {
        candidates,
        not_utf8,
    } = candidates_of(&listing);
    let shells = shell_blobs(&listing);
    let mut wanted: Vec<(&str, &str)> = candidates
        .iter()
        .map(|candidate| (candidate.path.as_str(), candidate.object.as_str()))
        .collect();
    wanted.extend(shells.iter().map(|(path, object)| (*path, *object)));
    let contents = read_objects(root, &wanted)?;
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
        if lines > size.ceiling {
            over_ceiling.push((candidate.path.clone(), lines));
        }
    }
    let mut per_directory: BTreeMap<&str, usize> = BTreeMap::new();
    for ((path, _), bytes) in shells.iter().zip(&contents[candidates.len()..]) {
        let text = String::from_utf8_lossy(bytes);
        let head: Vec<&str> = text.lines().take(10).collect();
        if classify::is_shell_production(path, &head) {
            *per_directory
                .entry(classify::shell_directory(path))
                .or_insert(0) += classify::non_blank_lines(&text);
        }
    }
    let mut shell_dirs: Vec<(String, usize)> = per_directory
        .into_iter()
        .filter(|(_, lines)| *lines >= size.shell_dir_lines)
        .map(|(directory, lines)| (directory.to_string(), lines))
        .collect();
    over_ceiling.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
    shell_dirs.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
    Ok(Census {
        not_utf8,
        production_files,
        over_ceiling,
        shell_dirs,
    })
}

/// The `(path, object)` of each regular shell file of a listing whose path
/// does not already make it non-production.
fn shell_blobs(listing: &[u8]) -> Vec<(&str, &str)> {
    regular_blobs(listing)
        .0
        .into_iter()
        .filter(|(path, _)| classify::is_shell(path) && classify::is_shell_production_path(path))
        .collect()
}

/// The `(path, object)` of each regular file of a `ls-tree -r -l -z` listing,
/// and how many paths were skipped because they are not UTF-8.
fn regular_blobs(listing: &[u8]) -> (Vec<(&str, &str)>, usize) {
    let mut found = Vec::new();
    let mut not_utf8 = 0;
    for record in listing.split(|byte| *byte == 0) {
        let Some(tab) = record.iter().position(|byte| *byte == b'\t') else {
            continue;
        };
        let Ok(meta) = std::str::from_utf8(&record[..tab]) else {
            continue;
        };
        let Ok(path) = std::str::from_utf8(&record[tab + 1..]) else {
            not_utf8 += 1;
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
        found.push((path, object));
    }
    (found, not_utf8)
}

/// The paths of a NUL-separated listing that are UTF-8; each one that is
/// not is skipped with one line on `err` naming it.
pub(super) fn utf8_paths<'a>(
    listing: &'a [u8],
    err: &mut impl Write,
) -> Result<Vec<&'a str>, Failure> {
    let mut paths = Vec::new();
    for raw in listing
        .split(|byte| *byte == 0)
        .filter(|raw| !raw.is_empty())
    {
        match std::str::from_utf8(raw) {
            Ok(path) => paths.push(path),
            Err(_) => super::write_line(
                err,
                &format!(
                    "greenspotter size: skipped {}: the path is not UTF-8",
                    String::from_utf8_lossy(raw)
                ),
            )?,
        }
    }
    Ok(paths)
}

/// The regular files of a `ls-tree -r -l -z` listing that are source of a
/// counted language and are not excluded by their path.
pub(super) fn candidates_of(listing: &[u8]) -> Listing {
    listed(listing, |path, language| {
        classify::classify_path(path, language) == Kind::Production
    })
}

/// The regular files of a listing that are source of a counted language and
/// that `keep` accepts.
pub(super) fn listed(listing: &[u8], keep: impl Fn(&str, Language) -> bool) -> Listing {
    let (blobs, not_utf8) = regular_blobs(listing);
    let mut found = Vec::new();
    for (path, object) in blobs {
        let Some(language) = classify::language_of(path) else {
            continue;
        };
        if !keep(path, language) {
            continue;
        }
        found.push(Candidate {
            path: path.to_string(),
            language,
            object: object.to_string(),
        });
    }
    Listing {
        candidates: found,
        not_utf8,
    }
}

/// What a `ls-tree` listing yields: the candidate files, and how many paths
/// were skipped because they are not UTF-8.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Listing {
    pub(super) candidates: Vec<Candidate>,
    pub(super) not_utf8: usize,
}

/// The stderr line that tells the person paths were skipped, or nothing when
/// none were.
pub(super) fn not_utf8_note(count: usize) -> Option<String> {
    (count > 0).then(|| {
        format!("greenspotter size: skipped {count} path(s) of the tree that are not UTF-8")
    })
}

/// The bytes of each candidate's blob, in candidate order.
pub(super) fn read_blobs(root: &Path, candidates: &[Candidate]) -> Result<Vec<Vec<u8>>, Failure> {
    let wanted: Vec<(&str, &str)> = candidates
        .iter()
        .map(|candidate| (candidate.path.as_str(), candidate.object.as_str()))
        .collect();
    read_objects(root, &wanted)
}

/// The bytes of each `(path, object)` blob, in order, through one
/// `git cat-file --batch`.
fn read_objects(root: &Path, wanted: &[(&str, &str)]) -> Result<Vec<Vec<u8>>, Failure> {
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    let mut request = Vec::new();
    for (_, object) in wanted {
        request.extend_from_slice(object.as_bytes());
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
    let mut contents = Vec::with_capacity(wanted.len());
    let mut cursor = 0;
    for (path, _) in wanted {
        let broken =
            || Failure::CouldNotRun(format!("`git cat-file --batch` answered {path} unreadably"));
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

/// A production file with its exact bytes.
pub(super) struct Source {
    pub(super) path: String,
    pub(super) language: Language,
    pub(super) bytes: Vec<u8>,
}

/// The production files of one revision, with their bytes, read unfiltered.
pub(super) fn production_sources(root: &Path, revision: &str) -> Result<Vec<Source>, Failure> {
    let listing = process::run_bytes(
        "git",
        &["ls-tree", "-r", "-l", "-z", revision],
        root,
        process::DEADLINE,
    )
    .map_err(git_failure)?;
    let candidates = candidates_of(&listing).candidates;
    sources_of(root, candidates)
}

/// Reads the candidates' blobs and keeps those the classifier calls
/// production once their first lines are known.
pub(super) fn sources_of(root: &Path, candidates: Vec<Candidate>) -> Result<Vec<Source>, Failure> {
    let contents = read_blobs(root, &candidates)?;
    let mut sources = Vec::new();
    for (candidate, bytes) in candidates.into_iter().zip(contents) {
        let production = {
            let text = String::from_utf8_lossy(&bytes);
            let head: Vec<&str> = text.lines().take(10).collect();
            classify::classify(&candidate.path, candidate.language, &head) == Kind::Production
        };
        if !production {
            continue;
        }
        sources.push(Source {
            path: candidate.path,
            language: candidate.language,
            bytes,
        });
    }
    Ok(sources)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(path: &[u8]) -> Vec<u8> {
        let mut text = b"100644 blob 0123456789abcdef0123456789abcdef01234567      10\t".to_vec();
        text.extend_from_slice(path);
        text.push(0);
        text
    }

    #[test]
    fn a_path_that_is_not_utf8_is_counted_and_not_listed() {
        let mut listing = record(b"src/ok.rs");
        listing.extend(record(b"src/bad-\xff.rs"));
        let found = candidates_of(&listing);
        assert_eq!(found.not_utf8, 1);
        assert_eq!(found.candidates.len(), 1);
        assert_eq!(found.candidates[0].path, "src/ok.rs");
    }

    #[test]
    fn the_note_names_the_count_and_is_absent_for_zero() {
        assert_eq!(not_utf8_note(0), None);
        let line = not_utf8_note(2).expect("a note for two skipped paths");
        assert!(
            line.starts_with("greenspotter size: skipped 2 path(s)"),
            "{line}"
        );
    }
}
