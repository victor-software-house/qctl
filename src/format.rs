//! A ledger rewritten into the style it declares.
//!
//! Every rule here is named by an option in [`Style`] or by a rule `check`
//! already enforces. Nothing is inferred from how the file happens to look: a
//! ledger says how it wants to be written, and this makes it so.
//!
//! What it does not do is add anything nobody asked for. It removes whitespace
//! no one chose — a space at the end of a line, a second blank line, a file
//! that does not end in exactly one newline — and it never inserts a comment or
//! a key. It inserts a blank line only between rows, and only when
//! [`Style::row_spacing`] asks for one. It rewrites a string only into the
//! layout and quotes the style declares, and never changes its value.

use std::fs;

use anyhow::{Context, Result, bail};
use ctl_core::input::Input;
use serde_json::Value;

use crate::{
    cli::FmtArgs,
    document::{Document, KeyShape, must_still_parse, rename_row_keys},
    ledger::{Ledger, checked, resolve_path, schema_version},
    mutate::stamp,
    report::Report,
    schema::{ArchiveOrder, ArchivedTask, RowSpacing, Section, Style, VERSION},
};

/// The ledger as its own style says it should be written.
///
/// # Errors
///
/// Fails when the source is not YAML qctl can edit, when a style step cannot
/// be applied, or when the result would not parse.
pub fn normalized(source: &str, ledger: &Ledger) -> Result<String> {
    let style = &ledger.style;
    let mut document = Document::new(source.to_owned(), style)?;

    document.rewrite_scalars(ledger)?;
    if style.archive_order == ArchiveOrder::NewestFirst {
        document.reorder_rows("archive", &newest_first(ledger))?;
    }
    for section in Section::ALL {
        document.set_indent(section.key(), style.indent.into())?;
    }
    let order: Vec<&str> = style.section_order.iter().map(Section::key).collect();
    document.reorder_sections(&order)?;

    let mut source = document.into_source();
    if style.row_spacing == RowSpacing::BlankLine {
        source = separated(&source, style)?;
    }
    let source = tidied(&source);
    must_still_parse(&source)?;
    Ok(source)
}

/// A blank line put between every two rows of a list that follow each other
/// directly. A run of blank lines is left for [`tidied`] to collapse, and a
/// gap holding anything else is left alone. A row ending in a block scalar
/// that keeps its trailing lines is skipped: the blank line would join it.
fn separated(source: &str, style: &Style) -> Result<String> {
    let document = Document::new(source.to_owned(), style)?;
    let mut gaps: Vec<usize> = Section::ALL
        .iter()
        .flat_map(|section| {
            document
                .row_lines(section.key())
                .windows(2)
                .filter_map(|pair| {
                    let [prev, next] = pair else {
                        return None;
                    };
                    let kept = source.get(prev.clone()).is_some_and(ends_in_kept_block);
                    (prev.end == next.start && !kept).then_some(next.start)
                })
                .collect::<Vec<_>>()
        })
        .collect();
    gaps.sort_unstable();

    let mut out = String::with_capacity(source.len() + gaps.len());
    let mut copied = 0;
    for gap in gaps {
        if let Some(chunk) = source.get(copied..gap) {
            out.push_str(chunk);
        }
        out.push('\n');
        copied = gap;
    }
    if let Some(tail) = source.get(copied..) {
        out.push_str(tail);
    }
    Ok(out)
}

/// Whether a row's last value is a `|+` or `>+` block still open at its end.
fn ends_in_kept_block(row: &str) -> bool {
    let mut block: Option<BlockScalar> = None;
    for line in row.lines() {
        if let Some(scalar) = block {
            let indent = line.len() - line.trim_start().len();
            if line.trim().is_empty() || indent > scalar.indent {
                continue;
            }
        }
        block = if line.trim_start().starts_with('#') {
            None
        } else {
            block_scalar(line.trim_end())
        };
    }
    block.is_some_and(|scalar| scalar.keep_trailing)
}

/// The archive's ids, most recently completed first. Stamps share one zone and
/// one shape, so comparing their text compares their moments.
fn newest_first(ledger: &Ledger) -> Vec<String> {
    let mut rows: Vec<&ArchivedTask> = ledger.archive.iter().collect();
    rows.sort_by(|left, right| right.completed.cmp(&left.completed));
    rows.into_iter().map(|row| row.id.clone()).collect()
}

