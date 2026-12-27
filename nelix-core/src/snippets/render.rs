use std::ops::{Index, IndexMut};
use std::path::PathBuf;
use std::sync::Arc;

use nelix_stdx::Range;
use ropey::{Rope, RopeSlice};
use smallvec::SmallVec;

use crate::indent::{IndentStyle, normalize_indentation};
use crate::movement::Direction;
use crate::snippets::TabstopIdx;
use crate::snippets::elaborate;
use crate::snippets::{Snippet, SnippetElement, Surroundings, Transform};
use crate::{Selection, Tendril, Transaction, selection};

#[derive(Debug, Clone, PartialEq)]
pub enum TabstopKind {
    Choice { choices: Arc<[Tendril]> },
    Placeholder,
    Empty,
    Transform(Arc<Transform>),
}

#[derive(Debug, PartialEq)]
pub struct Tabstop {
    pub ranges: SmallVec<[Range; 1]>,
    pub parent: Option<TabstopIdx>,
    pub kind: TabstopKind,
}

impl Tabstop {
    pub fn has_placeholder(&self) -> bool {
        matches!(
            self.kind,
            TabstopKind::Choice { .. } | TabstopKind::Placeholder
        )
    }

    pub fn selection(
        &self,
        direction: Direction,
        primary_idx: usize,
        snippet_ranges: usize,
    ) -> Selection {
        Selection::new(
            self.ranges
                .iter()
                .map(|&range| {
                    let mut range = selection::Range::new(range.start, range.end);
                    if direction == Direction::Backward {
                        range = range.flip()
                    }
                    range
                })
                .collect(),
            primary_idx * (self.ranges.len() / snippet_ranges),
        )
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct RenderedSnippet {
    pub tabstops: Vec<Tabstop>,
    pub ranges: Vec<Range>,
    /// See [`Snippet::invalid_transform`].
    pub invalid_transform: Option<Tendril>,
}

impl RenderedSnippet {
    pub fn first_selection(&self, direction: Direction, primary_idx: usize) -> Selection {
        self.tabstops[0].selection(direction, primary_idx, self.ranges.len())
    }
}

impl Index<TabstopIdx> for RenderedSnippet {
    type Output = Tabstop;
    fn index(&self, index: TabstopIdx) -> &Tabstop {
        &self.tabstops[index.0]
    }
}

impl IndexMut<TabstopIdx> for RenderedSnippet {
    fn index_mut(&mut self, index: TabstopIdx) -> &mut Tabstop {
        &mut self.tabstops[index.0]
    }
}

impl Snippet {
    pub fn prepare_render(&self) -> RenderedSnippet {
        let tabstops =
            self.tabstops()
                .map(|tabstop| Tabstop {
                    ranges: SmallVec::new(),
                    parent: tabstop.parent,
                    kind: match &tabstop.kind {
                        elaborate::TabstopKind::Choice { choices } => TabstopKind::Choice {
                            choices: choices.clone(),
                        },
                        // start out as empty: the first non-empty placeholder will change this to
                        // a placeholder automatically
                        elaborate::TabstopKind::Empty
                        | elaborate::TabstopKind::Placeholder { .. } => TabstopKind::Empty,
                        elaborate::TabstopKind::Transform(transform) => {
                            TabstopKind::Transform(transform.clone())
                        }
                    },
                })
                .collect();
        RenderedSnippet {
            tabstops,
            ranges: Vec::new(),
            invalid_transform: self.invalid_transform().cloned(),
        }
    }

    pub fn render_at(
        &self,
        snippet: &mut RenderedSnippet,
        indent: RopeSlice<'_>,
        at_newline: bool,
        surroundings: Surroundings<'_>,
        ctx: &SnippetRenderCtx,
        pos: usize,
    ) -> (Tendril, usize) {
        let mut ctx = SnippetRender {
            dst: snippet,
            src: self,
            indent,
            text: Tendril::new(),
            off: pos,
            surroundings,
            ctx,
            at_newline,
        };
        ctx.render_elements(self.elements());
        let end = ctx.off;
        let text = ctx.text;
        snippet.ranges.push(Range { start: pos, end });
        (text, end - pos)
    }

    pub fn render(
        &self,
        doc: &Rope,
        selection: &Selection,
        change_range: impl FnMut(&selection::Range) -> (usize, usize),
        ctx: &SnippetRenderCtx,
    ) -> (Transaction, Selection, RenderedSnippet) {
        let mut snippet = self.prepare_render();
        let mut off = 0;
        let (transaction, selection) = Transaction::change_by_selection_ignore_overlapping(
            doc,
            selection,
            change_range,
            |replacement_start, replacement_end| {
                let line_idx = doc.char_to_line(replacement_start);
                let line_start = doc.line_to_char(line_idx);
                let prefix = doc.slice(line_start..replacement_start);
                let indent_len = prefix.chars().take_while(|c| c.is_whitespace()).count();
                let indent = prefix.slice(..indent_len);
                let at_newline = indent_len == replacement_start - line_start;

                let (replacement, replacement_len) = self.render_at(
                    &mut snippet,
                    indent,
                    at_newline,
                    Surroundings {
                        text: doc.slice(..),
                        // The replaced text ends at the cursor, or in the word at the cursor.
                        cursor_char: replacement_end,
                        path: ctx.path.as_deref(),
                    },
                    ctx,
                    (replacement_start as i128 + off) as usize,
                );
                off +=
                    replacement_start as i128 - replacement_end as i128 + replacement_len as i128;

                Some(replacement)
            },
        );
        (transaction, selection, snippet)
    }
}

pub struct SnippetRenderCtx {
    /// The path of the document, for variables such as `$TM_FILENAME`.
    pub path: Option<PathBuf>,
    pub tab_width: usize,
    pub indent_style: IndentStyle,
    pub line_ending: &'static str,
}

impl SnippetRenderCtx {
    #[cfg(test)]
    pub(super) fn test_ctx() -> SnippetRenderCtx {
        SnippetRenderCtx {
            path: None,
            tab_width: 4,
            indent_style: IndentStyle::Spaces(4),
            line_ending: "\n",
        }
    }
}

struct SnippetRender<'a> {
    surroundings: Surroundings<'a>,
    ctx: &'a SnippetRenderCtx,
    dst: &'a mut RenderedSnippet,
    src: &'a Snippet,
    indent: RopeSlice<'a>,
    text: Tendril,
    off: usize,
    at_newline: bool,
}

impl SnippetRender<'_> {
    fn render_elements(&mut self, elements: &[SnippetElement]) {
        for element in elements {
            self.render_element(element)
        }
    }

