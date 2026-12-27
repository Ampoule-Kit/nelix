//! The breakpoints of all files. An open document holds its own, so that they follow edits.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

use nelix_core::{ChangeSet, Rope, line_tracking::track_line};

use crate::{Document, Editor};

/// Identifies a breakpoint, also after it moved or others were removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BreakpointKey(usize);

#[derive(Debug, Clone)]
pub struct Breakpoint {
    key: BreakpointKey,
    /// The debugger's own identifier.
    pub id: Option<usize>,
    pub verified: bool,
    pub message: Option<String>,

    pub line: usize,
    /// The line that the debugger knows, which edits don't change.
    pub debugger_line: Option<usize>,
    pub column: Option<usize>,
    pub condition: Option<String>,
    pub hit_condition: Option<String>,
    pub log_message: Option<String>,
}

impl Breakpoint {
    pub fn new(line: usize) -> Self {
        static NEXT_KEY: AtomicUsize = AtomicUsize::new(0);
        Self {
            key: BreakpointKey(NEXT_KEY.fetch_add(1, Ordering::Relaxed)),
            id: None,
            verified: false,
            message: None,
            line,
            debugger_line: None,
            column: None,
            condition: None,
            hit_condition: None,
            log_message: None,
        }
    }

    pub fn key(&self) -> BreakpointKey {
        self.key
    }

    /// Goes to the line that the debugger reports. If edits moved the breakpoint since the
    /// debugger last heard of it, it stays as far from that line.
    pub fn set_debugger_line(&mut self, line: usize) {
        let known = self.debugger_line.replace(line).unwrap_or(self.line);
        self.line = (line + self.line).saturating_sub(known);
    }
}

impl Document {
    pub fn breakpoints(&self) -> &[Breakpoint] {
        &self.breakpoints
    }

    /// Moves the breakpoints along with their lines after `changes` to `old_text`.
    pub(crate) fn map_breakpoints(&mut self, old_text: &Rope, changes: &ChangeSet) {
        if self.breakpoints.is_empty() {
            return;
        }
        let new_text = self.text().clone();
        let (old, new) = (old_text.slice(..), new_text.slice(..));
        // Lines that are joined keep one breakpoint, but a debugger may have put several on one
        // line.
        let mut old_lines = HashMap::new();
        self.breakpoints.retain_mut(|breakpoint| {
            let old_line = breakpoint.line;
            let Some(line) = track_line(old, new, changes, old_line) else {
                return false;
            };
            breakpoint.line = line;
            *old_lines.entry(line).or_insert(old_line) == old_line
        });
    }
}

/// Gives a document that now has a path the breakpoints that were set in its file.
pub(crate) fn take_closed_breakpoints(
    closed: &mut HashMap<PathBuf, Vec<Breakpoint>>,
    doc: &mut Document,
) {
    let breakpoints = doc.path().and_then(|path| closed.remove(path));
    if let Some(breakpoints) = breakpoints
        && doc.breakpoints.is_empty()
    {
        doc.breakpoints = breakpoints;
    }
}

impl Editor {
    /// The breakpoints in the file at `path`, which doesn't have to be open.
    pub fn breakpoints(&self, path: &Path) -> &[Breakpoint] {
        match self.document_by_path(path) {
            Some(doc) => &doc.breakpoints,
            None => self.closed_breakpoints.get(path).map_or(&[], Vec::as_slice),
        }
    }

    pub fn breakpoints_mut(&mut self, path: &Path) -> &mut Vec<Breakpoint> {
        match self.document_id_by_path(path) {
            Some(id) => &mut crate::doc_mut!(self, &id).breakpoints,
            None => self
                .closed_breakpoints
                .entry(path.to_path_buf())
                .or_default(),
        }
    }

    /// Every file with breakpoints.
    pub fn all_breakpoints(&self) -> impl Iterator<Item = (&Path, &[Breakpoint])> {
        let open = self
            .documents()
            .filter_map(|doc| Some((doc.path()?, doc.breakpoints())));
        let closed = self
            .closed_breakpoints
            .iter()
            .map(|(path, breakpoints)| (path.as_path(), breakpoints.as_slice()));
        open.chain(closed)
            .filter(|(_, breakpoints)| !breakpoints.is_empty())
    }

    pub(crate) fn all_breakpoints_mut(&mut self) -> impl Iterator<Item = &mut Vec<Breakpoint>> {
        self.documents
            .values_mut()
            .map(|doc| &mut doc.breakpoints)
            .chain(self.closed_breakpoints.values_mut())
    }
}
