//! Shapes of the `ast-index --format json` output (see `docs/spikes/s2-ast-index.md`), the
//! checks that turn a raw run into JSON or a `BackendError`, and the SQL the adapter sends.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use uals_core::backend::BackendError;
use uals_core::types::SymbolKind;

use super::runner::CommandOutput;

/// How much of a non-JSON output an error message quotes.
const PREVIEW_CHARS: usize = 80;

/// Parses the stdout of a command that supports `--format json`.
///
/// A missing index is not an error for ast-index: it exits 0 and prints plain text. Output that
/// does not start with `{` or `[` is therefore either that text (`Unavailable`) or garbage
/// (`Failed`).
pub fn parse_json<T: DeserializeOwned>(command: &str, output: &CommandOutput) -> Result<T, BackendError> {
    let stdout = output.stdout.trim();
    if stdout.starts_with("Index not found") {
        return Err(missing_index());
    }
    if !output.success() {
        let stderr = output.stderr.trim();
        if stderr.contains("no such table") {
            return Err(missing_index());
        }
        let reason = stderr.lines().next().unwrap_or("no error text");
        return Err(BackendError::Failed(format!("ast-index {command} failed ({}): {reason}", output.exit_text())));
    }
    if !(stdout.starts_with('{') || stdout.starts_with('[')) {
        if stdout.contains("ast-index rebuild") {
            return Err(missing_index());
        }
        return Err(BackendError::Failed(format!("ast-index {command}: output is not JSON: {}", preview(stdout))));
    }
    serde_json::from_str(stdout)
        .map_err(|error| BackendError::Failed(format!("ast-index {command}: unparsable output: {error}")))
}

/// Whether `explore` ran and matched nothing. It says so in plain text, even with `--format json`.
pub fn found_no_symbols(output: &CommandOutput) -> bool {
    output.success() && output.stdout.trim_start().starts_with("explore: no symbols matched")
}

/// The error for a repository without an index. The orchestrator adds the repository name.
pub fn missing_index() -> BackendError {
    BackendError::Unavailable("ast-index has no index for this repository; run `ast-index rebuild` in it".into())
}

/// The first line of `text`, cut to [`PREVIEW_CHARS`] characters.
fn preview(text: &str) -> String {
    let line = text.lines().next().unwrap_or("");
    line.chars().take(PREVIEW_CHARS).collect()
}

/// Output of `symbol`.
#[derive(Debug, Deserialize)]
pub struct SymbolList {
    #[serde(default)]
    pub items: Vec<SymbolItem>,
}

/// One definition printed by `symbol`; `path` is relative to the project root.
#[derive(Debug, Deserialize)]
pub struct SymbolItem {
    pub name: String,
    #[serde(default)]
    pub kind: String,
    pub line: u32,
    pub path: String,
}

/// Output of `usages`.
#[derive(Debug, Deserialize)]
pub struct UsageList {
    #[serde(default)]
    pub items: Vec<UsageItem>,
    #[serde(default)]
    pub pagination: Pagination,
}

/// Paging flags of a list answer.
#[derive(Debug, Default, Deserialize)]
pub struct Pagination {
    #[serde(default)]
    pub truncated: bool,
}

/// One usage printed by `usages`; `test` marks a file in test code.
#[derive(Debug, Deserialize)]
pub struct UsageItem {
    pub line: u32,
    #[serde(default)]
    pub context: Option<String>,
    pub path: String,
    #[serde(default)]
    pub test: bool,
}

/// Output of `explore`: matching symbols plus the outlines of their files.
#[derive(Debug, Deserialize)]
pub struct Explore {
    #[serde(default)]
    pub symbols: Vec<ExploreSymbol>,
    #[serde(default)]
    pub files: Vec<ExploreFile>,
}

/// One symbol of an `explore` answer.
#[derive(Debug, Deserialize)]
pub struct ExploreSymbol {
    pub name: String,
    #[serde(default)]
    pub kind: String,
    pub line: u32,
    pub path: String,
    #[serde(default)]
    pub score: Option<f64>,
}

/// The outline of one file in an `explore` answer.
#[derive(Debug, Deserialize)]
pub struct ExploreFile {
    pub path: String,
    #[serde(default)]
    pub outline: Vec<OutlineEntry>,
}