    fn render_element(&mut self, element: &SnippetElement) {
        match *element {
            SnippetElement::Tabstop { idx } => self.render_tabstop(idx),
            SnippetElement::Variable {
                variable,
                ref default,
                ref transform,
            } => {
                if let Some(val) = variable.and_then(|it| it.resolve(self.surroundings)) {
                    if let Some(transform) = transform {
                        self.push_multiline_str(&transform.apply(
                            (&*val).into(),
                            Range {
                                start: 0,
                                end: val.chars().count(),
                            },
                        ));
                    } else {
                        self.push_multiline_str(&val)
                    }
                } else if let Some(default) = default {
                    self.render_elements(default)
                }
            }
            SnippetElement::Text(ref text) => self.push_multiline_str(text),
        }
    }

    fn push_multiline_str(&mut self, text: &str) {
        let mut lines = text
            .split('\n')
            .map(|line| line.strip_suffix('\r').unwrap_or(line));
        let first_line = lines.next().unwrap();
        self.push_str(first_line, self.at_newline);
        for line in lines {
            self.push_newline();
            self.push_str(line, true);
        }
    }

    fn push_str(&mut self, mut text: &str, at_newline: bool) {
        if at_newline {
            let old_len = self.text.len();
            let old_indent_len = normalize_indentation(
                self.indent,
                text.into(),
                &mut self.text,
                self.ctx.indent_style,
                self.ctx.tab_width,
            );
            // this is ok because indentation can only be ascii chars (' ' and '\t')
            self.off += self.text.len() - old_len;
            text = &text[old_indent_len..];
            if text.is_empty() {
                self.at_newline = true;
                return;
            }
        }
        self.text.push_str(text);
        self.off += text.chars().count();
        self.at_newline = false;
    }

