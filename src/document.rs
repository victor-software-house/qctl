//! A ledger as the text somebody wrote, edited where it must change and copied
//! everywhere else.
//!
//! [`yamled`] does the editing: it finds each node by path, moves a row with
//! the comments it owns, closes a list that loses its last row, and keeps a
//! rewritten list in the style it was written in. What stays here is the
//! ledger's vocabulary: sections, rows found by id, and how a list item is
//! written, in the layout and quotes the ledger's `style` declares.

mod notes;
mod rows;
mod scalars;

use std::{cmp::Reverse, ops::Range};

use anyhow::{Context, Result, bail};
use ctl_core::input::Input;
use serde::Serialize;
use yamled::{
    Document as YamlDocument, Path, Position, Quotes as YamlQuotes, Segment, Spacing, Style,
    TextStyle,
};

use crate::schema::{self, ListLayout, Quotes};

/// A ledger's text, parsed so it can be edited in place.
#[derive(Debug)]
pub struct Document {
    yaml: YamlDocument,
    layout: ListLayout,
}

/// One change to a row's fields.
#[derive(Clone, Debug)]
pub enum Change {
    /// A value written in place, or added at the end of the row.
    Set {
        /// The row key.
        key: String,
        /// Its new value.
        content: serde_json::Value,
    },
    /// A key taken off the row.
    Unset {
        /// The row key.
        key: String,
    },
    /// A list of strings rewritten. Items appended to a block list are added
    /// after the ones already written, so those keep their bytes.
    List {
        /// The row key.
        key: String,
        /// The items as the ledger holds them.
        before: Vec<String>,
        /// The items to write.
        after: Vec<String>,
    },
    /// A list of strings written whole, whatever the row held before. An
    /// empty list is written as `[]`.
    Entries {
        /// The row key.
        key: String,
        /// The entries to write.
        entries: Vec<String>,
    },
}

impl Change {
    /// Write `content` under `key`.
    pub fn set(key: &str, content: impl Into<serde_json::Value>) -> Self {
        Self::Set {
            key: key.to_owned(),
            content: content.into(),
        }
    }

    /// Take `key` off the row.
    #[must_use]
    pub fn unset(key: &str) -> Self {
        Self::Unset {
            key: key.to_owned(),
        }
    }

    /// Write `entries` as the whole of `key`'s list.
    #[must_use]
    pub fn entries(key: &str, entries: &[String]) -> Self {
        Self::Entries {
            key: key.to_owned(),
            entries: entries.to_vec(),
        }
    }
}

impl Document {
    /// A ledger's text, written in the list-item layout and the quotes its
    /// `style` declares. A row added to a list whose own rows do not settle
    /// its spacing is set off by a blank line, as every ledger qctl writes.
    ///
    /// # Errors
    ///
    /// Fails when the text is not YAML qctl can edit.
    pub fn new(source: String, style: &schema::Style) -> Result<Self> {
        let yaml = YamlDocument::parse(source)
            .context("this ledger is not YAML qctl can edit")?
            .with_spacing(Spacing::Blank)
            .with_quotes(quotes(style.quotes));
        Ok(Self {
            yaml,
            layout: style.list_layout,
        })
    }

    /// The edited text.
    #[must_use]
    pub fn into_source(self) -> String {
        self.yaml.into_string()
    }

    /// Put the lists in the order these names give, each with the comments it
    /// owns. A list the file does not have is skipped; everything that is not
    /// a list stays in its slot. A file already in that order is left alone.
    ///
    /// # Errors
    ///
    /// Fails when yamled cannot move a list.
    pub fn reorder_sections(&mut self, order: &[&str]) -> Result<()> {
        let wanted: Vec<&str> = order
            .iter()
            .copied()
            .filter(|name| self.yaml.node(&section(name)).is_some())
            .collect();
        let mut written: Vec<(usize, &str)> = wanted
            .iter()
            .filter_map(|name| Some((self.yaml.locate(&section(name))?.start, *name)))
            .collect();
        written.sort_unstable();
        if written
            .iter()
            .map(|(_, name)| *name)
            .eq(wanted.iter().copied())
        {
            return Ok(());
        }
        let present: Vec<Segment> = wanted
            .iter()
            .map(|name| Segment::Key((*name).to_owned()))
            .collect();
        self.yaml
            .reorder(&Path::root(), &present)
            .context("reorder the lists")
    }

