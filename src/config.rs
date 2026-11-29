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
    /// The directory whose top-level modules are the package groups.
    pub package_root: Option<String>,
}

const SIZE_KEYS: [&str; 6] = [
    "ceiling",
    "growth_lines",
    "growth_days",
    "function_lines",
    "group_lines",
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
    for (key, item) in table.iter() {
        if !SIZE_KEYS.contains(&key) {
            return Err(fail(
                item.span(),
                format!(
                    "unknown key `{key}` in `size` (known: {})",
                    SIZE_KEYS.join(", ")
                ),
            ));
        }
    }
    let count = |key: &str, default: usize| -> Result<usize, String> {
        let Some(item) = table.get(key) else {
            return Ok(default);
        };
        item.as_integer()
            .and_then(|number| usize::try_from(number).ok())
            .filter(|number| *number > 0)
            .ok_or_else(|| fail(item.span(), format!("`{key}` must be a positive integer")))
    };
    let package_root = match table.get("package_root") {
        None => None,
        Some(item) => Some(package_root_of(item).map_err(|message| fail(item.span(), message))?),
    };
    Ok(Some(SizeConfig {
        ceiling: count("ceiling", 1000)?,
        growth_lines: count("growth_lines", 200)?,
        growth_days: count("growth_days", 30)?,
        function_lines: count("function_lines", 100)?,
        group_lines: count("group_lines", 300)?,
        package_root,
    }))
}

/// A relative directory inside the repository, without a trailing slash.
fn package_root_of(item: &Item) -> Result<String, String> {
    let text = item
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
                size.package_root
            ),
            (1000, 200, 30, 100, 300, None)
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
    fn invalid_sections_are_errors_naming_the_line() {
        for text in [
            "[size]\nceiling = 0\n",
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