    fn push_newline(&mut self) {
        self.off += self.ctx.line_ending.chars().count() + self.indent.len_chars();
        self.text.push_str(self.ctx.line_ending);
        self.text.extend(self.indent.chunks());
    }

    fn render_tabstop(&mut self, tabstop: TabstopIdx) {
        let start = self.off;
        let end = match &self.src[tabstop].kind {
            elaborate::TabstopKind::Placeholder { default } if !default.is_empty() => {
                self.render_elements(default);
                self.dst[tabstop].kind = TabstopKind::Placeholder;
                self.off
            }
            elaborate::TabstopKind::Choice { choices } if !choices.is_empty() => {
                let first = choices[0].clone();
                self.push_str(&first, false);
                self.off
            }
            _ => start,
        };
        self.dst[tabstop].ranges.push(Range { start, end });
    }
}

#[cfg(test)]
mod tests {
    use nelix_stdx::Range;

    use crate::snippets::render::Tabstop;
    use crate::snippets::{Snippet, SnippetRenderCtx, Surroundings};

    use super::TabstopKind;

    /// Returns `text` after inserting `snippet` at `pos`.
    fn inserted(text: &str, snippet: &str, pos: usize) -> String {
        let mut doc = ropey::Rope::from(text);
        let (tx, _, _) = Snippet::parse(snippet).unwrap().render(
            &doc,
            &crate::Selection::point(pos),
            |_| (pos, pos),
            &SnippetRenderCtx::test_ctx(),
        );
        tx.apply(&mut doc);
        doc.to_string()
    }

    #[test]
    fn mirror_before_placeholder_gets_default() {
        assert_eq!(inserted("\n", "$1 ${1:foo}", 0), "foo foo\n");
    }

    /// Whitespace in the middle of a line is not indentation.
    #[test]
    fn mid_line_whitespace_not_normalized() {
        assert_eq!(inserted("\n", "${1:x}\ty$2", 0), "x\ty\n");
    }

    #[test]
    fn variables_have_the_value_at_each_cursor() {
        let mut doc = ropey::Rope::from("a\nb\n");
        let selection = crate::Selection::new(
            [1, 3]
                .map(crate::selection::Range::point)
                .into_iter()
                .collect(),
            0,
        );
        let ctx = SnippetRenderCtx {
            path: Some("main.rs".into()),
            ..SnippetRenderCtx::test_ctx()
        };
        let snippet = Snippet::parse(" $TM_FILENAME:$TM_LINE_NUMBER").unwrap();
        let (tx, _, _) = snippet.render(&doc, &selection, |range| (range.head, range.head), &ctx);
        tx.apply(&mut doc);
        assert_eq!(doc, "a main.rs:1\nb main.rs:2\n");
    }

    #[test]
    fn variable_is_transformed() {
        assert_eq!(
            inserted("one_two", "=${TM_CURRENT_WORD/(.*)/${1:/pascalcase}/}", 7),
            "one_two=OneTwo"
        );
    }

    #[test]
    fn variable_without_a_value_uses_its_default() {
        assert_eq!(inserted("", "${TM_FILENAME:none}$TM_FILENAME", 0), "none");
    }