/// Whitespace nobody chose: a space at the end of a line, a second blank line,
/// a blank line between a list's key and its first row, and a file that does
/// not end in exactly one newline.
fn tidied(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut blank_run = 0;
    let mut line_context = LineContext::Normal;
    let mut block: Option<BlockScalar> = None;
    let mut block_blanks = Vec::new();
    let mut preserve_trailing_block_blanks = false;

    for raw in source.lines() {
        if let Some(scalar) = block {
            if raw.trim().is_empty() {
                block_blanks.push(raw);
                continue;
            }
            let content_indent = raw.len() - raw.trim_start().len();
            if content_indent > scalar.indent {
                push_verbatim_blanks(&mut out, &mut block_blanks);
                out.push_str(raw);
                out.push('\n');
                continue;
            }
            if scalar.keep_trailing {
                push_verbatim_blanks(&mut out, &mut block_blanks);
            } else {
                let count = block_blanks.len();
                block_blanks.clear();
                for _ in 0..count {
                    push_blank(&mut out, &mut blank_run, line_context);
                }
            }
            block = None;
        }

        let line = raw.trim_end();
        if line.is_empty() {
            push_blank(&mut out, &mut blank_run, line_context);
            continue;
        }
        blank_run = 0;
        line_context = if line.ends_with(':') && !line.starts_with(char::is_whitespace) {
            LineContext::AfterKey
        } else {
            LineContext::Normal
        };
        out.push_str(line);
        out.push('\n');
        block = block_scalar(line);
    }

    if let Some(scalar) = block {
        if scalar.keep_trailing && !block_blanks.is_empty() {
            preserve_trailing_block_blanks = true;
            push_verbatim_blanks(&mut out, &mut block_blanks);
        } else {
            for _ in block_blanks {
                push_blank(&mut out, &mut blank_run, line_context);
            }
        }
    }
    if !preserve_trailing_block_blanks {
        while out
            .strip_suffix('\n')
            .is_some_and(|rest| rest.ends_with('\n'))
        {
            out.pop();
        }
    }
    out
}

#[derive(Clone, Copy)]
struct BlockScalar {
    indent: usize,
    keep_trailing: bool,
}

fn block_scalar(line: &str) -> Option<BlockScalar> {
    let trimmed = line.trim_start();
    let content = trimmed.strip_prefix("- ").unwrap_or(trimmed);
    let token = content
        .rsplit_once(':')
        .map_or(content, |(_, value)| value)
        .trim();
    let mut characters = token.chars();
    if !matches!(characters.next(), Some('|' | '>')) {
        return None;
    }
    let mut saw_indent = false;
    let mut saw_chomp = false;
    for character in characters {
        match character {
            '1'..='9' if !saw_indent => saw_indent = true,
            '+' | '-' if !saw_chomp => saw_chomp = true,
            _ => return None,
        }
    }
    Some(BlockScalar {
        indent: line.len() - trimmed.len(),
        keep_trailing: token.contains('+'),
    })
}