/// One outline row; `end_line` is the last line of the symbol when known.
#[derive(Debug, Deserialize)]
pub struct OutlineEntry {
    pub name: String,
    pub line: u32,
    #[serde(default)]
    pub end_line: Option<u32>,
}

/// Output of `query`: the rows of the SQL answer.
#[derive(Debug, Deserialize)]
pub struct QueryResult<T> {
    #[serde(default = "Vec::new")]
    pub rows: Vec<T>,
}

/// One row of the symbol-extent SQL ([`spans_sql`]).
#[derive(Debug, Deserialize)]
pub struct SpanRow {
    pub path: String,
    pub name: String,
    #[serde(default)]
    pub kind: String,
    pub line: u32,
    #[serde(default)]
    pub end_line: Option<u32>,
}

/// One row of the definitions SQL ([`definitions_sql`]).
#[derive(Debug, Deserialize)]
pub struct DefinitionRow {
    pub path: String,
    pub name: String,
    #[serde(default)]
    pub kind: String,
    pub line: u32,
    #[serde(default)]
    pub container: Option<String>,
    #[serde(default)]
    pub signature: Option<String>,
}

/// The type a declaration belongs to, by name. `enclosing` is the innermost type around it as
/// ast-index records it; Rust gives `impl Store` or `impl Show for Store`, which mean `Store`. A Go
/// method lies outside its type, so its receiver in `signature` (`func (c *Cache) Stop()`) names it.
pub fn container_name(enclosing: Option<&str>, signature: Option<&str>) -> Option<String> {
    let bare = |text: &str| {
        let text = text.trim().trim_start_matches(['&', '*']);
        let text = text.split(['<', '[']).next().unwrap_or(text);
        Some(text.rsplit("::").next().unwrap_or(text).trim().to_owned()).filter(|name| !name.is_empty())
    };
    if let Some(enclosing) = enclosing {
        let Some(implemented) = enclosing.strip_prefix("impl").filter(|rest| rest.starts_with([' ', '<'])) else {
            return Some(enclosing.to_owned());
        };
        // `impl<T> Trait for Type<T>`: the generics after `impl`, then the type after ` for `.
        let implemented = skip_generics(implemented.trim_start());
        return bare(implemented.rsplit(" for ").next().unwrap_or(implemented));
    }
    let receiver = signature?.trim().strip_prefix("func (")?.split(')').next()?;
    bare(receiver.split_whitespace().last()?)
}

/// `text` without the `<...>` it starts with, nested ones included.
fn skip_generics(text: &str) -> &str {
    if !text.starts_with('<') {
        return text;
    }
    let mut depth = 0;
    for (at, c) in text.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return text[at + 1..].trim_start();
        }
    }
    text
}

/// The row of the index-state SQL ([`STATE_SQL`]).
#[derive(Debug, Deserialize)]
pub struct StateRow {
    #[serde(default)]
    pub updated: Option<String>,
    #[serde(default)]
    pub files: u64,
    #[serde(default)]
    pub symbols: u64,
}

/// One row of the file-stamp SQL ([`file_stamps_sql`]): the modification time (whole seconds)
/// and size the index recorded for a file.
#[derive(Debug, Deserialize)]
pub struct FileStampRow {
    pub path: String,
    #[serde(default)]
    pub mtime: Option<i64>,
    #[serde(default)]
    pub size: Option<u64>,
}

/// Maps ast-index's kind names to `SymbolKind`. `None` for rows that are not definitions:
/// imports and packages.
pub fn normalize_kind(kind: &str) -> Option<SymbolKind> {
    match kind.to_ascii_lowercase().as_str() {
        "import" | "package" => None,
        "class" => Some(SymbolKind::Class),
        "interface" => Some(SymbolKind::Interface),
        "object" => Some(SymbolKind::Object),
        "enum" => Some(SymbolKind::Enum),
        "typealias" | "type_alias" => Some(SymbolKind::TypeAlias),
        "function" | "procedure" => Some(SymbolKind::Function),
        "property" => Some(SymbolKind::Property),
        "constant" => Some(SymbolKind::Constant),
        _ => Some(SymbolKind::Other),
    }
}