    #[test]
    fn unknown_variable_is_a_placeholder_after_the_others() {
        let tabstop = |ranges: &[(usize, usize)], kind| Tabstop {
            ranges: ranges
                .iter()
                .map(|&(start, end)| Range { start, end })
                .collect(),
            parent: None,
            kind,
        };
        assert_snippet(
            "$foo ${bar} $foo ${1:x}",
            "foo bar foo x",
            &[
                tabstop(&[(12, 13)], TabstopKind::Placeholder),
                tabstop(&[(0, 3), (8, 11)], TabstopKind::Placeholder),
                tabstop(&[(4, 7)], TabstopKind::Placeholder),
                tabstop(&[(13, 13)], TabstopKind::Empty),
            ],
        );
    }

    #[test]
    fn invalid_transform_is_reported_and_keeps_the_value() {
        let src = "=${TM_CURRENT_WORD/(?=o)/x/}";
        assert_eq!(inserted("one", src, 3), "one=one");
        let rendered = Snippet::parse(src).unwrap().prepare_render();
        assert_eq!(rendered.invalid_transform.as_deref(), Some("(?=o)"));
    }

    #[test]
    fn choice_inserts_first_option() {
        assert_eq!(inserted("\n", "${1|one,two|} $2", 0), "one \n");
    }

    fn assert_snippet(snippet: &str, expect: &str, tabstops: &[Tabstop]) {
        let snippet = Snippet::parse(snippet).unwrap();
        let mut rendered_snippet = snippet.prepare_render();
        let rendered_text = snippet
            .render_at(
                &mut rendered_snippet,
                "\t".into(),
                false,
                Surroundings::test(),
                &SnippetRenderCtx::test_ctx(),
                0,
            )
            .0;
        assert_eq!(rendered_text, expect);
        assert_eq!(&rendered_snippet.tabstops, tabstops);
        assert_eq!(
            rendered_snippet.ranges.last().unwrap().end,
            rendered_text.chars().count()
        );
        assert_eq!(rendered_snippet.ranges.last().unwrap().start, 0)
    }

    #[test]
    fn rust_macro() {
        assert_snippet(
            "macro_rules! ${1:name} {\n\t($3) => {\n\t\t$2\n\t};\n}",
            "macro_rules! name {\n\t    () => {\n\t        \n\t    };\n\t}",
            &[
                Tabstop {
                    ranges: vec![Range { start: 13, end: 17 }].into(),
                    parent: None,
                    kind: TabstopKind::Placeholder,
                },
                Tabstop {
                    ranges: vec![Range { start: 42, end: 42 }].into(),
                    parent: None,
                    kind: TabstopKind::Empty,
                },
                Tabstop {
                    ranges: vec![Range { start: 26, end: 26 }].into(),
                    parent: None,
                    kind: TabstopKind::Empty,
                },
                Tabstop {
                    ranges: vec![Range { start: 53, end: 53 }].into(),
                    parent: None,
                    kind: TabstopKind::Empty,
                },
            ],
        );
    }

    #[test]
    fn tabstop_nested_in_itself() {
        for src in ["${1:${1:x}}$2", "${1:${2:$1}}"] {
            let snippet = Snippet::parse(src).unwrap();
            let mut rendered = snippet.prepare_render();
            snippet.render_at(
                &mut rendered,
                "".into(),
                false,
                Surroundings::test(),
                &SnippetRenderCtx::test_ctx(),
                0,
            );
            let tabstops = &rendered.tabstops;
            for i in 0..tabstops.len() {
                let ancestors = std::iter::successors(tabstops[i].parent, |p| tabstops[p.0].parent);
                assert!(
                    ancestors.take(tabstops.len()).all(|p| p.0 != i),
                    "{src}: {tabstops:?}"
                );
            }
        }
    }

    #[test]
    fn tabstop_only_in_discarded_duplicate() {
        let snippet = Snippet::parse("${1:a} ${1:${2:b}}").unwrap();
        let mut rendered = snippet.prepare_render();
        snippet.render_at(
            &mut rendered,
            "".into(),
            false,
            Surroundings::test(),
            &SnippetRenderCtx::test_ctx(),
            0,
        );
        assert!(
            rendered.tabstops.iter().all(|t| !t.ranges.is_empty()),
            "{:?}",
            rendered.tabstops
        );
    }
}
