//! Tables in the docs of an imported request.

/// Marks a required one, explained below the table.
const REQUIRED: &str = " \\*";

/// A line of a table.
#[derive(Default)]
pub(crate) struct Row {
    pub name: String,
    /// Where a parameter goes.
    pub place: Option<String>,
    pub kind: String,
    pub required: bool,
    /// Allowed values, default and limits.
    pub values: String,
    pub description: String,
}

type Cell = fn(&Row) -> String;

/// A Markdown table below `title`, with the columns that say something;
/// empty if none but the first does.
pub(crate) fn table(title: &str, first: &str, rows: &[Row]) -> String {
    let content = lines(first, rows);
    if content.is_empty() {
        content
    } else {
        format!("{title}\n\n{content}")
    }
}

/// Like [`table`] without a title.
pub(crate) fn lines(first: &str, rows: &[Row]) -> String {
    let tells = |row: &Row| {
        [&row.kind, &row.values, &row.description]
            .iter()
            .any(|cell| !cell.is_empty())
    };
    if !rows.iter().any(tells) {
        return String::new();
    }
    let columns: [(&str, Cell); 5] = [
        (first, |row| {
            let mark = if row.required { REQUIRED } else { "" };
            format!("`{}`{mark}", row.name)
        }),
        ("In", |row| row.place.clone().unwrap_or_default()),
        ("Type", |row| row.kind.clone()),
        ("Values", |row| row.values.clone()),
        ("Description", |row| row.description.clone()),
    ];
    let used: Vec<_> = columns
        .into_iter()
        .filter(|(_, cell)| rows.iter().any(|row| !cell(row).is_empty()))
        .collect();
    let line = |cells: Vec<String>| format!("| {} |", cells.join(" | "));
    let mut lines = vec![
        line(used.iter().map(|(name, _)| (*name).to_owned()).collect()),
        line(used.iter().map(|_| "---".to_owned()).collect()),
    ];
    lines.extend(
        rows.iter()
            .map(|row| line(used.iter().map(|(_, cell)| escaped(&cell(row))).collect())),
    );
    if rows.iter().any(|row| row.required) {
        lines.extend([String::new(), format!("{} required", REQUIRED.trim())]);
    }
    lines.join("\n")
}

/// Text that stays within its cell.
fn escaped(text: &str) -> String {
    text.replace('|', "\\|")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