/// SQL for every declaration named exactly `name`, imports and packages left out, with the
/// innermost type around it as `container`. ast-index leaves `parent_id` empty, so the container
/// is the type in the same file whose lines enclose the declaration and that starts last.
pub fn definitions_sql(name: &str) -> String {
    let name = name.replace('\'', "''");
    format!(
        "SELECT f.path AS path, s.name AS name, s.kind AS kind, s.line AS line, s.signature AS signature, \
         (SELECT c.name FROM symbols c WHERE c.file_id = s.file_id AND c.id <> s.id \
            AND c.kind IN ('class','interface','object','enum','struct','trait','protocol','impl','record') \
            AND c.line <= s.line AND COALESCE(c.end_line, c.line) >= s.line \
            ORDER BY c.line DESC LIMIT 1) AS container \
         FROM symbols s JOIN files f ON f.id = s.file_id \
         WHERE s.name = '{name}' AND s.kind NOT IN ('import','package') ORDER BY f.path, s.line"
    )
}

/// SQL for the symbol extents of the given project-relative paths.
pub fn spans_sql(paths: &[String]) -> String {
    let list: Vec<String> = paths.iter().map(|path| format!("'{}'", path.replace('\'', "''"))).collect();
    format!(
        "SELECT f.path AS path, s.name AS name, s.kind AS kind, s.line AS line, s.end_line AS end_line \
         FROM symbols s JOIN files f ON f.id = s.file_id WHERE f.path IN ({}) ORDER BY f.path, s.line",
        list.join(",")
    )
}

/// SQL for the extent rows of the given definitions, each a project-relative path, name and line.
pub fn definition_extents_sql(definitions: &[(&str, &str, u32)]) -> String {
    let quote = |text: &str| format!("'{}'", text.replace('\'', "''"));
    let list: Vec<String> =
        definitions.iter().map(|(path, name, line)| format!("({},{},{line})", quote(path), quote(name))).collect();
    format!(
        "SELECT f.path AS path, s.name AS name, s.kind AS kind, s.line AS line, s.end_line AS end_line \
         FROM symbols s JOIN files f ON f.id = s.file_id \
         WHERE (f.path, s.name, s.line) IN (VALUES {}) ORDER BY f.path, s.line",
        list.join(",")
    )
}

/// SQL for the recorded modification time and size of the given project-relative paths.
pub fn file_stamps_sql(paths: &[String]) -> String {
    let list: Vec<String> = paths.iter().map(|path| format!("'{}'", path.replace('\'', "''"))).collect();
    format!("SELECT path, mtime, size FROM files WHERE path IN ({})", list.join(","))
}

/// SQL for the index state: last update time (a string of milliseconds) and the counts.
pub const STATE_SQL: &str = "SELECT (SELECT value FROM metadata WHERE key = 'last_update_at') AS updated, \
     (SELECT COUNT(*) FROM files) AS files, (SELECT COUNT(*) FROM symbols) AS symbols";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_sql_escapes_quotes() {
        let sql = spans_sql(&["a/it's.kt".to_string(), "b.kt".to_string()]);
        assert!(sql.contains("IN ('a/it''s.kt','b.kt')"), "{sql}");
    }

    #[test]
    fn containers_are_type_names() {
        assert_eq!(container_name(Some("Store"), None).as_deref(), Some("Store"));
        assert_eq!(container_name(Some("impl Store"), None).as_deref(), Some("Store"));
        assert_eq!(container_name(Some("impl<T> fmt::Display for Wrapper<T>"), None).as_deref(), Some("Wrapper"));
        assert_eq!(container_name(Some("impl<K: Ord<K>> Map<K>"), None).as_deref(), Some("Map"));
        assert_eq!(container_name(Some("Implementation"), None).as_deref(), Some("Implementation"));
        assert_eq!(container_name(None, Some("func (c *Cache) Stop() {}")).as_deref(), Some("Cache"));
        assert_eq!(container_name(None, Some("func (l List[T]) Len() int")).as_deref(), Some("List"));
        assert_eq!(container_name(None, Some("func Stop() {}")), None);
        assert_eq!(container_name(None, None), None);
    }

    #[test]
    fn kinds_are_normalized() {
        assert_eq!(normalize_kind("class"), Some(SymbolKind::Class));
        assert_eq!(normalize_kind("typealias"), Some(SymbolKind::TypeAlias));
        assert_eq!(normalize_kind("procedure"), Some(SymbolKind::Function));
        assert_eq!(normalize_kind("annotation"), Some(SymbolKind::Other));
        assert_eq!(normalize_kind("import"), None);
        assert_eq!(normalize_kind("package"), None);
    }
}