    /// Move every row of a section to sit this far under its key. A section
    /// with no rows has nothing to move.
    ///
    /// # Errors
    ///
    /// Fails when yamled cannot re-indent the rows.
    pub fn set_indent(&mut self, name: &str, indent: usize) -> Result<()> {
        let path = section(name);
        let current = self
            .yaml
            .node(&path)
            .filter(|list| list.style() == Style::BlockSequence && !list.is_empty())
            .and_then(|_| self.yaml.locate(&path.clone().index(0)))
            .and_then(|first| {
                let source = self.yaml.as_str();
                let line_start = source
                    .get(..first.start)
                    .and_then(|before| before.rfind('\n'))
                    .map_or(0, |at| at.saturating_add(1));
                source
                    .get(line_start..)
                    .map(|line| line.len() - line.trim_start().len())
            });
        if current.is_none_or(|existing| existing == indent) {
            return Ok(());
        }
        self.yaml
            .reindent(&path, indent)
            .with_context(|| format!("re-indent {name}"))
    }

    /// Replace a top-level value, leaving its line where it was.
    ///
    /// # Errors
    ///
    /// Fails when the file has no such key or the value does not serialize.
    pub fn set<T: Serialize + ?Sized>(&mut self, key: &str, value: &T) -> Result<()> {
        self.yaml
            .replace(&section(key), value)
            .with_context(|| format!("write {key}"))
    }

    /// Whether this row has `key`, and whether its value is a sequence.
    #[must_use]
    pub fn row_key_shape(&self, name: &str, index: usize, key: &str) -> Option<KeyShape> {
        let node = self.yaml.node(&section(name).index(index).key(key))?;
        Some(match node.style() {
            Style::BlockSequence | Style::FlowSequence => KeyShape::Sequence,
            Style::Plain
            | Style::SingleQuoted
            | Style::DoubleQuoted
            | Style::Literal
            | Style::Folded
            | Style::Alias
            | Style::BlockMapping
            | Style::FlowMapping
            | _ => KeyShape::Scalar,
        })
    }

    /// Drop a key from a row that is still in the file.
    ///
    /// # Errors
    ///
    /// Fails when the row or its key is not in the file.
    pub fn remove_row_key(&mut self, name: &str, index: usize, key: &str) -> Result<()> {
        self.yaml
            .remove(&section(name).index(index).key(key))
            .with_context(|| format!("remove {key} from {name}[{index}]"))
    }

    /// Write a row's notes as a list, through the one item writer. Used by
    /// `fmt` when rewriting a v3 scalar `notes`.
    ///
    /// # Errors
    ///
    /// Fails when the row has no `notes` or a note cannot be written.
    pub fn replace_row_notes(&mut self, name: &str, index: usize, items: &[String]) -> Result<()> {
        let path = section(name).index(index).key("notes");
        self.yaml
            .replace(&path, &NO_ITEMS)
            .context("empty the notes")?;
        self.push_entries(&path, "notes", items)
    }

    /// Apply field changes to one row.
    ///
    /// # Errors
    ///
    /// Fails when the row is not in the file or yamled refuses a change.
    pub fn revise(&mut self, name: &str, index: usize, changes: &[Change]) -> Result<()> {
        let row = section(name).index(index);
        for change in changes {
            match change {
                Change::Set { key, content } => self.write_field(&row, key, content)?,
                Change::Unset { key } => self.drop_field(&row, key)?,
                Change::List { key, before, after } => {
                    self.write_list(&row, key, before, after)?;
                }
                Change::Entries { key, entries } => self.write_entries(&row, key, entries)?,
            }
        }
        Ok(())
    }

    fn write_field(&mut self, row: &Path, key: &str, value: &serde_json::Value) -> Result<()> {
        let path = row.clone().key(key);
        if self.yaml.node(&path).is_some() {
            self.yaml.replace(&path, value)
        } else {
            self.yaml.insert(row, key, value, Position::End)
        }
        .with_context(|| format!("write {key}"))
    }

    fn drop_field(&mut self, row: &Path, key: &str) -> Result<()> {
        let path = row.clone().key(key);
        if self.yaml.node(&path).is_none() {
            return Ok(());
        }
        self.yaml
            .remove(&path)
            .with_context(|| format!("remove {key}"))
    }

    fn write_list(
        &mut self,
        row: &Path,
        key: &str,
        before: &[String],
        after: &[String],
    ) -> Result<()> {
        if after.is_empty() {
            self.drop_field(row, key)
        } else {
            let path = row.clone().key(key);
            let appended = self
                .yaml
                .node(&path)
                .is_some_and(|list| list.style() == Style::BlockSequence)
                && after.starts_with(before);
            match appended.then(|| after.get(before.len()..)).flatten() {
                Some(added) => self.push_entries(&path, key, added),
                None => self.write_entries(row, key, after),
            }
        }
    }

