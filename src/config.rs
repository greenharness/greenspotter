//! The one reader of `greenspotter.toml`, at the repository root. Each command
//! takes the text from here and parses the section it owns.

use std::fmt;
use std::path::Path;

use toml_edit::{Document, Item, TableLike};

use crate::contract::{self, Contract, ContractError};

/// The file's name at the repository root.
pub const FILE: &str = "greenspotter.toml";

/// The text of `greenspotter.toml`; empty when the repository has none.
#[derive(Debug, PartialEq, Eq)]
pub struct Config {
    text: String,
}

/// Why the configuration could not be used.
#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    Unreadable { path: String, cause: String },
    Contract(ContractError),
    Size(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Unreadable { path, cause } => write!(out, "cannot read {path}: {cause}"),
            ConfigError::Contract(error) => write!(out, "{error}"),
            ConfigError::Size(message) => write!(out, "{message}"),
        }
    }
}

/// Reads `greenspotter.toml` under `root`. A missing file is an empty
/// configuration, not an error.
pub fn load(root: &Path) -> Result<Config, ConfigError> {
    let path = root.join(FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(Config { text }),
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => Ok(Config {
            text: String::new(),
        }),
        Err(cause) => Err(ConfigError::Unreadable {
            path: path.display().to_string(),
            cause: cause.to_string(),
        }),
    }
}

impl Config {
    pub fn from_text(text: &str) -> Config {
        Config {
            text: text.to_string(),
        }
    }

    /// Always `FILE`: the only name read.
    pub fn file(&self) -> &'static str {
        FILE
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The validated `[architecture]` contract; `None` when the file has no
    /// such section.
    pub fn contract(&self) -> Result<Option<Contract>, ContractError> {
        contract::parse(&self.text, FILE)
    }

    /// The validated `[size]` section; `None` when the file has no such
    /// section.
    pub fn size(&self) -> Result<Option<SizeConfig>, ConfigError> {
        parse_size(&self.text).map_err(ConfigError::Size)
    }
}

/// The `[size]` section: the thresholds of the size signals (ADR-0089).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SizeConfig {
    pub ceiling: usize,
    pub growth_lines: usize,
    pub growth_days: usize,
    pub function_lines: usize,
    pub group_lines: usize,
    /// Non-blank production shell lines in one directory that make it a
    /// finding (ADR-0109).
    pub shell_dir_lines: usize,
    /// The directory whose top-level modules are the package groups.
    pub package_root: Option<String>,
}

/// The largest line count a `[size]` threshold may take.
const MAX_SIZE_THRESHOLD: usize = 10_000_000;
/// The largest growth window: a hundred years.
const MAX_GROWTH_DAYS: usize = 36_500;

const SIZE_KEYS: [&str; 7] = [
    "ceiling",
    "growth_lines",
    "growth_days",
    "function_lines",
    "group_lines",
    "shell_dir_lines",
    "package_root",
];

fn parse_size(text: &str) -> Result<Option<SizeConfig>, String> {
    let document = Document::parse(text.to_string()).map_err(|cause| format!("{FILE}: {cause}"))?;
    let Some(section) = document.as_item().get("size") else {
        return Ok(None);
    };
    let line_of = |span: Option<std::ops::Range<usize>>| {
        span.map_or(1, |range| {
            1 + text.as_bytes()[..range.start.min(text.len())]
                .iter()
                .filter(|byte| **byte == b'\n')
                .count()
        })
    };
    let fail = |span, message: String| format!("{FILE}:{}: {message}", line_of(span));
    let table: &dyn TableLike = section
        .as_table_like()
        .ok_or_else(|| fail(section.span(), "`size` must be a table".to_string()))?;
    for (key, setting) in table.iter() {
        if !SIZE_KEYS.contains(&key) {
            return Err(fail(
                setting.span(),
                format!(
                    "unknown key `{key}` in `size` (known: {})",
                    SIZE_KEYS.join(", ")
                ),
            ));
        }
    }
    let count = |key: &str, default: usize, largest: usize| -> Result<usize, String> {
        let Some(setting) = table.get(key) else {
            return Ok(default);
        };
        setting
            .as_integer()
            .and_then(|number| usize::try_from(number).ok())
            .filter(|number| (1..=largest).contains(number))
            .ok_or_else(|| {
                fail(
                    setting.span(),
                    format!("`{key}` must be a positive integer of at most {largest}"),
                )
            })
    };
    let package_root = match table.get("package_root") {
        None => None,
        Some(setting) => {
            Some(package_root_of(setting).map_err(|message| fail(setting.span(), message))?)
        }
    };
    Ok(Some(SizeConfig {
        ceiling: count("ceiling", 1000, MAX_SIZE_THRESHOLD)?,
        growth_lines: count("growth_lines", 200, MAX_SIZE_THRESHOLD)?,
        growth_days: count("growth_days", 30, MAX_GROWTH_DAYS)?,
        function_lines: count("function_lines", 100, MAX_SIZE_THRESHOLD)?,
        group_lines: count("group_lines", 300, MAX_SIZE_THRESHOLD)?,
        shell_dir_lines: count("shell_dir_lines", 800, MAX_SIZE_THRESHOLD)?,
        package_root,
    }))
}