fn push_verbatim_blanks(out: &mut String, blanks: &mut Vec<&str>) {
    for blank in blanks.drain(..) {
        out.push_str(blank);
        out.push('\n');
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum LineContext {
    Normal,
    AfterKey,
}

fn push_blank(out: &mut String, blank_run: &mut usize, context: LineContext) {
    *blank_run += 1;
    if *blank_run == 1 && context == LineContext::Normal {
        out.push('\n');
    }
}

/// `qctl fmt`: write the ledger in its declared style, or with `--check` say
/// what is not in it and leave the file alone. An older file is upgraded
/// first: schema 3's scalar `notes` become lists of paragraphs, each horizon
/// row's `kind` key becomes `reason`, and `schema_version` is set to the
/// current version.
///
/// # Errors
///
/// Fails when the file cannot be read or written, when an older file cannot
/// be upgraded, when a run that writes finds no `style.timezone`, when the
/// ledger is not
/// [`checked`], or when it cannot be
/// [`normalized`].
pub fn run(args: &FmtArgs) -> Result<Report> {
    let path = resolve_path(&args.ledger);
    let original = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    let source = upgrade(&original)?;
    let ledger =
        checked(&Input::new(path.display().to_string(), source.as_str()).with_source_context())?;
    if !args.check {
        stamp::zone(&path, &ledger)?;
    }
    let wanted = normalized(&source, &ledger)?;

    if original == wanted {
        return Ok(Report::Formatted {
            path: path.display().to_string(),
            changed: false,
            check: args.check,
            differences: Vec::new(),
        });
    }
    let differences = changes(&original, &wanted);
    if !args.check {
        fs::write(&path, wanted).with_context(|| format!("write {}", path.display()))?;
    }
    Ok(Report::Formatted {
        path: path.display().to_string(),
        changed: true,
        check: args.check,
        differences,
    })
}

/// Which lines `fmt` would change, by number, so `--check` says where to look
/// rather than only that something is wrong.
fn changes(source: &str, wanted: &str) -> Vec<String> {
    let (from, to): (Vec<&str>, Vec<&str>) = (source.lines().collect(), wanted.lines().collect());
    if from.len() != to.len() {
        return vec![format!("{} lines, would be {}", from.len(), to.len())];
    }
    from.iter()
        .zip(&to)
        .enumerate()
        .filter(|(_, (before, after))| before != after)
        .map(|(at, (before, after))| format!("line {}: {:?} would be {:?}", at + 1, before, after))
        .collect()
}

/// An older ledger becomes the current version. Schema 3's scalar `notes`
/// are split on blank-line paragraphs. Schemas 3 to 5 call a horizon row's
/// reason `kind`, which 6 renamed, and nothing else in them needs to change.
/// A current-version file is returned unchanged. Other versions are refused.
fn upgrade(source: &str) -> Result<String> {
    match peek_schema_version(source) {
        Some(version) if version == u64::from(VERSION) => Ok(source.to_owned()),
        Some(3) => to_current(&rewrite_v3_notes(source)?),
        Some(4 | 5) => to_current(source),
        Some(version) => {
            bail!("schema_version {version} must be {VERSION} (or 3, 4, or 5, which fmt upgrades)")
        }
        None => Ok(source.to_owned()),
    }
}

/// Rename each horizon row's `kind` to `reason` where it is written, and set
/// the current version.
fn to_current(source: &str) -> Result<String> {
    let renamed = rename_row_keys(source, "horizon", "kind", "reason")?;
    let style = declared_style(&renamed)?;
    let mut document = Document::new(renamed, &style)?;
    document.set("schema_version", &VERSION)?;
    Ok(document.into_source())
}

/// The `style` block of a ledger not yet read as the current version.
fn declared_style(source: &str) -> Result<Style> {
    let parsed: Value = Input::new("tasks.yaml", source).parse()?;
    parsed.get("style").map_or_else(
        || Ok(Style::default()),
        |style| serde_json::from_value(style.clone()).context("read the style block"),
    )
}

fn peek_schema_version(source: &str) -> Option<u64> {
    schema_version(&Input::new("tasks.yaml", source))
}

fn rewrite_v3_notes(source: &str) -> Result<String> {
    let parsed: Value = Input::new("tasks.yaml", source).parse()?;
    let mut document = Document::new(source.to_owned(), &declared_style(source)?)?;
    for section in ["queue", "archive", "horizon"] {
        let Some(rows) = parsed.get(section).and_then(Value::as_array) else {
            continue;
        };
        for (index, row) in rows.iter().enumerate() {
            let Some(notes) = row.get("notes") else {
                continue;
            };
            if document.row_key_shape(section, index, "notes") != Some(KeyShape::Scalar) {
                continue;
            }
            let Some(text) = notes.as_str() else {
                continue;
            };
            let items = paragraphs(text);
            if items.is_empty() {
                document.remove_row_key(section, index, "notes")?;
            } else {
                document.replace_row_notes(section, index, &items)?;
            }
        }
    }
    Ok(document.into_source())
}

fn paragraphs(notes: &str) -> Vec<String> {
    notes
        // ast-grep-ignore: no-escaped-newline -- TODO(QCTL-064)
        .split("\n\n")
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::{block_scalar, tidied};

    #[test]
    fn tidied_keeps_block_scalar_contents_opaque() {
        // ast-grep-ignore: no-escaped-newline -- TODO(QCTL-064)
        let source = "notes:\n  - |2+\n      leading  \n      \n\n    next\narchive: []\n\n\n";
        // ast-grep-ignore: no-escaped-newline -- TODO(QCTL-064)
        let expected = "notes:\n  - |2+\n      leading  \n      \n\n    next\narchive: []\n";
        assert_eq!(tidied(source), expected);
    }

    #[test]
    fn block_scalar_detection_accepts_indent_and_chomp_indicators() {
        let source = indoc! {"
            notes:
              - |2-
                literal
              - >2+
                folded
        "};
        assert_eq!(tidied(source), source);
    }

    #[test]
    fn tidied_collapses_trailing_blanks_after_a_stripped_block() {
        // ast-grep-ignore: no-escaped-newline -- TODO(QCTL-064)
        let source = "notes:\n  - |2-\n    literal\n\n\narchive: []\n";
        // ast-grep-ignore: no-escaped-newline -- TODO(QCTL-064)
        let expected = "notes:\n  - |2-\n    literal\n\narchive: []\n";
        assert_eq!(tidied(source), expected);
    }

    #[test]
    fn plain_scalars_ending_in_indicator_characters_are_not_blocks() {
        assert!(block_scalar("title: literal |").is_none());
        assert!(block_scalar("  - literal >").is_none());
        assert!(block_scalar("title: >2-").is_some());
        assert!(block_scalar("  - |2+").is_some());
    }
}