    /// Write `entries` as the whole of a row's `key` list. A flow list stays a
    /// flow list, written by yamled in its own layout; any other list is
    /// emptied and filled again one item at a time.
    fn write_entries(&mut self, row: &Path, key: &str, entries: &[String]) -> Result<()> {
        let path = row.clone().key(key);
        match self.yaml.node(&path).map(|list| list.style()) {
            None => self
                .yaml
                .insert(row, key, &NO_ITEMS, Position::End)
                .with_context(|| format!("add {key}"))?,
            Some(Style::FlowSequence) => {
                return self
                    .yaml
                    .replace(&path, entries)
                    .with_context(|| format!("write {key}"));
            }
            Some(_) => self
                .yaml
                .replace(&path, &NO_ITEMS)
                .with_context(|| format!("empty {key}"))?,
        }
        self.push_entries(&path, key, entries)
    }

    /// The one writer of a row's list items, in the declared layout. Under
    /// `line`, a note holding line breaks, which only a file written before
    /// that rule can carry, is written one item per line by
    /// [`notes::lines`].
    fn push_entries(&mut self, path: &Path, key: &str, entries: &[String]) -> Result<()> {
        let layout = self.layout;
        let written: Vec<&str> = match layout {
            ListLayout::Line if key == "notes" => {
                entries.iter().flat_map(|note| notes::lines(note)).collect()
            }
            ListLayout::Line | ListLayout::Auto => entries.iter().map(String::as_str).collect(),
        };
        self.tight(|yaml| {
            written
                .iter()
                .try_for_each(|item| yaml.push_text(path, item, text_style(layout)))
                .with_context(|| format!("add to {key}"))
        })
    }

    /// Run an edit with items added tight: only rows are set off by a blank
    /// line, and a row's own lists never are.
    fn tight<R>(&mut self, edit: impl FnOnce(&mut YamlDocument) -> R) -> R {
        let mut yaml = self.yaml.clone().with_spacing(Spacing::Tight);
        let result = edit(&mut yaml);
        self.yaml = yaml.with_spacing(Spacing::Blank);
        result
    }
}

/// An empty list, for a key that is about to be filled.
const NO_ITEMS: [&str; 0] = [];

/// The yamled layout a list item is written in.
fn text_style(layout: ListLayout) -> TextStyle {
    match layout {
        ListLayout::Line => TextStyle::Line,
        ListLayout::Auto => TextStyle::Auto,
    }
}

/// The yamled quotes a ledger's strings are written in.
fn quotes(quotes: Quotes) -> YamlQuotes {
    match quotes {
        Quotes::Auto => YamlQuotes::Auto,
        Quotes::Single => YamlQuotes::Single,
        Quotes::Double => YamlQuotes::Double,
    }
}

/// How a row field is written.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyShape {
    /// A string, number, or folded/literal scalar.
    Scalar,
    /// A block or flow sequence.
    Sequence,
}

/// The path of a top-level key.
fn section(name: &str) -> Path {
    Path::root().key(name)
}

/// `source` with the key `from` renamed to `to` on every row of the `name`
/// list. Each key is rewritten where it is written, so its value, its quotes,
/// and every comment keep their bytes. Used by `fmt` when it upgrades a ledger
/// whose horizon rows still say `kind`.
///
/// # Errors
///
/// Fails when `source`, or the text with the keys renamed, is not YAML qctl
/// can edit.
pub fn rename_row_keys(source: &str, name: &str, from: &str, to: &str) -> Result<String> {
    let yaml = YamlDocument::parse(source).context("this ledger is not YAML qctl can edit")?;
    let rows = yaml.node(&section(name)).map_or(0, |list| list.len());
    let mut keys: Vec<Range<usize>> = (0..rows)
        .filter_map(|index| yaml.node(&section(name).index(index).key(from))?.key())
        .map(|key| key.start..key.end)
        .collect();
    keys.sort_unstable_by_key(|key| Reverse(key.start));
    let mut renamed = source.to_owned();
    for key in keys {
        renamed.replace_range(key, to);
    }
    YamlDocument::parse(renamed.as_str())
        .with_context(|| format!("rename {name} key {from} to {to}"))?;
    Ok(renamed)
}

/// Fail rather than write something the next verb cannot read.
///
/// # Errors
///
/// Fails when `source` is not valid YAML.
pub fn must_still_parse(source: &str) -> Result<()> {
    if Input::new("tasks.yaml", source)
        .parse::<serde_json::Value>()
        .is_err()
    {
        bail!("this edit would leave a file that is not valid YAML");
    }
    Ok(())
}