/// A relative directory inside the repository, without a trailing slash.
fn package_root_of(setting: &Item) -> Result<String, String> {
    let text = setting
        .as_str()
        .ok_or_else(|| "`package_root` must be a string".to_string())?;
    let trimmed = text.trim_end_matches('/');
    let escapes = trimmed.starts_with('/') || trimmed.split('/').any(|part| part == "..");
    if trimmed.is_empty() || escapes {
        return Err(
            "`package_root` must be a relative directory inside the repository".to_string(),
        );
    }
    Ok(trimmed.to_string())
}

/// The validation entry point: loads the configuration under `root` and
/// checks its `[architecture]` section.
pub fn validate(root: &Path) -> Result<Option<Contract>, ConfigError> {
    load(root)?.contract().map_err(ConfigError::Contract)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size_of(text: &str) -> Result<Option<SizeConfig>, ConfigError> {
        Config::from_text(text).size()
    }

    #[test]
    fn no_section_is_none() {
        assert_eq!(size_of("[architecture]\ncycles = true\n"), Ok(None));
    }

    #[test]
    fn empty_section_takes_the_decided_defaults() {
        let size = size_of("[size]\n").unwrap().unwrap();
        assert_eq!(
            (
                size.ceiling,
                size.growth_lines,
                size.growth_days,
                size.function_lines,
                size.group_lines,
                size.shell_dir_lines,
                size.package_root
            ),
            (1000, 200, 30, 100, 300, 800, None)
        );
    }

    #[test]
    fn declared_values_win() {
        let size = size_of("[size]\nceiling = 700\npackage_root = \"src/\"\n")
            .unwrap()
            .unwrap();
        assert_eq!(size.ceiling, 700);
        assert_eq!(size.package_root.as_deref(), Some("src"));
    }

    #[test]
    fn shell_dir_lines_takes_the_default_and_an_override() {
        let default = size_of("[size]\n").unwrap().unwrap();
        assert_eq!(default.shell_dir_lines, 800);
        let set = size_of("[size]\nshell_dir_lines = 50\n").unwrap().unwrap();
        assert_eq!(set.shell_dir_lines, 50);
    }

    #[test]
    fn invalid_sections_are_errors_naming_the_line() {
        for text in [
            "[size]\nceiling = 0\n",
            "[size]\nshell_dir_lines = 0\n",
            "[size]\nshell_dir_lines = \"many\"\n",
            "[size]\nshell_dir_lines = 10000001\n",
            "[size]\nceiling = 10000001\n",
            "[size]\ngrowth_days = 36501\n",
            "[size]\nceiling = \"big\"\n",
            "[size]\nunknown = 1\n",
            "[size]\npackage_root = \"../x\"\n",
            "[size]\npackage_root = \"\"\n",
            "size = 3\n",
        ] {
            let error = size_of(text).unwrap_err().to_string();
            assert!(error.starts_with("greenspotter.toml:"), "{text}: {error}");
        }
    }
}
